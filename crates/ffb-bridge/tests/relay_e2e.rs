// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! End-to-end integration tests for the WebSocket & HTTP relay and UDP telemetry forwarder.

use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ffb_bridge::relay::{self, RelayConfig, RunningRelay};
use ffb_bridge::wheel::{Wheel, WheelOptions, WheelSource};
use ffb_core::backend::dry_run::{DryEvent, DryRunBackend};
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Harness {
    addr: SocketAddr,
    backend: Arc<DryRunBackend>,
    wheel: Arc<Wheel>,
    server: RunningRelay,
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.server.abort();
        self.wheel.shutdown();
    }
}

async fn spawn(config: RelayConfig, options: WheelOptions) -> Harness {
    let backend = Arc::new(DryRunBackend::default());
    let wheel = Wheel::with_options(WheelSource::DryRun(Arc::clone(&backend)), options, |_| {});
    wheel.spawn_poller();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = relay::serve(listener, &config, Arc::clone(&wheel), Arc::new(|_| {})).unwrap();
    let addr = server.addr;
    Harness { addr, backend, wheel, server }
}

async fn connect(addr: SocketAddr, origin: Option<&str>) -> Result<Ws, WsError> {
    let mut req = format!("ws://{addr}/").into_client_request().unwrap();
    if let Some(o) = origin {
        req.headers_mut().insert("Origin", o.parse().unwrap());
    }
    tokio_tungstenite::connect_async(req).await.map(|(ws, _)| ws)
}

async fn recv_json(ws: &mut Ws, limit: Duration) -> Value {
    let deadline = Instant::now() + limit;
    loop {
        let rem = deadline.saturating_duration_since(Instant::now());
        assert!(!rem.is_zero(), "timed out waiting for JSON frame");
        let msg = timeout(rem, ws.next()).await.expect("ws recv timeout").expect("ws stream ended").expect("ws error");
        if let Message::Text(t) = msg {
            return serde_json::from_str(t.as_str()).expect("valid JSON frame");
        }
    }
}

async fn wait_for_code(ws: &mut Ws, code: &str, limit: Duration) -> Value {
    let deadline = Instant::now() + limit;
    loop {
        let rem = deadline.saturating_duration_since(Instant::now());
        let v = recv_json(ws, rem).await;
        if v["type"] == "status" && v["code"] == code {
            return v;
        }
    }
}

fn assert_forbidden(err: WsError, label: &str) {
    match err {
        WsError::Http(resp) => assert_eq!(resp.status(), StatusCode::FORBIDDEN, "{label}"),
        other => panic!("{label}: expected HTTP 403, got {other:?}"),
    }
}

#[tokio::test]
async fn origin_allowlist_default_and_custom() {
    let cfg = RelayConfig { allow_origin: "https://sim.example:8443".to_owned(), ..RelayConfig::default() };
    let h = spawn(cfg, WheelOptions::default()).await;

    for ok in ["http://localhost:3000", "http://127.0.0.1:8080", "https://librecorsa.org", "https://www.librecorsa.org", "https://sim.example:8443"] {
        let mut ws = connect(h.addr, Some(ok)).await.unwrap_or_else(|e| panic!("origin {ok} refused: {e}"));
        let st = recv_json(&mut ws, Duration::from_secs(2)).await;
        assert_eq!(st["type"], "status");
        assert_eq!(st["host"], "launcher");
        assert_eq!(st["code"], "waiting");
        let _ = ws.close(None).await;
    }

    for bad in [Some("https://evil.example"), Some("https://librecorsa.org.evil.example"), Some("https://sim.example:9443"), Some("null"), None] {
        let err = connect(h.addr, bad).await.unwrap_err();
        assert_forbidden(err, &format!("origin {bad:?}"));
    }
}

#[tokio::test]
async fn allow_all_origins_flag_accepts_any_and_missing() {
    let cfg = RelayConfig { allow_all_origins: true, ..RelayConfig::default() };
    let h = spawn(cfg, WheelOptions::default()).await;

    for origin in [Some("https://any-dev-host.example:5173"), None] {
        let mut ws = connect(h.addr, origin).await.unwrap_or_else(|e| panic!("origin {origin:?} refused: {e}"));
        let st = recv_json(&mut ws, Duration::from_secs(2)).await;
        assert_eq!(st["type"], "status");
        let _ = ws.close(None).await;
    }
}

