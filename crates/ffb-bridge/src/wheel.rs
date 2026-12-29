// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Single owner of the force-feedback wheel.
//!
//! Opens the wheel lazily on the first force sample or direction test, and releases it after
//! [`ffb_core::protocol::HELPER_IDLE_MS`] (3 s) without force so it never conflicts with WebHID
//! when idle. Every exit path ([`Wheel::release`], [`Wheel::shutdown`], `Drop`) synchronously
//! drives the wheel to zero torque and calls `stop_and_zero`.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use ffb_core::backend::dry_run::DryRunBackend;
use ffb_core::backend::{BackendError, DeviceFilter, DeviceInfo, FfbBackend, FfbDevice, OpenOptions, RangeRequest};
use ffb_core::engine::{Engine, EngineConfig, EngineEvent, EngineHandle, RATE_HZ};
use ffb_core::protocol::{self, HelperStatus, OTHER_APP_HAS_WHEEL, TELEMETRY_ONLY_MESSAGE, WHEEL_BUSY_HR, WHEEL_BUSY_HRESULT};
use ffb_core::ring::{FfbProducer, FfbSample, ffb_ring};
use tokio::sync::watch;

const RING_CAPACITY: usize = 1024;
/// Status error string while opening the wheel (matches `BridgeCode::Opening`).
pub const OPENING: &str = "Opening the wheel";

/// Source backend for the wheel.
#[derive(Clone, Debug)]
pub enum WheelSource {
    /// Platform native backend (DirectInput on Windows, evdev on Linux, IOKit HID on macOS)
    Native,
    /// In-memory recorder (`--dry-run`, tests)
    DryRun(Arc<DryRunBackend>),
}

/// Configuration for [`Wheel`].
#[derive(Clone, Debug)]
pub struct WheelOptions {
    pub filter: DeviceFilter,
    pub open: OpenOptions,
    pub rate_hz: u32,
    pub max: f64,
    pub telemetry_only: bool,
}

impl Default for WheelOptions {
    fn default() -> Self {
        Self { filter: DeviceFilter::default(), open: OpenOptions::default(), rate_hz: RATE_HZ, max: 1.0, telemetry_only: false }
    }
}

/// Observable wheel state broadcast to WebSocket clients and `GET /`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WheelState {
    pub status: HelperStatus,
    pub active: bool,
    pub error_busy: bool,
    /// The rotation set on the open wheel, in degrees; `None` when none was set
    pub range_deg: Option<u16>,
}

impl WheelState {
    /// Wire `status` frame (`{"type":"status","host":"launcher",...}`).
    #[must_use]
    pub fn relay_status_json(&self) -> serde_json::Value {
        let b = protocol::bridge_status(&self.status);
        let mut m = serde_json::json!({
            "type": "status",
            "host": "launcher",
            "ok": b.ok,
            "device": b.device,
            "axes": b.axes,
            "error": b.error,
            "code": b.code,
        });
        if let Some(deg) = self.range_deg {
            m["rangeDeg"] = deg.into();
        }
        m
    }
}

/// The opened device and the rotation set on it, filled by the force loop's thread
type Opened = Arc<Mutex<Option<(DeviceInfo, Option<u16>)>>>;

struct Running {
    handle: EngineHandle,
    producer: FfbProducer,
    opened: Opened,
    active: bool,
}

struct Inner {
    running: Option<Running>,
    failed_at_ms: Option<u64>,
    last_force_ms: u64,
    test_until_ms: u64,
    closed: bool,
    /// The rotation the page asked for
    range: Option<RangeRequest>,
    state: WheelState,
}

/// Single-owner wheel controller managing open, RT feed, idle release, and safe shutdown.
pub struct Wheel {
    source: WheelSource,
    options: WheelOptions,
    epoch: Instant,
    inner: Mutex<Inner>,
    tx: watch::Sender<WheelState>,
    log: Box<dyn Fn(&str) + Send + Sync>,
}

