// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! WebSocket and HTTP status relay on `ws://127.0.0.1:18500` (configurable via `--port`).
//!
//! Wire protocol:
//!
//! ```text
//! page  → bridge  {"t":"f","f":…,"k":…,"a":…,"s":[…]}   force, kerb, ABS, optional subframes
//!                 {"t":"test","inv":bool}                2.3 s direction test
//!                 {"t":"range","deg":n,"restore":n}      rotation while the wheel is open
//!                 {"t":"tel","port":n,"d":{…}}           JSON object forwarded as UDP to <host>:n
//! bridge → page   {"type":"status","host":"launcher",ok,device,axes,error,code}
//!                 {"type":"replaced"}                    sent to older tab when a new tab connects
//! ```
//!
//! `GET /` without a WebSocket upgrade returns the flat status JSON document, with a `credit` field.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade, rejection::WebSocketUpgradeRejection};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use ffb_core::protocol::{self, BridgeHost, BridgeHttpStatus, PageMessage};
use ffb_core::ring::FfbSample;
use ffb_core::udp::{TelemetrySend, TelemetrySender};
use serde::Serialize;
use tokio::net::TcpListener;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::wheel::Wheel;

/// Default extra origins accepted in addition to loopback (`localhost`, `127.0.0.1`, `[::1]`).
pub const DEFAULT_ALLOWED_ORIGINS: &str = "https://librecorsa.org,https://www.librecorsa.org";

/// Configuration for [`serve`].
#[derive(Clone, Debug, Default)]
pub struct RelayConfig {
    /// Additional origins (comma, semicolon, or whitespace separated, e.g. from `--origin` and `FFB_ALLOW_ORIGIN`)
    pub allow_origin: String,
    /// Opt-in development bypass allowing any `Origin` header (including missing)
    pub allow_all_origins: bool,
    /// UDP telemetry destination (`127.0.0.1` unless a valid private LAN IPv4)
    pub telemetry_host: String,
}

struct Client {
    id: u64,
    out: UnboundedSender<Message>,
}

struct Relay {
    allowed: Vec<String>,
    allow_all_origins: bool,
    port: u16,
    wheel: Arc<Wheel>,
    telemetry: Mutex<TelemetrySender>,
    current: Mutex<Option<Client>>,
    next_id: AtomicU64,
    log: Arc<dyn Fn(&str) + Send + Sync>,
}

/// Handle to a running relay server.
pub struct RunningRelay {
    pub addr: SocketAddr,
    task: tokio::task::JoinHandle<()>,
}

impl RunningRelay {
    /// Stops accepting connections and aborts the server task.
    pub fn abort(&self) {
        self.task.abort();
    }
}

/// Serves the WebSocket and HTTP status relay on `listener`.
pub fn serve(listener: TcpListener, config: &RelayConfig, wheel: Arc<Wheel>, log: Arc<dyn Fn(&str) + Send + Sync>) -> std::io::Result<RunningRelay> {
    let addr = listener.local_addr()?;
    let (allowed, rejected) = protocol::parse_allowed_origins(&format!("{DEFAULT_ALLOWED_ORIGINS},{}", config.allow_origin));
    for bad in rejected {
        log(&format!("ffb: ignored invalid origin {bad:?} (expected e.g. https://example.com)"));
    }
    let (telemetry, host_rejected) = TelemetrySender::from_env_value(&config.telemetry_host);
    if host_rejected {
        log(&format!(
            "ffb: telemetry host {} is not a private LAN IPv4 address (10.x, 172.16-31.x, 192.168.x); using 127.0.0.1.",
            config.telemetry_host.trim()
        ));
    }
    if config.allow_all_origins {
        log(&format!("ffb: listening on ws://{addr} — WARNING: --allow-all-origins is enabled (any origin accepted)."));
    } else {
        log(&format!("ffb: listening on ws://{addr}. Allowed origins: {}.", protocol::describe_allowed(&allowed)));
    }
    let relay = Arc::new(Relay {
        allowed,
        allow_all_origins: config.allow_all_origins,
        port: addr.port(),
        wheel: Arc::clone(&wheel),
        telemetry: Mutex::new(telemetry),
        current: Mutex::new(None),
        next_id: AtomicU64::new(1),
        log,
    });

    let mut changes = wheel.subscribe();
    let watcher = Arc::clone(&relay);
    tokio::spawn(async move {
        while changes.changed().await.is_ok() {
            let text = changes.borrow_and_update().relay_status_json().to_string();
            if let Some(c) = watcher.current.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
                let _ = c.out.send(Message::Text(text.into()));
            }
        }
    });

    let app = Router::new().fallback(handle).with_state(relay);
    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    Ok(RunningRelay { addr, task })
}

/// The body of `GET /`: the shared status fields, the rotation when one is set, and the credit.
#[derive(Serialize)]
struct HttpBody {
    #[serde(flatten)]
    status: BridgeHttpStatus,
    #[serde(rename = "rangeDeg", skip_serializing_if = "Option::is_none")]
    range_deg: Option<u16>,
    credit: &'static str,
}

