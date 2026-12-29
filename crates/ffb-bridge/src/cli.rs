// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Command-line argument parsing for `librecorsa-ffb-bridge`.

use std::fmt;

use ffb_core::CREDIT;
use ffb_core::engine::RATE_HZ;
use ffb_core::protocol::BRIDGE_PORT;

/// Allowed range for `--rate` (Hz).
pub const MIN_RATE_HZ: u32 = 60;
pub const MAX_RATE_HZ: u32 = 1000;

/// Parsed CLI options.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// Port to listen on at `127.0.0.1` (`--port`, else `FFB_PORT`, else `18500`)
    pub port: u16,
    /// True if `--port` was passed explicitly on the command line
    pub port_given: bool,
    /// Case-insensitive substring filter for selecting a wheel (`--device`)
    pub device: Option<String>,
    /// Output force cap in `0.0..=1.0` (`--max`, else `FFB_MAX`, else `1.0`)
    pub max: f64,
    /// True if `--max` was passed explicitly on the command line
    pub max_given: bool,
    /// Real-time force loop update rate in Hz (`--rate`, default `500`)
    pub rate: u32,
    /// DirectInput Cartesian direction on steering axis: `1` (`+X`, default) or `0`
    pub direction: i32,
    /// Extra allowed WebSocket origins (`--origin`, repeatable)
    pub origins: Vec<String>,
    /// Accept any `Origin` header (opt-in local development mode)
    pub allow_all_origins: bool,
    /// Destination IPv4 for UDP telemetry (`--telemetry-host`, else `FFB_TELEMETRY_HOST`, else `127.0.0.1`)
    pub telemetry_host: Option<String>,
    /// Enumerate attached devices and match against hardware registry, then exit
    pub list: bool,
    /// Show detailed capabilities and quirks for attached devices, then exit
    pub info: bool,
    /// Dump canonical hardware registry JSON to stdout, then exit
    pub dump_devices: bool,
    /// Dump the registry's JSON Schema to stdout, then exit
    pub dump_schema: bool,
    /// Dump the registry as CSV to stdout, then exit
    pub dump_csv: bool,
    /// Use recording dry-run backend without touching hardware
    pub dry_run: bool,
    /// Relay UDP telemetry only without opening any wheel
    pub telemetry_only: bool,
    /// Print version and exit
    pub version: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            port: BRIDGE_PORT,
            port_given: false,
            device: None,
            max: 1.0,
            max_given: false,
            rate: RATE_HZ,
            direction: 1,
            origins: Vec::new(),
            allow_all_origins: false,
            telemetry_host: None,
            list: false,
            info: false,
            dump_devices: false,
            dump_schema: false,
            dump_csv: false,
            dry_run: false,
            telemetry_only: false,
            version: false,
        }
    }
}

/// Result of parsing CLI arguments.
#[derive(Clone, Debug, PartialEq)]
pub enum Parsed {
    Run(Box<Options>),
    Help(String),
}

/// CLI parse error (exit code 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliError(pub String);

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CliError {}

