// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Pure Windows DirectInput 8 constant-force rules (following Microsoft's `FFConst` sample and
//! SDL's DirectInput haptics), testable on any OS.
//!
//! One infinite constant-force effect on the steering axis (`X` when it is an FFB actuator),
//! Cartesian coordinates with object offsets, full gain, no trigger button, and explicit `+X`
//! direction (`1`) by default (MOZA's DirectInput driver outputs zero torque for `FFConst`'s `0`).
//! Because a DirectInput direction points *from* the force source, `+magnitude` along `+X` pushes
//! the rim left; sim force (`+ = right`) is therefore negated.

#![forbid(unsafe_code)]

use std::cmp::Reverse;

use crate::devices::steering_rank;
use crate::protocol::{BridgeCode, WHEEL_BUSY_HRESULT};

pub const DISCL_EXCLUSIVE: u32 = 0x1;
pub const DISCL_BACKGROUND: u32 = 0x8;
pub const DIEFF_OBJECTOFFSETS: u32 = 0x2;
pub const DIEFF_CARTESIAN: u32 = 0x10;
pub const DIEP_TYPESPECIFICPARAMS: u32 = 0x100;
pub const DIEB_NOTRIGGER: u32 = 0xffff_ffff;
pub const INFINITE: u32 = 0xffff_ffff;
pub const DISFFC_RESET: u32 = 0x1;
pub const DISFFC_SETACTUATORSON: u32 = 0x10;
pub const DIPROP_FFGAIN: usize = 7;
pub const DIPROP_AUTOCENTER: usize = 9;
pub const DIPROPAUTOCENTER_OFF: u32 = 0;
pub const DI_FFNOMINALMAX: i32 = 10_000;
pub const DI8DEVTYPE_DRIVING: u32 = 0x16;
pub const DIDFT_AXIS: u32 = 0x3;
pub const DIDOI_FFACTUATOR: u32 = 0x1;
/// `DIJOFS_X`: X-axis byte offset in `c_dfDIJoystick`
pub const DIJOFS_X: u32 = 0;
pub const DIERR_OTHERAPPHASPRIO: u32 = 0x8007_0005;
/// `GUID_ConstantForce` `{13541C20-8E33-11D0-9AD0-00A0C9A06E35}`
pub const GUID_CONSTANT_FORCE: (u32, u16, u16, [u8; 8]) = (0x1354_1c20, 0x8e33, 0x11d0, [0x9a, 0xd0, 0x00, 0xa0, 0xc9, 0xa0, 0x6e, 0x35]);
/// Delay between re-acquire attempts after a lost wheel (ms)
pub const RETRY_MS: u64 = 500;

/// Converts shaped sim force (`+ = right`) to `DICONSTANTFORCE.lMagnitude` (`-10000..=10000`,
/// banker's rounding).
#[must_use]
pub fn magnitude(force: f64) -> i32 {
    let f = if force.is_finite() { force.clamp(-1.0, 1.0) } else { 0.0 };
    #[allow(clippy::cast_possible_truncation)]
    let m = (-f * f64::from(DI_FFNOMINALMAX)).round_ties_even() as i32;
    m
}

/// Normalises `--direction 0|1`: `0` stays `0`, anything else becomes `1` (`+X`).
#[must_use]
pub const fn direction_arg(v: i64) -> i32 {
    if v == 0 { 0 } else { 1 }
}

/// Picks the steering axis offset among FFB actuators: `DIJOFS_X` if present, else the first.
#[must_use]
pub fn pick_steering_axis(ff_axes: &[u32]) -> Option<u32> {
    if ff_axes.contains(&DIJOFS_X) { Some(DIJOFS_X) } else { ff_axes.first().copied() }
}

/// Force-feedback device candidate returned by `EnumDevices`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub name: String,
    pub product: String,
    pub dev_type: u32,
    pub vendor_id: u16,
    pub product_id: u16,
}

impl Candidate {
    /// True for a driving device (`DI8DEVTYPE_DRIVING` in low byte).
    #[must_use]
    pub const fn is_wheel(&self) -> bool {
        self.dev_type & 0xff == DI8DEVTYPE_DRIVING
    }
}