impl std::fmt::Debug for Wheel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Wheel").field("source", &self.source).field("options", &self.options).finish_non_exhaustive()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Wheel {
    /// Creates a wheel controller using default options.
    #[must_use]
    pub fn new(source: WheelSource, log: impl Fn(&str) + Send + Sync + 'static) -> Arc<Self> {
        Self::with_options(source, WheelOptions::default(), log)
    }

    /// Creates a wheel controller with explicit [`WheelOptions`].
    #[must_use]
    pub fn with_options(source: WheelSource, options: WheelOptions, log: impl Fn(&str) + Send + Sync + 'static) -> Arc<Self> {
        let state = if options.telemetry_only {
            WheelState { status: HelperStatus::failed(None, TELEMETRY_ONLY_MESSAGE), ..WheelState::default() }
        } else {
            WheelState::default()
        };
        Arc::new(Self {
            source,
            options,
            epoch: Instant::now(),
            inner: Mutex::new(Inner {
                running: None,
                failed_at_ms: None,
                last_force_ms: 0,
                test_until_ms: 0,
                closed: false,
                range: None,
                state: state.clone(),
            }),
            tx: watch::channel(state).0,
            log: Box::new(log),
        })
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// Current state snapshot.
    #[must_use]
    pub fn state(&self) -> WheelState {
        lock(&self.inner).state.clone()
    }

    /// Subscribes to state transitions.
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<WheelState> {
        self.tx.subscribe()
    }

    fn set_state(&self, inner: &mut Inner, state: WheelState) {
        if inner.state != state {
            inner.state = state.clone();
            self.tx.send_replace(state);
        }
    }

    /// Pushes one sample into the RT ring, opening the wheel on demand (unless `--telemetry-only`).
    pub fn push(&self, sample: FfbSample) {
        if self.options.telemetry_only {
            return;
        }
        let test = sample.flags & FfbSample::FLAG_TEST != 0;
        let now = self.now_ms();
        let mut inner = lock(&self.inner);
        if inner.closed {
            return;
        }
        if test {
            inner.test_until_ms = now + protocol::TEST_HOLD_MS;
        } else if sample.flags & FfbSample::FLAG_ZERO == 0 {
            inner.last_force_ms = now;
        }
        if inner.running.is_none() {
            if !protocol::may_start_helper(now, inner.failed_at_ms, test) {
                return;
            }
            self.start(&mut inner);
        }
        if let Some(r) = inner.running.as_mut() {
            r.producer.push(sample);
        }
    }

    /// Commands immediate zero torque while keeping the wheel open until idle timeout.
    pub fn zero(&self) {
        let mut inner = lock(&self.inner);
        if let Some(r) = inner.running.as_mut() {
            r.producer.push(FfbSample { flags: FfbSample::FLAG_ZERO, ..FfbSample::default() });
        }
    }

    /// Sets the rotation the wheel takes while it is open (classic Logitech wheels on macOS and Linux).
    /// When this changes what an open wheel was opened with, the wheel is let go of (zero force, then the
    /// player's rotation back) and the next force opens it with the new one.
    pub fn set_range(&self, range: Option<RangeRequest>) {
        let reopen = {
            let mut inner = lock(&self.inner);
            let changed = std::mem::replace(&mut inner.range, range) != range;
            changed && inner.running.is_some()
        };
        if reopen {
            self.release();
        }
    }

    fn start(&self, inner: &mut Inner) {
        let (producer, consumer) = ffb_ring(RING_CAPACITY);
        let opened = Opened::default();
        let slot = Arc::clone(&opened);
        let source = self.source.clone();
        let filter = self.options.filter.clone();
        let open_opts = OpenOptions { range: inner.range.or(self.options.open.range), ..self.options.open };
        let rate_hz = self.options.rate_hz;
        let max = self.options.max;
        let open = move || -> Result<Box<dyn FfbDevice>, BackendError> {
            let device = match &source {
                WheelSource::DryRun(b) => b.open(&filter, &open_opts)?,
                WheelSource::Native => match ffb_core::backend::native_with(rate_hz, max) {
                    Some(b) => b.open(&filter, &open_opts)?,
                    None => return Err(BackendError::Unsupported("No force feedback backend on this platform".to_owned())),
                },
            };
            *lock(&slot) = Some((device.info().clone(), device.range_deg()));
            Ok(device)
        };
        let cfg = EngineConfig::bridge_with(self.options.rate_hz, self.options.max);
        match Engine::spawn_opening(open, consumer, cfg) {
            Ok(handle) => {
                inner.running = Some(Running { handle, producer, opened, active: false });
                let state = WheelState { status: HelperStatus::failed(None, OPENING), ..WheelState::default() };
                self.set_state(inner, state);
            }
            Err(e) => {
                inner.failed_at_ms = Some(self.now_ms());
                (self.log)(&format!("ffb: failed to start force loop: {e}"));
                let state = WheelState { status: HelperStatus::failed(None, &format!("The force loop can't start: {e}")), ..WheelState::default() };
                self.set_state(inner, state);
            }
        }
    }

    /// Polls RT engine events and releases the wheel once idle for [`protocol::HELPER_IDLE_MS`].
    pub fn poll(&self) {
        let now = self.now_ms();
        let mut inner = lock(&self.inner);
        let Some(r) = inner.running.as_mut() else {
            return;
        };
        let mut ended: Option<(String, bool)> = None;
        let mut opened_now = false;
        for event in r.handle.events() {
            match event {
                EngineEvent::Priority(_) => {
                    r.active = true;
                    opened_now = true;
                }
                EngineEvent::Note(n) => {
                    let prefix = if protocol::is_optional_property_note(&n) { "ffb: note:" } else { "ffb:" };
                    (self.log)(&format!("{prefix} {n}"));
                }
                EngineEvent::Shaper(ev) => (self.log)(&format!("ffb: {}", ev.log_line())),
                EngineEvent::OpenFailed(e) | EngineEvent::Lost(e) => ended = Some(error_text(&e)),
                EngineEvent::Panicked => ended = Some(("The force loop stopped".to_owned(), false)),
            }
        }
        if let Some((error, busy)) = ended {
            if let Some(r) = inner.running.take() {
                let _ = r.handle.join();
            }
            inner.failed_at_ms = Some(now);
            (self.log)(&format!("ffb: {error}"));
            self.set_state(&mut inner, WheelState { status: HelperStatus::failed(None, &error), error_busy: busy, ..WheelState::default() });
            return;
        }
        if opened_now {
            let info = lock(&r.opened).clone();
            let (name, axes, range_deg) = info.map_or_else(|| ("wheel".to_owned(), 1, None), |(i, r)| (i.name, i.axes, r));
            (self.log)(&format!("ffb: wheel: {name}"));
            self.set_state(&mut inner, WheelState { status: HelperStatus::driving(&name, axes), active: true, error_busy: false, range_deg });
        }
        if protocol::should_release(now, inner.last_force_ms, inner.test_until_ms) {
            drop(inner);
            (self.log)("ffb: released wheel after idle timeout; it will reopen on next force.");
            self.release();
        }
    }

    /// Zeroes force and releases the wheel synchronously.
    pub fn release(&self) {
        let mut inner = lock(&self.inner);
        let Some(mut r) = inner.running.take() else {
            return;
        };
        r.producer.push(FfbSample { flags: FfbSample::FLAG_ZERO, ..FfbSample::default() });
        let _ = r.handle.join();
        self.set_state(&mut inner, WheelState::default());
    }

    /// Emergency stop and synchronous join (called on SIGINT, SIGTERM, and `Drop`).
    pub fn shutdown(&self) {
        let mut inner = lock(&self.inner);
        inner.closed = true;
        if let Some(r) = inner.running.take() {
            r.handle.stop_handle().emergency_stop();
            let _ = r.handle.join();
        }
        if !self.options.telemetry_only {
            self.set_state(&mut inner, WheelState::default());
        }
    }

    /// Spawns a 50 ms polling loop on the current Tokio runtime until shutdown/drop.
    pub fn spawn_poller(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(std::time::Duration::from_millis(50));
            loop {
                tick.tick().await;
                let Some(w) = weak.upgrade() else { return };
                if lock(&w.inner).closed {
                    return;
                }
                w.poll();
            }
        });
    }
}