/// Usage text printed for `--help` / `-h`.
#[must_use]
pub fn usage() -> String {
    format!(
        "librecorsa-ffb-bridge {ver}\n\
         Standalone cross-platform force-feedback WebSocket bridge & UDP telemetry relay.\n\
         {CREDIT}\n\
         \n\
         USAGE:\n\
         \x20 librecorsa-ffb-bridge [OPTIONS]\n\
         \n\
         OPTIONS:\n\
         \x20     --port <n>              WebSocket/HTTP port on 127.0.0.1 (default: {BRIDGE_PORT}, or FFB_PORT)\n\
         \x20     --device <substring>    Select a wheel matching this case-insensitive name substring\n\
         \x20     --max <0..1>            Cap output torque fraction (default: 1.0, or FFB_MAX)\n\
         \x20     --rate <Hz>             Real-time force loop rate, {MIN_RATE_HZ}..{MAX_RATE_HZ} Hz (default: {RATE_HZ})\n\
         \x20     --direction <1|0>       DirectInput direction vector: 1 = +X (default), 0 = legacy FFConst\n\
         \x20     --origin <url>          Allow an additional WebSocket origin (repeatable; also FFB_ALLOW_ORIGIN)\n\
         \x20     --allow-all-origins     Disable Origin allowlist checks (local development only)\n\
         \x20     --telemetry-host <ip>   Private LAN IPv4 for UDP telemetry (default: 127.0.0.1, or FFB_TELEMETRY_HOST)\n\
         \x20     --list                  List attached force-feedback devices and registry matches, then exit\n\
         \x20     --info                  Show detailed device capabilities, protocol, and quirks, then exit\n\
         \x20     --dump-devices          Print canonical JSON hardware registry to stdout, then exit\n\
         \x20     --dump-schema           Print the registry's JSON Schema to stdout, then exit\n\
         \x20     --dump-csv              Print the registry as CSV to stdout, then exit\n\
         \x20     --dry-run               Record forces in memory without touching physical hardware\n\
         \x20     --telemetry-only        Relay UDP telemetry only (never open a wheel)\n\
         \x20 -V, --version               Print version and exit\n\
         \x20 -h, --help                  Print this help text and exit\n\
         \n\
         ENVIRONMENT:\n\
         \x20 FFB_PORT                    Default port when --port is omitted\n\
         \x20 FFB_MAX                     Default output cap (0..1) when --max is omitted\n\
         \x20 FFB_ALLOW_ORIGIN            Comma/semicolon/space-separated extra allowed origins\n\
         \x20 FFB_TELEMETRY_HOST          Target IPv4 for UDP telemetry (127.0.0.1 or private LAN only)\n",
        ver = crate::VERSION,
    )
}

