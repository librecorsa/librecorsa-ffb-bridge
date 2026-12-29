// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Pure Linux `evdev` force-feedback math and diagnostics, testable on any OS.
//!
//! Uses one infinite `FF_CONSTANT` effect updated in place, with `FF_GAIN` full and
//! `FF_AUTOCENTER` disabled. Direction `0x4000` (90°, along `+X`) with negated sim force matches
//! `hid-pidff` and `hid-lg4ff` (`ff-memless` computes `sin(direction) * level`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;

use super::{RangeRequest, lg4ff};

/// Effect direction: `0x4000` = 90°, along `+X`.
pub const DIRECTION_X: u16 = 0x4000;
/// `FF_GAIN` full scale.
pub const GAIN_MAX: u16 = 0xffff;
/// Replay length 0 = infinite duration.
pub const REPLAY_INFINITE_MS: u16 = 0;

/// Converts sim force (`+ = right`) to `FF_CONSTANT` level: `round(-force * 0x7fff)`; non-finite → `0`.
#[must_use]
pub fn level(force: f64) -> i16 {
    let f = if force.is_finite() { force.clamp(-1.0, 1.0) } else { 0.0 };
    #[allow(clippy::cast_possible_truncation)]
    let l = (-f * f64::from(i16::MAX)).round() as i16;
    l
}

/// Scales a `0..=10000` gain (DirectInput convention) to Linux `FF_GAIN` (`0..=0xFFFF`).
#[must_use]
pub fn gain(gain_10k: u32) -> u16 {
    let g = u64::from(gain_10k.min(10_000));
    u16::try_from(g * u64::from(GAIN_MAX) / 10_000).unwrap_or(GAIN_MAX)
}

/// Guidance message when `/dev/input/event*` denies read-write access.
#[must_use]
pub fn permission_hint(path: &str, vendor_id: u16, product_id: u16) -> String {
    format!(
        "Opening {path} for force feedback was refused: install contrib/99-racing-wheels.rules (or add SUBSYSTEM==\"input\", ATTRS{{idVendor}}==\"{vendor_id:04x}\", ATTRS{{idProduct}}==\"{product_id:04x}\", MODE=\"0660\", TAG+=\"uaccess\" to /etc/udev/rules.d/99-racing-wheels.rules), then run sudo udevadm control --reload-rules && sudo udevadm trigger and replug the wheel"
    )
}

/// Error message when uploading an effect returns `EBUSY`.
pub const EBUSY_MESSAGE: &str = "another program has the wheel's force feedback (close the other sim, then restart the bridge)";

/// Sets `want` through a classic Logitech wheel's `range` file (hid-lg4ff's sysfs file: reads the
/// current rotation, takes a new one). Returns the rotation set, as the driver reads it back, and the
/// one to put back (what the file read before, else the player's). `None` when the driver didn't take
/// it: the driver ignores a rotation it can't apply.
pub fn set_range_file(file: &Path, want: RangeRequest, name: &str, notes: &mut Vec<String>) -> Option<(u16, u16)> {
    let read = || fs::read_to_string(file).ok().and_then(|s| s.trim().parse::<u16>().ok());
    let before = read();
    let deg = lg4ff::range_deg(want.deg);
    if let Err(e) = fs::write(file, format!("{deg}\n")) {
        notes.push(format!(
            "Couldn't set the {name}'s rotation ({}: {e}); it keeps its own. A udev rule that lets your user write that file allows it",
            file.display()
        ));
        return None;
    }
    let restore = before.unwrap_or_else(|| lg4ff::range_deg(want.restore_deg));
    match read() {
        Some(now) if now == deg || before.is_some_and(|b| b != now) => {
            notes.push(format!("Set the {name} to {now}° of rotation, as asked"));
            Some((now, restore))
        }
        now => {
            notes.push(format!("The {name}'s driver didn't take {deg}° of rotation (it reads {now:?}); it keeps its own"));
            // Whatever it did, put the rotation back as it was
            if now.is_some_and(|n| n != restore) {
                let _ = fs::write(file, format!("{restore}\n"));
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_file_is_set_read_back_and_kept_to_put_back() {
        let dir = std::env::temp_dir().join(format!("librecorsa-range-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("range");
        let mut notes = Vec::new();
        fs::write(&file, "900\n").unwrap();
        assert_eq!(set_range_file(&file, RangeRequest { deg: 540, restore_deg: 720 }, "G29", &mut notes), Some((540, 900)));
        assert_eq!(fs::read_to_string(&file).unwrap().trim(), "540");
        // Clamped as the wheel takes it; nothing readable before: the player's is put back
        fs::write(&file, "x\n").unwrap();
        assert_eq!(set_range_file(&file, RangeRequest { deg: 1080, restore_deg: 720 }, "G29", &mut notes), Some((900, 720)));
        // A file that can't be written: nothing set
        assert_eq!(set_range_file(&dir.join("none/range"), RangeRequest { deg: 540, restore_deg: 900 }, "G29", &mut notes), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn levels_and_gain() {
        assert_eq!(level(0.0), 0);
        assert_eq!(level(1.0), -0x7fff);
        assert_eq!(level(-1.0), 0x7fff);
        assert_eq!(level(-0.5), 16_384);
        assert_eq!(level(f64::INFINITY), 0);
        assert_eq!(gain(10_000), 0xffff);
        assert_eq!(gain(5000), 0x7fff);
        assert_eq!(gain(99_999), 0xffff);
        for i in -20..=20 {
            let f = f64::from(i) / 20.0;
            let byte = i32::from(super::super::lg4ff::level_for_force(f)) - 0x80;
            assert_eq!(i32::from(level(f)).signum(), byte.signum(), "{f}");
        }
        assert!(permission_hint("/dev/input/event7", 0x346e, 0x0006).contains("ATTRS{idVendor}==\"346e\""));
    }
}