/// Orders candidate indices matching the optional `filter`: the surest wheel base first ([`steering_rank`]),
/// then driving-type devices, then enumeration order.
#[must_use]
pub fn candidates(all: &[Candidate], filter: Option<&str>) -> Vec<usize> {
    let f = filter.map(str::to_lowercase);
    let mut v: Vec<usize> = (0..all.len())
        .filter(|&i| f.as_deref().is_none_or(|f| all[i].name.to_lowercase().contains(f) || all[i].product.to_lowercase().contains(f)))
        .collect();
    v.sort_by_key(|&i| (Reverse(steering_rank(all[i].vendor_id, all[i].product_id, &all[i].name)), !all[i].is_wheel(), i));
    v
}

/// Maps well-known DirectInput busy `HRESULT`s to [`BridgeCode::Busy`].
#[must_use]
pub const fn bridge_code_for_hresult(hr: u32) -> Option<BridgeCode> {
    match hr {
        WHEEL_BUSY_HRESULT | DIERR_OTHERAPPHASPRIO => Some(BridgeCode::Busy),
        _ => None,
    }
}

/// Optional DirectInput property whose refusal is logged as a non-fatal note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Property {
    Autocentre,
    Gain,
}

/// Diagnostic note for a refused optional property (never fatal: e.g. Simagic Alpha EVO refuses
/// `DIPROP_AUTOCENTER` with `ERROR_BUSY` while still accepting constant-force effects).
#[must_use]
pub fn property_note(p: Property, hr: u32) -> String {
    match p {
        Property::Autocentre => format!(
            "The wheel refused SetProperty(autocentre) (0x{hr:08X}); carrying on. If the rim pulls to the centre by itself, turn the centring spring off in the wheel's own software"
        ),
        Property::Gain => format!("The wheel refused SetProperty(gain) (0x{hr:08X}); carrying on"),
    }
}

/// Formats `"{what} failed (0x{hr:08X})"`.
#[must_use]
pub fn di_error(what: &str, hr: u32) -> String {
    format!("{what} failed (0x{hr:08X})")
}

pub const OTHER_APP_MESSAGE: &str = "another program has the wheel's force feedback (close the other sim, then restart the bridge)";
pub const LOST_RETRYING_MESSAGE: &str = "Lost the wheel (unplugged, or another program took its force feedback); retrying";

/// Formats `"No device took a force-feedback effect (…)"` with refusal reasons.
#[must_use]
pub fn no_effect_message(refusals: &[String]) -> String {
    format!(
        "No device took a force-feedback effect ({}). Check the wheel is in PC mode with its own driver installed (Fanatec: PC mode, Fanatec driver and firmware), and close any other program using it (FanaLab, Steam Input, another sim).",
        refusals.join("; ")
    )
}

/// Error message when no candidate matches (with or without `--device`).
#[must_use]
pub fn no_device_message(filter: Option<&str>) -> String {
    filter.map_or_else(
        || "No force-feedback wheel found (is it switched on and plugged in?)".to_owned(),
        |f| format!("No force-feedback device matches \"{f}\" (run with --list)"),
    )
}

/// Log line when one candidate refuses FFB and another follows.
#[must_use]
pub fn trying_next_message(label: &str, reason: &str) -> String {
    format!("{label} refused force feedback ({reason}); trying the next one")
}

/// Disambiguates multiple candidates with a `(#N)` suffix when `count > 1`.
#[must_use]
pub fn candidate_label(name: &str, index: usize, count: usize) -> String {
    if count > 1 { format!("{name} (#{})", index + 1) } else { name.to_owned() }
}

/// Start-of-driving log line.
#[must_use]
pub fn driving_log(name: &str, rate_hz: u32, max: f64) -> String {
    format!("Driving {name} at {rate_hz} Hz, output cap {:.0}%. Ctrl+C to stop.", max * 100.0)
}

/// Deduplicates unchanged `lMagnitude` values so `SetParameters` is only called on change.
#[derive(Clone, Copy, Debug, Default)]
pub struct MagnitudeGate {
    last: Option<i32>,
}