/// Parses command-line arguments (excluding argv[0]).
pub fn parse<S: AsRef<str>>(args: &[S]) -> Result<Parsed, CliError> {
    let mut o = Options::default();
    let mut i = 0;
    while i < args.len() {
        let raw = args[i].as_ref();
        i += 1;
        if raw == "--" {
            break;
        }
        if raw == "-h" || raw == "--help" {
            return Ok(Parsed::Help(usage()));
        }
        if raw == "-V" || raw == "--version" {
            o.version = true;
            continue;
        }
        let Some(body) = raw.strip_prefix("--") else {
            return Err(CliError(format!("unexpected argument: {raw}")));
        };
        if body.is_empty() || body.starts_with('-') || body.starts_with('=') {
            return Err(CliError(format!("invalid flag syntax: {raw}")));
        }
        let (name, inline) = match body.split_once('=') {
            Some((n, v)) => (n, Some(v)),
            None => (body, None),
        };
        let mut take_val = |flag: &str| -> Result<String, CliError> {
            if let Some(v) = inline {
                return Ok(v.to_owned());
            }
            let Some(next) = args.get(i) else {
                return Err(CliError(format!("--{flag} requires a value")));
            };
            i += 1;
            Ok(next.as_ref().to_owned())
        };
        let reject_val = |flag: &str| -> Result<(), CliError> {
            if inline.is_some() {
                return Err(CliError(format!("--{flag} does not take a value")));
            }
            Ok(())
        };

        match name {
            "port" => {
                let v = take_val("port")?;
                let p: u32 = v.trim().parse().map_err(|_| CliError(format!("invalid --port value: {v:?}")))?;
                if !(1..=65535).contains(&p) {
                    return Err(CliError(format!("--port must be between 1 and 65535 (got {p})")));
                }
                #[allow(clippy::cast_possible_truncation)]
                {
                    o.port = p as u16;
                }
                o.port_given = true;
            }
            "device" => {
                let v = take_val("device")?;
                if v.trim().is_empty() {
                    return Err(CliError("--device cannot be empty".to_owned()));
                }
                o.device = Some(v);
            }
            "max" => {
                let v = take_val("max")?;
                let m: f64 = v.trim().parse().map_err(|_| CliError(format!("invalid --max value: {v:?}")))?;
                if !m.is_finite() || !(0.0..=1.0).contains(&m) {
                    return Err(CliError(format!("--max must be between 0.0 and 1.0 (got {v:?})")));
                }
                o.max = m;
                o.max_given = true;
            }
            "rate" => {
                let v = take_val("rate")?;
                let r: u32 = v.trim().parse().map_err(|_| CliError(format!("invalid --rate value: {v:?}")))?;
                if !(MIN_RATE_HZ..=MAX_RATE_HZ).contains(&r) {
                    return Err(CliError(format!("--rate must be between {MIN_RATE_HZ} and {MAX_RATE_HZ} Hz (got {r})")));
                }
                o.rate = r;
            }
            "direction" => {
                let v = take_val("direction")?;
                match v.trim() {
                    "1" => o.direction = 1,
                    "0" => o.direction = 0,
                    _ => return Err(CliError(format!("--direction must be 1 or 0 (got {v:?})"))),
                }
            }
            "origin" => {
                let v = take_val("origin")?;
                o.origins.push(v);
            }
            "telemetry-host" => {
                let v = take_val("telemetry-host")?;
                o.telemetry_host = Some(v);
            }
            "allow-all-origins" => {
                reject_val("allow-all-origins")?;
                o.allow_all_origins = true;
            }
            "list" => {
                reject_val("list")?;
                o.list = true;
            }
            "info" => {
                reject_val("info")?;
                o.info = true;
            }
            "dump-devices" => {
                reject_val("dump-devices")?;
                o.dump_devices = true;
            }
            "dump-schema" => {
                reject_val("dump-schema")?;
                o.dump_schema = true;
            }
            "dump-csv" => {
                reject_val("dump-csv")?;
                o.dump_csv = true;
            }
            "dry-run" => {
                reject_val("dry-run")?;
                o.dry_run = true;
            }
            "telemetry-only" => {
                reject_val("telemetry-only")?;
                o.telemetry_only = true;
            }
            other => return Err(CliError(format!("unknown option: --{other}"))),
        }
    }
    Ok(Parsed::Run(Box::new(o)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Options {
        match parse(args).unwrap() {
            Parsed::Run(o) => *o,
            Parsed::Help(_) => panic!("unexpected help"),
        }
    }

    #[test]
    fn defaults() {
        let o = run(&[]);
        assert_eq!(o.port, 18500);
        assert!(!o.port_given && !o.max_given);
        assert!((o.max - 1.0).abs() < f64::EPSILON);
        assert_eq!(o.rate, 500);
        assert_eq!(o.direction, 1);
        assert!(o.origins.is_empty() && !o.allow_all_origins);
        assert!(!o.list && !o.info && !o.dump_devices && !o.dry_run && !o.telemetry_only && !o.version);
    }

    #[test]
    fn parses_all_flags_and_repeatable_origin() {
        let o = run(&[
            "--port=19000",
            "--device",
            "MOZA",
            "--max",
            "0.6",
            "--rate=1000",
            "--direction",
            "0",
            "--origin",
            "https://sim-a.example",
            "--origin=https://sim-b.example",
            "--allow-all-origins",
            "--telemetry-host=192.168.1.50",
            "--dry-run",
            "--telemetry-only",
        ]);
        assert_eq!(o.port, 19000);
        assert!(o.port_given && o.max_given);
        assert_eq!(o.device.as_deref(), Some("MOZA"));
        assert!((o.max - 0.6).abs() < 1e-12);
        assert_eq!(o.rate, 1000);
        assert_eq!(o.direction, 0);
        assert_eq!(o.origins, vec!["https://sim-a.example", "https://sim-b.example"]);
        assert!(o.allow_all_origins && o.dry_run && o.telemetry_only);
        assert_eq!(o.telemetry_host.as_deref(), Some("192.168.1.50"));
    }

    #[test]
    fn rejects_invalid_values() {
        assert!(parse(&["--port", "0"]).is_err());
        assert!(parse(&["--port", "70000"]).is_err());
        assert!(parse(&["--max", "1.5"]).is_err());
        assert!(parse(&["--max", "-0.1"]).is_err());
        assert!(parse(&["--max", "nan"]).is_err());
        assert!(parse(&["--rate", "30"]).is_err());
        assert!(parse(&["--rate", "2000"]).is_err());
        assert!(parse(&["--direction", "2"]).is_err());
        assert!(parse(&["--device", ""]).is_err());
        assert!(parse(&["--unknown"]).is_err());
        assert!(parse(&["positional"]).is_err());
        assert!(matches!(parse(&["--help"]), Ok(Parsed::Help(_))));
        assert!(matches!(parse(&["-h"]), Ok(Parsed::Help(_))));
        assert!(usage().contains("Wheel support by LibreCorsa, https://librecorsa.org"));
        assert!(run(&["-V"]).version);
        assert!(run(&["--dump-devices"]).dump_devices);
        assert!(run(&["--dump-schema"]).dump_schema && run(&["--dump-csv"]).dump_csv);
        assert!(run(&["--list"]).list);
        assert!(run(&["--info"]).info);
    }
}
