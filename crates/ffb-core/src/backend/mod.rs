// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Force-feedback backends behind one safe interface: [`FfbBackend`] enumerates and opens devices,
//! [`FfbDevice`] drives one.
//!
//! - [`dry_run`]: cross-platform recorder for tests and `--dry-run`.
//! - [`macos`]: macOS IOKit HID backend (Logitech RS50 / G PRO KF vendor interface, classic
//!   Logitech `lg4ff`, generic USB HID PID, plus Sony DualSense).
//! - [`windows`]: Windows DirectInput 8 backend (`IDirectInputDevice8W` + `GUID_ConstantForce`).
//! - [`linux`]: Linux `evdev` `FF_CONSTANT` backend + `/dev/hidraw*` DualSense access.

pub mod directinput;
pub mod dry_run;
pub mod evdev_ff;
pub mod hid_pid;
pub mod hid_wheels;
pub mod lg4ff;
#[cfg(target_os = "linux")]
pub mod linux;
pub mod logitech_kf;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

use std::fmt;

use serde::Serialize;

use crate::protocol::BridgeCode;

/// Metadata for a discoverable force-feedback device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    /// Product name as reported by the OS
    pub name: String,
    pub vendor_id: u16,
    pub product_id: u16,
    /// Number of force-feedback axes (1 for a steering wheel)
    pub axes: u32,
    /// Backend identifier (`"directinput"`, `"evdev"`, `"logitech-kf"`, `"lg4ff"`, `"hid-pid"`, `"dry-run"`)
    pub backend: &'static str,
    /// OS path, location ID, or instance GUID for logs
    pub path: String,
}

/// Filter selecting which device [`FfbBackend::open`] should open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceFilter {
    /// Case-insensitive substring matched against product/instance name (`--device`)
    pub name_part: Option<String>,
    /// Exact USB `(vendor_id, product_id)` pair
    pub ids: Option<(u16, u16)>,
}

impl DeviceFilter {
    /// Returns `true` when `info` satisfies this filter.
    #[must_use]
    pub fn matches(&self, info: &DeviceInfo) -> bool {
        self.ids.is_none_or(|(v, p)| info.vendor_id == v && info.product_id == p)
            && self.name_part.as_deref().is_none_or(|part| info.name.to_lowercase().contains(&part.to_lowercase()))
    }
}

/// Options passed when opening a force-feedback device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenOptions {
    /// DirectInput Cartesian direction on the steering axis: `1` (`+X` vector, default) or `0`
    pub direction: i32,
    /// Disable the wheel's built-in centring spring (`AUTOCENTER` / `FF_AUTOCENTER`); refusals are non-fatal notes
    pub disable_autocenter: bool,
    /// Device gain in `0..=10000` (DirectInput `DIPROP_FFGAIN`, scaled to `0..=0xFFFF` on Linux `FF_GAIN`)
    pub gain: u32,
    /// A rotation to set while the wheel is open. Only classic Logitech wheels take it (macOS and Linux)
    pub range: Option<RangeRequest>,
}

impl Default for OpenOptions {
    fn default() -> Self {
        Self { direction: 1, disable_autocenter: true, gain: 10_000, range: None }
    }
}

/// The wheel's rotation, lock to lock, while it is open: set at open, put back on close (after the zero).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeRequest {
    /// The rotation to set, in degrees
    pub deg: u16,
    /// The rotation to put back, in degrees. Linux puts back what the driver reported before, when it can read it
    pub restore_deg: u16,
}

/// Errors returned when opening or driving a device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackendError {
    /// No FFB device attached, or none matched the filter
    NotFound(String),
    /// Another program holds exclusive access (`ERROR_BUSY`, `DIERR_OTHERAPPHASPRIO`, `kIOReturnExclusiveAccess`, `EBUSY`)
    Busy { code: u32, message: String },
    /// OS refused access (macOS Input Monitoring, Linux `udev` permissions)
    NotPermitted(String),
    /// Device refused to create/start a constant-force effect
    Refused(String),
    /// Device stopped responding while being driven
    Lost(String),
    /// Backend unavailable on this platform
    Unsupported(String),
    /// Other OS/driver error
    Other(String),
}