impl Drop for Wheel {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn error_text(e: &BackendError) -> (String, bool) {
    let mut text = e.to_string();
    let mut busy = false;
    if let BackendError::Busy { code, .. } = e {
        busy = *code == WHEEL_BUSY_HRESULT;
        if !text.contains(WHEEL_BUSY_HR) && !text.contains(OTHER_APP_HAS_WHEEL) {
            text = if busy { format!("{text} ({WHEEL_BUSY_HR})") } else { format!("{text}: {OTHER_APP_HAS_WHEEL}") };
        }
    }
    (text, busy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ffb_core::backend::dry_run::DryEvent;
    use ffb_core::protocol::BridgeCode;

    #[test]
    fn busy_is_worded_busy() {
        let (t, busy) = error_text(&BackendError::Busy { code: WHEEL_BUSY_HRESULT, message: "SetCooperativeLevel failed".to_owned() });
        assert!(busy);
        assert_eq!(protocol::code_of_status(&HelperStatus::failed(None, &t)), BridgeCode::Busy);
        let (t, busy) = error_text(&BackendError::Busy { code: 16, message: "EBUSY".to_owned() });
        assert!(!busy);
        assert_eq!(protocol::code_of_status(&HelperStatus::failed(None, &t)), BridgeCode::Busy);
    }

    #[test]
    fn opens_with_force_and_zeroes_on_shutdown() {
        let backend = Arc::new(DryRunBackend::default());
        let wheel = Wheel::new(WheelSource::DryRun(Arc::clone(&backend)), |_| {});
        let until = Instant::now() + std::time::Duration::from_secs(5);
        while !(wheel.state().active && backend.log().is_some_and(|l| l.forces().iter().any(|f| *f > 0.0))) {
            assert!(Instant::now() < until, "wheel never drove: {:?}", wheel.state());
            wheel.push(FfbSample::force(0.5, 0.0, 0.0));
            std::thread::sleep(std::time::Duration::from_millis(2));
            wheel.poll();
        }
        assert!(wheel.state().active);
        let log = backend.log().unwrap();
        wheel.shutdown();
        assert_eq!(log.events().last(), Some(&DryEvent::StopAndZero));
        assert!(!wheel.state().active);
    }

    #[test]
    fn a_new_rotation_reopens_the_wheel_and_the_old_one_is_put_back() {
        let backend = Arc::new(DryRunBackend::default());
        let wheel = Wheel::new(WheelSource::DryRun(Arc::clone(&backend)), |_| {});
        let drive = |wheel: &Wheel| {
            let until = Instant::now() + std::time::Duration::from_secs(5);
            while !wheel.state().active {
                assert!(Instant::now() < until, "wheel never drove: {:?}", wheel.state());
                wheel.push(FfbSample::force(0.5, 0.0, 0.0));
                std::thread::sleep(std::time::Duration::from_millis(2));
                wheel.poll();
            }
        };
        let range = Some(RangeRequest { deg: 540, restore_deg: 900 });
        wheel.set_range(range);
        drive(&wheel);
        assert_eq!(wheel.state().range_deg, Some(540));
        assert_eq!(wheel.state().relay_status_json()["rangeDeg"], 540);
        let first = backend.log().unwrap();
        wheel.set_range(range);
        assert!(wheel.state().active, "the same rotation changes nothing");
        wheel.set_range(None);
        assert!(!wheel.state().active);
        assert_eq!(first.events().first(), Some(&DryEvent::Range(540)));
        assert_eq!(first.events()[first.events().len() - 2..], [DryEvent::StopAndZero, DryEvent::Range(900)]);
        drive(&wheel);
        assert_eq!(wheel.state().range_deg, None);
        assert!(wheel.state().relay_status_json().get("rangeDeg").is_none());
    }

    #[test]
    fn telemetry_only_never_opens_wheel() {
        let backend = Arc::new(DryRunBackend::default());
        let opts = WheelOptions { telemetry_only: true, ..WheelOptions::default() };
        let wheel = Wheel::with_options(WheelSource::DryRun(Arc::clone(&backend)), opts, |_| {});
        assert_eq!(protocol::code_of_status(&wheel.state().status), BridgeCode::TelemetryOnly);
        wheel.push(FfbSample::force(0.5, 0.0, 0.0));
        wheel.poll();
        assert!(backend.log().is_none());
        assert!(!wheel.state().active);
    }
}
