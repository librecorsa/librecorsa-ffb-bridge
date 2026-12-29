// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Device discovery and registry matching for `--list` and `--info`.

use std::fmt::Write as _;

use ffb_core::backend::dry_run::DryRunBackend;
use ffb_core::backend::{DeviceInfo, FfbBackend};
use ffb_core::devices::{self, Identified};

/// Enumerates attached devices using the platform backend (or [`DryRunBackend`] when `dry_run` is true).
#[must_use]
pub fn enumerate_devices(dry_run: bool) -> (Vec<DeviceInfo>, &'static str) {
    if dry_run {
        return (DryRunBackend::default().enumerate(), "dry-run");
    }
    let platform = if cfg!(target_os = "macos") {
        "macOS IOKit HID"
    } else if cfg!(target_os = "windows") {
        "Windows DirectInput 8"
    } else if cfg!(target_os = "linux") {
        "Linux evdev"
    } else {
        "unsupported platform"
    };
    let devices = ffb_core::backend::native().map(|b| b.enumerate()).unwrap_or_default();
    (devices, platform)
}

/// Formats `--list` output matching each attached device against `ffb_core::devices`.
#[must_use]
pub fn format_list(devices: &[DeviceInfo], platform: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Backend: {platform}");
    if devices.is_empty() {
        let _ = writeln!(out, "No force-feedback devices found.");
        let _ = writeln!(out, "{}", empty_hint());
        return out;
    }
    let _ = writeln!(out, "Found {} force-feedback device(s):", devices.len());
    for (idx, d) in devices.iter().enumerate() {
        let match_desc = match devices::identify(d.vendor_id, d.product_id, &d.name) {
            Identified::Listed(reg) => format!("registry: {} ({:?}, {:?}, {:?})", reg.name, reg.brand, reg.kind, reg.mode),
            Identified::ByName(guess) => format!("name match: {:?} (drive: {:?})", guess.brand, guess.drive),
            Identified::ByMaker(brand) => format!("maker match: {brand:?} wheel gear"),
            Identified::Unknown => "unlisted in hardware registry".to_owned(),
        };
        let _ = writeln!(
            out,
            "  [{}] {}  ({:04x}:{:04x})  backend={}  axes={}  [{}]",
            idx + 1,
            d.name,
            d.vendor_id,
            d.product_id,
            d.backend,
            d.axes,
            match_desc
        );
    }
    out
}

/// Formats `--info` output with full capabilities, protocol classification, layouts, and quirks.
#[must_use]
pub fn format_info(devices: &[DeviceInfo], platform: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Backend: {platform}");
    let _ = writeln!(
        out,
        "Registry: {} known devices, {} doc devices, {} Sony gamepads ({} total)",
        devices::KNOWN_DEVICES.len(),
        devices::DOC_DEVICES.len(),
        devices::GAMEPADS.len(),
        devices::KNOWN_DEVICES.len() + devices::DOC_DEVICES.len() + devices::GAMEPADS.len()
    );
    if devices.is_empty() {
        let _ = writeln!(out, "\nNo force-feedback devices found.");
        let _ = writeln!(out, "{}", empty_hint());
        return out;
    }
    for (idx, d) in devices.iter().enumerate() {
        let _ = writeln!(out, "\nDevice #{}: {}", idx + 1, d.name);
        let _ = writeln!(out, "  USB ID:      {:04x}:{:04x}", d.vendor_id, d.product_id);
        let _ = writeln!(out, "  Backend:     {}", d.backend);
        let _ = writeln!(out, "  FFB axes:    {}", d.axes);
        if !d.path.is_empty() {
            let _ = writeln!(out, "  OS path:     {}", d.path);
        }
        let proto = devices::ffb_protocol(d.vendor_id, d.product_id);
        let _ = writeln!(out, "  Protocol:    {proto:?}");
        match devices::identify(d.vendor_id, d.product_id, &d.name) {
            Identified::Listed(reg) => {
                let _ = writeln!(
                    out,
                    "  Registry:    {} (brand={:?}, kind={:?}, mode={:?}, drive={:?})",
                    reg.name, reg.brand, reg.kind, reg.mode, reg.drive
                );
                if let Some(known) = devices::known_device(d.vendor_id, d.product_id) {
                    if !known.buttons.is_empty() {
                        let _ = writeln!(out, "  Buttons:     {} pre-bound (hat_dpad={})", known.buttons.len(), known.hat_dpad);
                    }
                    if let Some(p) = known.pedals {
                        let _ = writeln!(out, "  Pedals:      throttle=a{}, brake=a{}, clutch={:?}, rest={}", p.throttle, p.brake, p.clutch, p.rest);
                    }
                }
            }
            Identified::ByName(guess) => {
                let _ = writeln!(out, "  Registry:    unlisted (name guess: brand={:?}, drive={:?})", guess.brand, guess.drive);
            }
            Identified::ByMaker(brand) => {
                let _ = writeln!(out, "  Registry:    unlisted (maker of the vendor id: {brand:?})");
            }
            Identified::Unknown => {
                let _ = writeln!(out, "  Registry:    unknown");
            }
        }
        let q = devices::quirks(d.vendor_id, d.product_id);
        if q.notes.is_empty() {
            let _ = writeln!(out, "  Quirks:      none documented");
        } else {
            let _ = writeln!(out, "  Quirks:");
            for note in &q.notes {
                let _ = writeln!(out, "    - {note}");
            }
        }
    }
    out
}

fn empty_hint() -> &'static str {
    if cfg!(target_os = "macos") {
        "Tip: ensure the wheel is powered on in PC mode. On macOS, IOKit supports Logitech RS50 / G PRO (0xFFFD), classic Logitech lg4ff, and USB HID PID bases; grant Input Monitoring permission if macOS refuses open."
    } else if cfg!(target_os = "linux") {
        "Tip: ensure the wheel is in PC mode and install contrib/99-racing-wheels.rules to /etc/udev/rules.d/ for read-write /dev/input/event* access."
    } else if cfg!(target_os = "windows") {
        "Tip: ensure the wheel is switched on in PC mode with its manufacturer DirectInput driver installed."
    } else {
        "Tip: run with --dry-run to test the bridge without hardware."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_and_dry_run_devices() {
        let moza = DeviceInfo {
            name: "MOZA R9 Base".to_owned(),
            vendor_id: 0x346e,
            product_id: 0x0002,
            axes: 1,
            backend: "directinput",
            path: "{guid}".to_owned(),
        };
        let list = format_list(std::slice::from_ref(&moza), "Windows DirectInput 8");
        assert!(list.contains("346e:0002"));
        assert!(list.contains("Moza"));

        let info = format_info(std::slice::from_ref(&moza), "Windows DirectInput 8");
        assert!(info.contains("HidPid"));
        assert!(info.contains("--direction 1"));
        assert!(info.contains("throttle=a2"));

        let (dry, plat) = enumerate_devices(true);
        assert_eq!(plat, "dry-run");
        assert_eq!(dry.len(), 1);
    }
}
