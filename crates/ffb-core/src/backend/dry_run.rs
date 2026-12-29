// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Recording backend that touches no hardware, used by tests and `--dry-run`.

#![forbid(unsafe_code)]

use std::sync::{Arc, Mutex, PoisonError};

use super::{BackendError, DeviceFilter, DeviceInfo, FfbBackend, FfbDevice, OpenOptions};

/// One recorded call on [`DryRunDevice`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DryEvent {
    Force(f32),
    RevLeds(u16),
    StopAndZero,
    /// The rotation set, in degrees: at open, and put back after the stop
    Range(u16),
}

/// Thread-safe event log recorded by [`DryRunDevice`].
#[derive(Clone, Debug, Default)]
pub struct DryLog(Arc<Mutex<Vec<DryEvent>>>);

impl DryLog {
    fn push(&self, e: DryEvent) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).push(e);
    }

    /// Every recorded event in order.
    #[must_use]
    pub fn events(&self) -> Vec<DryEvent> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Force values written, in order.
    #[must_use]
    pub fn forces(&self) -> Vec<f32> {
        self.events().into_iter().filter_map(|e| if let DryEvent::Force(f) = e { Some(f) } else { None }).collect()
    }
}

/// Virtual force-feedback device that records writes into a [`DryLog`].
#[derive(Debug)]
pub struct DryRunDevice {
    info: DeviceInfo,
    log: DryLog,
    /// The rotation set and the one to put back
    range: Option<(u16, u16)>,
    /// Optional fault injection: fail every write after this many writes (tests lost-wheel path)
    pub fail_after: Option<usize>,
    writes: usize,
}

impl DryRunDevice {
    /// Creates a recorder device and its shared log.
    #[must_use]
    pub fn new() -> (Self, DryLog) {
        let log = DryLog::default();
        let info =
            DeviceInfo { name: "Dry run (no wheel)".to_owned(), vendor_id: 0, product_id: 0, axes: 1, backend: "dry-run", path: String::new() };
        (Self { info, log: log.clone(), range: None, fail_after: None, writes: 0 }, log)
    }
}

impl FfbDevice for DryRunDevice {
    fn write_force(&mut self, force: f32) -> Result<(), BackendError> {
        self.writes += 1;
        if self.fail_after.is_some_and(|n| self.writes > n) {
            return Err(BackendError::Lost("Lost the wheel (dry run)".to_owned()));
        }
        self.log.push(DryEvent::Force(force));
        Ok(())
    }

    fn set_rev_leds(&mut self, leds: u16) -> Result<(), BackendError> {
        self.log.push(DryEvent::RevLeds(leds));
        Ok(())
    }

    fn stop_and_zero(&mut self) -> Result<(), BackendError> {
        self.log.push(DryEvent::StopAndZero);
        if let Some((_, restore)) = self.range.take() {
            self.log.push(DryEvent::Range(restore));
        }
        Ok(())
    }

    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn range_deg(&self) -> Option<u16> {
        self.range.map(|(deg, _)| deg)
    }
}

/// Virtual backend exposing one [`DryRunDevice`]. Each `open` replaces [`DryRunBackend::log`].
#[derive(Debug, Default)]
pub struct DryRunBackend {
    last: Mutex<Option<DryLog>>,
}

impl DryRunBackend {
    /// Returns the log of the most recently opened device.
    #[must_use]
    pub fn log(&self) -> Option<DryLog> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl FfbBackend for DryRunBackend {
    fn enumerate(&self) -> Vec<DeviceInfo> {
        vec![DryRunDevice::new().0.info]
    }

    fn open(&self, filter: &DeviceFilter, opts: &OpenOptions) -> Result<Box<dyn FfbDevice>, BackendError> {
        let (mut dev, log) = DryRunDevice::new();
        if !filter.matches(&dev.info) {
            return Err(BackendError::NotFound("No force-feedback wheel found".to_owned()));
        }
        // Records the rotation as a classic Logitech wheel takes it
        if let Some(r) = opts.range {
            let deg = super::lg4ff::range_deg(r.deg);
            dev.log.push(DryEvent::Range(deg));
            dev.range = Some((deg, super::lg4ff::range_deg(r.restore_deg)));
        }
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(log);
        Ok(Box::new(dev))
    }
}