impl MagnitudeGate {
    /// Returns `Some(magnitude)` when changed, or `None` if identical to the previous write.
    pub fn next(&mut self, magnitude: i32) -> Option<i32> {
        if self.last == Some(magnitude) {
            return None;
        }
        self.last = Some(magnitude);
        Some(magnitude)
    }

    /// Forces the next write through (used after re-acquiring a lost device).
    pub fn reset(&mut self) {
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magnitudes_round_like_csharp() {
        assert_eq!(magnitude(1.0), -10_000);
        assert_eq!(magnitude(-0.25), 2500);
        assert_eq!(magnitude(0.000_05), 0, "−0.5 rounds to even 0");
        assert_eq!(magnitude(0.000_35), -4, "−3.5 rounds to even −4");
        assert_eq!(magnitude(0.000_45), -4, "−4.5 rounds to even −4");
        assert_eq!(magnitude(-0.000_25), 2, "2.5 rounds to even 2");
        assert_eq!(magnitude(f64::NAN), 0);
        assert_eq!(magnitude(3.0), -10_000);
    }

    fn unlisted() -> Candidate {
        Candidate { name: String::new(), product: String::new(), dev_type: 0, vendor_id: 0, product_id: 0 }
    }

    #[test]
    fn wheels_first_then_enumeration_order() {
        let all = vec![
            Candidate { name: "FANATEC Pedals".into(), product: "p".into(), dev_type: 0x14, ..unlisted() },
            Candidate { name: "MOZA R9 Base".into(), product: "MOZA R9".into(), dev_type: 0x0116, ..unlisted() },
            Candidate { name: "Joystick".into(), product: "j".into(), dev_type: 0x14, ..unlisted() },
            Candidate { name: "Simagic Alpha".into(), product: "Alpha".into(), dev_type: 0x16, ..unlisted() },
        ];
        assert_eq!(candidates(&all, None), [1, 3, 2, 0], "pedals last, though they came first");
        assert_eq!(candidates(&all, Some("alpha")), [3]);
        assert!(candidates(&all, Some("nothing")).is_empty());
    }

    #[test]
    fn busy_codes_and_notes() {
        assert_eq!(bridge_code_for_hresult(0x8007_00aa), Some(BridgeCode::Busy));
        assert_eq!(bridge_code_for_hresult(DIERR_OTHERAPPHASPRIO), Some(BridgeCode::Busy));
        assert_eq!(bridge_code_for_hresult(0x8004_0201), None);
        let note = property_note(Property::Autocentre, 0x8007_00aa);
        assert!(note.starts_with("The wheel refused SetProperty(autocentre) (0x800700AA); carrying on. If the rim"));
        assert!(crate::protocol::is_optional_property_note(&note));
        assert!(crate::protocol::is_optional_property_note(&property_note(Property::Gain, 0x8007_00aa)));
        assert_eq!(di_error("Acquire", 0x8007_0005), "Acquire failed (0x80070005)");
        assert_eq!(pick_steering_axis(&[4, 0]), Some(0));
        assert_eq!(pick_steering_axis(&[4]), Some(4));
        assert_eq!(direction_arg(0), 0);
        assert_eq!(direction_arg(7), 1);
        assert_eq!(no_device_message(Some("CSL")), "No force-feedback device matches \"CSL\" (run with --list)");
        assert_eq!(candidate_label("CSL Elite", 1, 2), "CSL Elite (#2)");
        assert_eq!(candidate_label("CSL Elite", 0, 1), "CSL Elite");
        assert_eq!(driving_log("MOZA R9", 500, 0.25), "Driving MOZA R9 at 500 Hz, output cap 25%. Ctrl+C to stop.");
    }

    #[test]
    fn only_changes_go_out() {
        let mut g = MagnitudeGate::default();
        assert_eq!(g.next(0), Some(0));
        assert_eq!(g.next(0), None);
        assert_eq!(g.next(5), Some(5));
        g.reset();
        assert_eq!(g.next(5), Some(5));
    }
}
