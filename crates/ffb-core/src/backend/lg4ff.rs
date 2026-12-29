// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Classic Logitech wheels (Driving Force GT, G25, G27, G29, G923 for PlayStation in PC mode): the
//! 7-byte commands sent in the wheel's first Generic Desktop output report.
//!
//! The first byte says what a command does. For force commands the high nibble picks the force
//! slots (one bit each) and the low nibble the operation: `1` download and play, `3` stop, `4`
//! turn the centring spring on, `5` turn it off, `0xe` set it. `0xf8` starts an extended command:
//! `0x81` rotation range, `0x12` rev lights.

#![forbid(unsafe_code)]

use super::hid_pid::{FieldLayout, force_to_raw};

/// One 7-byte command payload written to the wheel's first Generic Desktop output report.
pub type Command = [u8; 7];

/// Constant force (type `0x08`) in slot 1. `0x80` is the middle of the range, so it stops the slot.
#[must_use]
pub const fn constant_force(level: u8) -> Command {
    if level == 0x80 { [0x13, 0, 0, 0, 0, 0, 0] } else { [0x11, 0x08, level, 0x80, 0, 0, 0] }
}

/// Converts sim force (`[-1, 1]`, `+ = right`) to the `0x00..=0xFF` unsigned level byte (`0x80` neutral).
#[must_use]
pub fn level_for_force(force: f64) -> u8 {
    let raw = force_to_raw(&LEVEL_FIELD, -force);
    u8::try_from(raw).unwrap_or(0x80)
}

const LEVEL_FIELD: FieldLayout = FieldLayout { bit_offset: 0, bit_size: 8, min: 0, max: 255, signed: false, usages: None };

/// The rotation these wheels take, lock to lock, in degrees.
pub const RANGE_MIN_DEG: u16 = 40;
pub const RANGE_MAX_DEG: u16 = 900;

/// `deg` clamped to [`RANGE_MIN_DEG`]..=[`RANGE_MAX_DEG`].
#[must_use]
pub fn range_deg(deg: u16) -> u16 {
    deg.clamp(RANGE_MIN_DEG, RANGE_MAX_DEG)
}

/// Sets the lock-to-lock steering rotation in degrees (see [`range_deg`]).
#[must_use]
pub const fn range(deg: u16) -> Command {
    let [lo, hi] = deg.to_le_bytes();
    [0xf8, 0x81, lo, hi, 0, 0, 0]
}

/// Rev lights: bit 0 is the first of five, bit 4 the last.
#[must_use]
pub const fn leds(mask: u16) -> Command {
    [0xf8, 0x12, (mask & 0x1f) as u8, 0, 0, 0, 0]
}

/// Turns the wheel's own centring spring off, so that it does not fight the sim's force.
pub const AUTOCENTER_OFF: Command = [0xf5, 0, 0, 0, 0, 0, 0];

/// Gives the wheel its full-strength centring spring back when the bridge lets go: set the spring
/// (slope `7` on both sides, clip level `0xff`), then turn it on.
pub const AUTOCENTER_FULL: [Command; 2] = [[0xfe, 0x0d, 0x07, 0x07, 0xff, 0, 0], [0x14, 0, 0, 0, 0, 0, 0]];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_bytes() {
        assert_eq!(constant_force(0x80), [0x13, 0, 0, 0, 0, 0, 0]);
        assert_eq!(constant_force(0xc0), [0x11, 0x08, 0xc0, 0x80, 0, 0, 0]);
        assert_eq!(range(900), [0xf8, 0x81, 0x84, 0x03, 0, 0, 0]);
        assert_eq!((range_deg(360), range_deg(1080), range_deg(10)), (360, 900, 40));
        assert_eq!(leds(0b1_0101), [0xf8, 0x12, 0x15, 0, 0, 0, 0]);
        assert_eq!(leds(0xff), [0xf8, 0x12, 0x1f, 0, 0, 0, 0]);
        assert_eq!(AUTOCENTER_OFF, [0xf5, 0, 0, 0, 0, 0, 0]);
        assert_eq!(AUTOCENTER_FULL, [[0xfe, 0x0d, 0x07, 0x07, 0xff, 0, 0], [0x14, 0, 0, 0, 0, 0, 0]]);
    }

    #[test]
    fn levels() {
        assert_eq!(level_for_force(0.0), 0x80);
        assert_eq!(level_for_force(1.0), 0x00, "+ = right is a − PID magnitude");
        assert_eq!(level_for_force(-1.0), 0xff);
        assert_eq!(level_for_force(f64::NAN), 0x80);
    }
}