async fn handle(State(relay): State<Arc<Relay>>, headers: HeaderMap, upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>) -> Response {
    let Ok(upgrade) = upgrade else {
        let state = relay.wheel.state();
        let status = protocol::http_status_of(BridgeHost::Launcher, relay.port, &state.status);
        let body = HttpBody { status, range_deg: state.range_deg, credit: ffb_core::CREDIT };
        return ([(header::CONTENT_TYPE, "application/json")], serde_json::to_string(&body).unwrap_or_default()).into_response();
    };
    let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()).unwrap_or_default().to_owned();
    if !relay.allow_all_origins && !protocol::origin_allowed(&origin, &relay.allowed) {
        let said = if origin.is_empty() { "a page that gave no origin".to_owned() } else { origin.clone() };
        let mut line = format!("ffb: refused connection from {said}: allowed origins are {}.", protocol::describe_allowed(&relay.allowed));
        if let Some(o) = protocol::normalise_origin(&origin) {
            line.push_str(&format!(" Pass --origin {o} or set FFB_ALLOW_ORIGIN={o} to allow it."));
        }
        (relay.log)(&line);
        return (StatusCode::FORBIDDEN, "forbidden").into_response();
    }
    upgrade.on_upgrade(move |socket| page(socket, relay, origin))
}

async fn page(socket: WebSocket, relay: Arc<Relay>, origin: String) {
    use futures_util::{SinkExt, StreamExt};
    let (mut sink, mut stream) = socket.split();
    let (tx, mut rx) = unbounded_channel::<Message>();
    let id = relay.next_id.fetch_add(1, Ordering::SeqCst);

    let first = relay.wheel.state().relay_status_json().to_string();
    let _ = tx.send(Message::Text(first.into()));
    let old = relay.current.lock().unwrap_or_else(PoisonError::into_inner).replace(Client { id, out: tx.clone() });
    if let Some(old) = old {
        // The new page asks for its own rotation
        relay.wheel.set_range(None);
        let _ = old.out.send(Message::Text(r#"{"type":"replaced"}"#.into()));
        let _ = old.out.send(Message::Close(Some(CloseFrame { code: 1000, reason: "replaced".into() })));
    }
    let label = if origin.is_empty() { "<no origin>" } else { &origin };
    (relay.log)(&format!("ffb: client connected ({label})."));
    drop(tx);

    let writer = tokio::spawn(async move {
        while let Some(m) = rx.recv().await {
            let last = matches!(m, Message::Close(_));
            if sink.send(m).await.is_err() || last {
                break;
            }
        }
        let _ = sink.close().await;
    });

    while let Some(Ok(msg)) = stream.next().await {
        // A replaced page's queued frames are dropped
        if !is_current(&relay, id) {
            break;
        }
        match msg {
            Message::Text(t) => on_message(&relay, t.as_str()),
            Message::Close(_) => break,
            _ => {}
        }
    }

    let gone = {
        let mut cur = relay.current.lock().unwrap_or_else(PoisonError::into_inner);
        if cur.as_ref().is_some_and(|c| c.id == id) {
            *cur = None;
            true
        } else {
            false
        }
    };
    if gone {
        relay.wheel.zero();
        relay.wheel.set_range(None);
        (relay.log)("ffb: client disconnected.");
    }
    if gone {
        writer.abort();
    } else {
        let _ = writer.await;
    }
}

fn is_current(relay: &Relay, id: u64) -> bool {
    relay.current.lock().unwrap_or_else(PoisonError::into_inner).as_ref().is_some_and(|c| c.id == id)
}

fn on_message(relay: &Relay, text: &str) {
    match protocol::parse_page_message(text) {
        Some(PageMessage::Force(f)) => {
            #[allow(clippy::cast_possible_truncation)]
            let sample = if f.subframes.is_empty() {
                FfbSample::force(f.force as f32, f.kerb as f32, f.abs as f32)
            } else {
                FfbSample::with_subframes(f.force as f32, f.kerb as f32, f.abs as f32, &f.subframes)
            };
            relay.wheel.push(sample);
        }
        Some(PageMessage::Test { inverted }) => {
            let flags = FfbSample::FLAG_TEST | if inverted { FfbSample::FLAG_TEST_INVERTED } else { 0 };
            relay.wheel.push(FfbSample { flags, ..FfbSample::default() });
        }
        Some(PageMessage::Range(range)) => relay.wheel.set_range(range),
        Some(PageMessage::Telemetry { port, body }) => {
            let mut tel = relay.telemetry.lock().unwrap_or_else(PoisonError::into_inner);
            let before = tel.last_port();
            let sent = tel.send(&port, &body);
            if let TelemetrySend::Sent(p) = sent
                && before != Some(p)
            {
                (relay.log)(&format!("ffb: telemetry → udp://{}:{p}", tel.host()));
            }
        }
        None => {}
    }
}