impl BackendError {
    /// Maps this error to a wire [`BridgeCode`].
    #[must_use]
    pub const fn bridge_code(&self) -> BridgeCode {
        match self {
            Self::NotFound(_) => BridgeCode::NoWheel,
            Self::Busy { .. } => BridgeCode::Busy,
            Self::NotPermitted(_) | Self::Unsupported(_) | Self::Other(_) => BridgeCode::Stopped,
            Self::Refused(_) => BridgeCode::Refused,
            Self::Lost(_) => BridgeCode::Lost,
        }
    }
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(m)
            | Self::NotPermitted(m)
            | Self::Refused(m)
            | Self::Lost(m)
            | Self::Unsupported(m)
            | Self::Other(m)
            | Self::Busy { message: m, .. } => f.write_str(m),
        }
    }
}

impl std::error::Error for BackendError {}

/// An open force-feedback device owned exclusively by one [`crate::force_writer::ForceWriter`].
pub trait FfbDevice: Send {
    /// Sends a constant force in `[-1.0, 1.0]` (`+` = turn rim right), already sanitized, capped, and slew-limited.
    fn write_force(&mut self, force: f32) -> Result<(), BackendError>;
    /// Updates rev LEDs (bitmask, lowest LED first); unsupported devices ignore this cleanly.
    fn set_rev_leds(&mut self, leds: u16) -> Result<(), BackendError>;
    /// Sends neutral torque and stops effects; invoked on every exit path.
    fn stop_and_zero(&mut self) -> Result<(), BackendError>;
    /// Metadata for this open device.
    fn info(&self) -> &DeviceInfo;
    /// The rotation set from [`OpenOptions::range`], in degrees, as the wheel took it. `None` when none was set:
    /// none asked for, a wheel without a command for it, or the command was refused.
    fn range_deg(&self) -> Option<u16> {
        None
    }
    /// Drains diagnostic notes accumulated since the last call.
    fn take_notes(&mut self) -> Vec<String> {
        Vec::new()
    }
}

impl<D: FfbDevice + ?Sized> FfbDevice for Box<D> {
    fn write_force(&mut self, force: f32) -> Result<(), BackendError> {
        (**self).write_force(force)
    }
    fn set_rev_leds(&mut self, leds: u16) -> Result<(), BackendError> {
        (**self).set_rev_leds(leds)
    }
    fn stop_and_zero(&mut self) -> Result<(), BackendError> {
        (**self).stop_and_zero()
    }
    fn info(&self) -> &DeviceInfo {
        (**self).info()
    }
    fn range_deg(&self) -> Option<u16> {
        (**self).range_deg()
    }
    fn take_notes(&mut self) -> Vec<String> {
        (**self).take_notes()
    }
}

/// Platform backend able to enumerate and open force-feedback devices.
pub trait FfbBackend {
    /// Lists attached force-feedback devices without taking exclusive ownership.
    fn enumerate(&self) -> Vec<DeviceInfo>;
    /// Opens the first device matching `filter`.
    fn open(&self, filter: &DeviceFilter, opts: &OpenOptions) -> Result<Box<dyn FfbDevice>, BackendError>;
}

/// Returns this platform's native backend (IOKit on macOS, DirectInput on Windows, evdev on Linux).
#[must_use]
pub fn native() -> Option<Box<dyn FfbBackend>> {
    native_with(crate::engine::RATE_HZ, 1.0)
}

/// Returns this platform's native backend configured with diagnostic `rate_hz` and `max` cap.
#[must_use]
pub fn native_with(rate_hz: u32, max: f64) -> Option<Box<dyn FfbBackend>> {
    #[cfg(target_os = "macos")]
    return Some(Box::new(macos::MacBackend { rate_hz, max }));
    #[cfg(target_os = "windows")]
    return Some(Box::new(windows::DirectInputBackend { rate_hz, max }));
    #[cfg(target_os = "linux")]
    {
        let _ = (rate_hz, max);
        Some(Box::new(linux::EvdevBackend))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        let _ = (rate_hz, max);
        None
    }
}
