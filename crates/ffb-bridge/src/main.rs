// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! `librecorsa-ffb-bridge`: standalone WebSocket force-feedback bridge and UDP telemetry relay.

#![deny(unsafe_code)]

use std::process::ExitCode;
use std::sync::Arc;

use ffb_bridge::cli::{self, Options, Parsed};
use ffb_bridge::inspect;
use ffb_bridge::relay::{self, RelayConfig};
use ffb_bridge::wheel::{Wheel, WheelOptions, WheelSource};
use ffb_core::backend::{DeviceFilter, OpenOptions};
use ffb_core::protocol;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = match cli::parse(&args) {
        Ok(Parsed::Run(o)) => *o,
        Ok(Parsed::Help(text)) => {
            print!("{text}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("error: {e}\n");
            eprint!("{}", cli::usage());
            return ExitCode::from(2);
        }
    };
    if opts.version {
        println!("librecorsa-ffb-bridge {}\n{}", ffb_bridge::VERSION, ffb_core::CREDIT);
        return ExitCode::SUCCESS;
    }
    if opts.dump_devices {
        print!("{}", ffb_core::database::devices_json_pretty());
        return ExitCode::SUCCESS;
    }
    if opts.dump_schema {
        print!("{}", ffb_core::database::schema_pretty());
        return ExitCode::SUCCESS;
    }
    if opts.dump_csv {
        print!("{}", ffb_core::database::devices_csv());
        return ExitCode::SUCCESS;
    }
    if opts.list || opts.info {
        let (devices, platform) = inspect::enumerate_devices(opts.dry_run);
        if opts.info {
            print!("{}", inspect::format_info(&devices, platform));
        } else {
            print!("{}", inspect::format_list(&devices, platform));
        }
        return ExitCode::SUCCESS;
    }

    match tokio::runtime::Builder::new_multi_thread().enable_all().thread_name("ffb-bridge").build() {
        Ok(rt) => rt.block_on(run(opts)),
        Err(e) => {
            eprintln!("librecorsa-ffb-bridge: failed to start runtime: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run(opts: Options) -> ExitCode {
    let port = if opts.port_given { opts.port } else { protocol::parse_bridge_port(&std::env::var("FFB_PORT").unwrap_or_default()) };
    let max = if opts.max_given {
        opts.max
    } else if let Ok(raw) = std::env::var("FFB_MAX") {
        raw.trim().parse::<f64>().ok().filter(|v| v.is_finite()).map_or(1.0, |v| v.clamp(0.0, 1.0))
    } else {
        1.0
    };

    let mut extra_origins = std::env::var("FFB_ALLOW_ORIGIN").unwrap_or_default();
    for o in &opts.origins {
        if !extra_origins.is_empty() {
            extra_origins.push(',');
        }
        extra_origins.push_str(o);
    }

    let telemetry_host = opts.telemetry_host.clone().unwrap_or_else(|| std::env::var("FFB_TELEMETRY_HOST").unwrap_or_default());

    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("librecorsa-ffb-bridge: could not bind 127.0.0.1:{port}: {e}");
            eprintln!("Is another instance already running? Choose another port with --port <n>.");
            return ExitCode::FAILURE;
        }
    };

    let log: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(|line: &str| println!("{line}"));
    let source = if opts.dry_run { WheelSource::DryRun(Arc::default()) } else { WheelSource::Native };
    let wheel_opts = WheelOptions {
        filter: DeviceFilter { name_part: opts.device.clone(), ids: None },
        open: OpenOptions { direction: opts.direction, ..OpenOptions::default() },
        rate_hz: opts.rate,
        max,
        telemetry_only: opts.telemetry_only,
    };
    let wheel = {
        let log = Arc::clone(&log);
        Wheel::with_options(source, wheel_opts, move |line| log(line))
    };
    wheel.spawn_poller();

    let relay_cfg = RelayConfig { allow_origin: extra_origins, allow_all_origins: opts.allow_all_origins, telemetry_host };
    let running = match relay::serve(listener, &relay_cfg, Arc::clone(&wheel), Arc::clone(&log)) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("librecorsa-ffb-bridge: failed to start relay: {e}");
            wheel.shutdown();
            return ExitCode::FAILURE;
        }
    };

    if opts.telemetry_only {
        println!("ffb: telemetry-only mode active (force feedback disabled). Ctrl+C to stop.");
    } else if opts.dry_run {
        println!("ffb: dry-run mode ({} Hz, cap {:.0}%). Ctrl+C to stop.", opts.rate, max * 100.0);
    } else {
        println!(
            "ffb: ready ({} Hz, cap {:.0}%, direction {}). Wheel opens on first force and releases after 3 s idle. Ctrl+C to stop.",
            opts.rate,
            max * 100.0,
            opts.direction
        );
    }

    wait_for_shutdown_signal().await;
    println!("ffb: shutting down — zeroing and stopping wheel.");
    wheel.shutdown();
    running.abort();
    ExitCode::SUCCESS
}

async fn wait_for_shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate()).ok();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = async {
                if let Some(ref mut s) = term {
                    s.recv().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