#[tokio::test]
async fn http_get_returns_flat_status_json() {
    let h = spawn(RelayConfig::default(), WheelOptions::default()).await;
    let mut stream = TcpStream::connect(h.addr).await.unwrap();
    let req = format!("GET / HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n", h.addr);
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.unwrap();
    let raw = String::from_utf8_lossy(&buf);
    assert!(raw.starts_with("HTTP/1.1 200"), "unexpected response: {raw}");
    let (_, body) = raw.split_once("\r\n\r\n").expect("HTTP header/body separator");
    let json: Value = serde_json::from_str(body).expect("JSON status body");
    assert_eq!(json["bridge"], "librecorsa-ffb");
    assert_eq!(json["host"], "launcher");
    assert_eq!(json["port"], u64::from(h.addr.port()));
    assert_eq!(json["code"], "waiting");
    assert_eq!(json["ok"], false);
    assert_eq!(json["credit"], "Wheel support by LibreCorsa, https://librecorsa.org");
}

#[tokio::test]
async fn force_and_subframes_drive_wheel_and_idle_releases() {
    let h = spawn(RelayConfig::default(), WheelOptions::default()).await;
    let mut ws = connect(h.addr, Some("http://localhost:3000")).await.unwrap();
    let initial = recv_json(&mut ws, Duration::from_secs(2)).await;
    assert_eq!(initial["code"], "waiting");

    // Push force frames with subframes until the wheel transitions to driving.
    let start = Instant::now();
    let mut driving = false;
    while !driving {
        assert!(start.elapsed() < Duration::from_secs(5), "never entered driving state");
        ws.send(Message::Text(r#"{"t":"f","f":0.5,"k":0.1,"a":0.0,"s":[0.45,0.5,0.55]}"#.into())).await.unwrap();
        if let Ok(Some(Ok(Message::Text(t)))) = timeout(Duration::from_millis(20), ws.next()).await {
            let v: Value = serde_json::from_str(t.as_str()).unwrap();
            if v["type"] == "status" && v["code"] == "driving" {
                assert_eq!(v["ok"], true);
                assert_eq!(v["axes"], 1);
                driving = true;
            }
        }
    }

    // Confirm positive force reached the dry-run backend.
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if h.backend.log().is_some_and(|l| l.forces().iter().any(|&f| f > 0.05)) {
            break;
        }
        assert!(Instant::now() < deadline, "backend never received positive force");
        ws.send(Message::Text(r#"{"t":"f","f":0.5,"k":0,"a":0}"#.into())).await.unwrap();
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    let log = h.backend.log().expect("backend opened");

    // Stop sending force and verify automatic idle release (~3 s) sends StopAndZero.
    let released = wait_for_code(&mut ws, "waiting", Duration::from_secs(6)).await;
    assert_eq!(released["ok"], false);
    assert_eq!(log.events().last(), Some(&DryEvent::StopAndZero));
}

#[tokio::test]
async fn direction_test_respects_inverted_flag() {
    for (inverted, want_negative) in [(true, true), (false, false)] {
        let h = spawn(RelayConfig::default(), WheelOptions::default()).await;
        let mut ws = connect(h.addr, Some("http://localhost:3000")).await.unwrap();
        let _ = recv_json(&mut ws, Duration::from_secs(2)).await;

        let msg = format!(r#"{{"t":"test","inv":{inverted}}}"#);
        ws.send(Message::Text(msg.into())).await.unwrap();
        let _ = wait_for_code(&mut ws, "driving", Duration::from_secs(5)).await;

        let deadline = Instant::now() + Duration::from_secs(3);
        let first_pull = loop {
            if let Some(log) = h.backend.log()
                && let Some(&f) = log.forces().iter().find(|&&f| f.abs() > 0.02)
            {
                break f;
            }
            assert!(Instant::now() < deadline, "direction test produced no torque (inv={inverted})");
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        if want_negative {
            assert!(first_pull < 0.0, "expected negative initial pull for inv=true, got {first_pull}");
        } else {
            assert!(first_pull > 0.0, "expected positive initial pull for inv=false, got {first_pull}");
        }
    }
}

#[tokio::test]
async fn second_client_replaces_first_with_close_1000() {
    let h = spawn(RelayConfig::default(), WheelOptions::default()).await;
    let mut ws1 = connect(h.addr, Some("http://localhost:3000")).await.unwrap();
    let _ = recv_json(&mut ws1, Duration::from_secs(2)).await;

    let mut ws2 = connect(h.addr, Some("http://127.0.0.1:3000")).await.unwrap();
    let st2 = recv_json(&mut ws2, Duration::from_secs(2)).await;
    assert_eq!(st2["type"], "status");

    let replaced = recv_json(&mut ws1, Duration::from_secs(2)).await;
    assert_eq!(replaced["type"], "replaced");

    let close_frame = timeout(Duration::from_secs(2), ws1.next()).await.expect("close timeout").expect("stream ended").expect("ws error");
    match close_frame {
        Message::Close(Some(frame)) => {
            assert_eq!(u16::from(frame.code), 1000);
            assert_eq!(frame.reason.as_str(), "replaced");
        }
        other => panic!("expected Close(1000, replaced), got {other:?}"),
    }

    // Second client remains active and can drive the wheel.
    ws2.send(Message::Text(r#"{"t":"f","f":0.4,"k":0,"a":0}"#.into())).await.unwrap();
    let st = wait_for_code(&mut ws2, "driving", Duration::from_secs(5)).await;
    assert_eq!(st["ok"], true);
}

#[tokio::test]
async fn udp_telemetry_forwarding_and_port_validation() {
    let h = spawn(RelayConfig::default(), WheelOptions::default()).await;
    let mut ws = connect(h.addr, Some("http://localhost:3000")).await.unwrap();
    let _ = recv_json(&mut ws, Duration::from_secs(2)).await;

    let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
    rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let port = rx.local_addr().unwrap().port();
    assert!(port >= 1024);

    // Invalid privileged port is silently dropped.
    ws.send(Message::Text(r#"{"t":"tel","port":80,"d":{"v":1,"spd":10}}"#.into())).await.unwrap();

    // Valid port forwards exact JSON payload.
    let payload = format!(r#"{{"t":"tel","port":{port},"d":{{"v":1,"spd":52.4,"rpm":11200}}}}"#);
    ws.send(Message::Text(payload.into())).await.unwrap();

    let mut buf = [0u8; 2048];
    let n = tokio::task::spawn_blocking(move || rx.recv(&mut buf).map(|n| (n, buf))).await.unwrap().expect("UDP datagram received");
    let got: Value = serde_json::from_slice(&n.1[..n.0]).expect("valid UDP JSON");
    assert_eq!(got["v"], 1);
    assert_eq!(got["spd"], 52.4);
    assert_eq!(got["rpm"], 11200);
}

#[tokio::test]
async fn telemetry_only_forwards_udp_and_never_opens_wheel() {
    let opts = WheelOptions { telemetry_only: true, ..WheelOptions::default() };
    let h = spawn(RelayConfig::default(), opts).await;
    let mut ws = connect(h.addr, Some("http://localhost:3000")).await.unwrap();

    let st = recv_json(&mut ws, Duration::from_secs(2)).await;
    assert_eq!(st["type"], "status");
    assert_eq!(st["code"], "telemetryOnly");
    assert_eq!(st["ok"], false);

    // Force messages must not open the wheel.
    ws.send(Message::Text(r#"{"t":"f","f":0.8,"k":0.2,"a":0.1}"#.into())).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(h.backend.log().is_none(), "telemetry-only must not open wheel");

    // Telemetry messages still forward over UDP.
    let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
    rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let port = rx.local_addr().unwrap().port();
    let payload = format!(r#"{{"t":"tel","port":{port},"d":{{"v":1,"gear":4}}}}"#);
    ws.send(Message::Text(payload.into())).await.unwrap();

    let mut buf = [0u8; 512];
    let n = tokio::task::spawn_blocking(move || rx.recv(&mut buf).map(|n| (n, buf)))
        .await
        .unwrap()
        .expect("UDP datagram received in telemetry-only mode");
    let got: Value = serde_json::from_slice(&n.1[..n.0]).unwrap();
    assert_eq!(got["gear"], 4);
}

#[tokio::test]
async fn range_is_set_while_open_and_put_back_on_disconnect() {
    let h = spawn(RelayConfig::default(), WheelOptions::default()).await;
    let mut ws = connect(h.addr, Some("http://localhost:3000")).await.unwrap();
    let _ = recv_json(&mut ws, Duration::from_secs(2)).await;

    ws.send(Message::Text(r#"{"t":"range","deg":540,"restore":900}"#.into())).await.unwrap();
    ws.send(Message::Text(r#"{"t":"f","f":0.3,"k":0,"a":0}"#.into())).await.unwrap();
    let st = wait_for_code(&mut ws, "driving", Duration::from_secs(5)).await;
    assert_eq!(st["rangeDeg"], 540);
    let log = h.backend.log().expect("backend opened");

    ws.close(None).await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while log.events().last() != Some(&DryEvent::Range(900)) {
        assert!(Instant::now() < deadline, "rotation never put back: {:?}", log.events().last());
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
