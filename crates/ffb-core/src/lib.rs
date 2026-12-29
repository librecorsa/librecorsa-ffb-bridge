// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Cross-platform racing wheel force-feedback engine, hardware registry, and DualSense haptics.
//!
//! Pure modules (`#![forbid(unsafe_code)]`, zero OS calls) build and test on every platform:
//!
//! - [`devices`]: 177-device USB hardware registry (`KNOWN_DEVICES`, `DOC_DEVICES`, `GAMEPADS`),
//!   FFB protocol classification, brand fallback, and hardware quirk table.
//! - [`database`]: the registry as `data/wheels.json`, its JSON Schema and `data/wheels.csv`.
//! - [`protocol`]: WebSocket bridge wire rules (`ws://127.0.0.1:18500`), [`protocol::BridgeCode`]
//!   state machine, Origin allowlist validation, and telemetry payload checks.
//! - [`shaper`]: 500 Hz force upsampling, sub-frame playback, 4 ms low-pass smoothing, 36 Hz kerb
//!   sine, 16 Hz ABS square wave, 2.3 s direction test, cap, slew limit, and deadman watchdog.
//! - [`force_writer`]: Single-writer safety wrapper enforcing finite clamping, slew limiting, idle
//!   zeroing, lock-free emergency stop, `catch_unwind` guarding, and synchronous `Drop` teardown.
//! - [`ring`]: Lock-free SPSC `rtrb` sample ring buffer with one-shot flag coalescing.
//! - [`engine`]: Real-time 500 Hz (configurable) force loop with OS thread priority promotion.
//! - [`dualsense`]: Sony DualSense / DualSense Edge USB (`0x02`), Bluetooth (`0x31` + CRC-32),
//!   Bluetooth HD haptics (`0x32` at 3 kHz), and adaptive-trigger effect encoders.
//! - [`haptics`]: Allocation-free 48 kHz DualSense HD-haptics synthesizer.
//! - [`udp`]: Rate-limited (120/s token bucket) local/LAN UDP JSON telemetry sender.
//! - [`backend`]: OS backends (Windows DirectInput 8, Linux `evdev` `FF_CONSTANT`, macOS IOKit
//!   HID for Logitech RS50/G PRO KF + classic `lg4ff` + generic HID PID, plus cross-platform
//!   [`backend::dry_run`]).

#![deny(unsafe_code)]

#[cfg(feature = "audio")]
pub mod audio;
pub mod backend;
pub mod database;
pub mod devices;
pub mod dualsense;
pub mod engine;
pub mod force_writer;
pub mod haptics;
pub mod protocol;
pub mod ring;
pub mod rt_thread;
pub mod shaper;
pub mod udp;

/// The credit the licence asks a product to show (see `LICENSE`).
pub const CREDIT: &str = "Wheel support by LibreCorsa, https://librecorsa.org";

/// Crate name, for smoke tests and diagnostics.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// Builds the example in the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct Readme;

#[cfg(test)]
mod tests {
    #[test]
    fn smoke() {
        assert_eq!(super::CRATE_NAME, "ffb-core");
    }
}
