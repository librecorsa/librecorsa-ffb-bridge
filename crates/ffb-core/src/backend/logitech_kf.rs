// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Logitech RS50 / G PRO direct-drive constant-force ("KF") vendor HID protocol (usage page
//! `0xFFFD`, 64-byte output report `0x01`), following mescon's protocol documentation for the
//! out-of-tree Linux driver (section 4).
//!
//! Stream packets (`0x01`) carry duplicated 16-bit offset-binary torque (`0x0000` full left,
//! `0x8000` neutral, `0xFFFF` full right; `+` turns right without sign inversion) and a rolling
//! sequence byte at offset 5. Clean teardown transmits 20 neutral packets 1 ms apart, followed by
//! stop (`0x04`) and arm (`0x03`). TrueForce's 68-packet init sequence is deliberately omitted so
//! abnormal exit can never lock the base into an unrecoverable state.

#![forbid(unsafe_code)]

pub const VENDOR_ID: u16 = 0x046d;
pub const FORCE_USAGE_PAGE: u16 = 0xfffd;
pub const REPORT_ID: u8 = 0x01;
pub const REPORT_LEN: usize = 64;
pub const CMD_STREAM: u8 = 0x01;
pub const CMD_START: u8 = 0x03;
pub const CMD_STOP: u8 = 0x04;
pub const FORCE_NEUTRAL: u16 = 0x8000;
/// Neutral packets transmitted 1 ms apart before stop (`0x04`) and arm (`0x03`)
pub const RELEASE_NEUTRAL_PACKETS: usize = 20;
/// Sustained packet failures for this duration (s) declare the wheel lost
pub const LOST_AFTER_S: f64 = 0.25;
/// Helper defaults and bounds
pub const DEFAULT_MAX: f64 = 0.25;
pub const RATE_RANGE: (u32, u32) = (250, 1000);
pub const DEFAULT_RATE: u32 = 1000;

/// macOS IOKit `IOReturn` codes distinguished by open diagnostics.
pub const K_IO_RETURN_EXCLUSIVE_ACCESS: u32 = 0xe000_02c5;
pub const K_IO_RETURN_NOT_PRIVILEGED: u32 = 0xe000_02c1;
pub const K_IO_RETURN_NOT_PERMITTED: u32 = 0xe000_02e2;

/// Encodes force `[-1, 1]` as 16-bit offset binary (`0x0000..=0xFFFF`, `0x8000` = neutral).
#[must_use]
pub fn offset_binary(f: f64) -> u16 {
    let f = if f.is_finite() { f.clamp(-1.0, 1.0) } else { 0.0 };
    #[allow(clippy::cast_possible_truncation)]
    let v = (f * 32767.0).round() as i32;
    u16::try_from(i32::from(FORCE_NEUTRAL) + v).unwrap_or(FORCE_NEUTRAL)
}

/// Stateful 64-byte KF packet encoder with rolling sequence counter (starting at 1).
#[derive(Clone, Debug)]
pub struct KfEncoder {
    seq: u8,
}

impl Default for KfEncoder {
    fn default() -> Self {
        Self { seq: 1 }
    }
}

impl KfEncoder {
    /// Builds one 64-byte report (`[report_id, ...]`). For `CMD_STREAM`, writes `force` in bytes
    /// `6..=7` and duplicates it in `8..=9`.
    pub fn packet(&mut self, cmd: u8, force: u16) -> [u8; REPORT_LEN] {
        let mut buf = [0u8; REPORT_LEN];
        buf[0] = REPORT_ID;
        buf[4] = cmd;
        buf[5] = self.seq;
        self.seq = self.seq.wrapping_add(1);
        if cmd == CMD_STREAM {
            let [lo, hi] = force.to_le_bytes();
            (buf[6], buf[7], buf[8], buf[9]) = (lo, hi, lo, hi);
        }
        buf
    }

    /// Builds a force stream packet for `f` in `[-1, 1]` (`+ = right`).
    pub fn stream(&mut self, f: f64) -> [u8; REPORT_LEN] {
        self.packet(CMD_STREAM, offset_binary(f))
    }

    /// Builds the clean teardown sequence: 20 neutral stream packets, then `CMD_STOP` and `CMD_START`.
    pub fn release(&mut self) -> Vec<[u8; REPORT_LEN]> {
        let mut v: Vec<[u8; REPORT_LEN]> = (0..RELEASE_NEUTRAL_PACKETS).map(|_| self.packet(CMD_STREAM, FORCE_NEUTRAL)).collect();
        v.push(self.packet(CMD_STOP, 0));
        v.push(self.packet(CMD_START, 0));
        v
    }
}

/// Supported Logitech KF models in probe priority order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KfModel {
    pub product_id: u16,
    pub name: &'static str,
}

pub const MODELS: [KfModel; 3] = [
    KfModel { product_id: 0xc276, name: "Logitech RS50" },
    KfModel { product_id: 0xc272, name: "Logitech G PRO (or an RS50 in compatibility mode)" },
    KfModel { product_id: 0xc268, name: "Logitech G PRO for PlayStation" },
];

/// True when an interface is the `0xFFFD` force interface (`>= 64`-byte output report).
#[must_use]
pub fn is_force_interface(usage_page: u16, max_output_report: usize) -> bool {
    usage_page == FORCE_USAGE_PAGE && max_output_report >= REPORT_LEN
}

/// Human-readable macOS open failure diagnostics.
#[must_use]
pub fn open_failure_message(found: bool, busy: bool, last_err: u32) -> String {
    if !found {
        "No force-feedback wheel found (is it switched on and plugged in? On macOS the bridge drives Logitech RS50 / G PRO, classic Logitech lg4ff, and USB HID PID wheels in PC mode)"
            .to_owned()
    } else if busy {
        format!("Opening the wheel failed: another program has the wheel's force feedback (IOReturn 0x{last_err:08x})")
    } else if last_err == K_IO_RETURN_NOT_PERMITTED || last_err == K_IO_RETURN_NOT_PRIVILEGED {
        format!(
            "macOS refused to open the wheel's force interface (IOReturn 0x{last_err:08x}): allow the terminal that runs the bridge under System Settings > Privacy & Security > Input Monitoring, then restart the bridge"
        )
    } else {
        format!("Opening the wheel's force interface failed (IOReturn 0x{last_err:08x})")
    }
}

/// Message when the initial neutral packet is refused.
#[must_use]
pub fn refused_message(name: &str, err: u32) -> String {
    format!("No device took a force-feedback effect: the {name} refused the first force packet (IOReturn 0x{err:08x})")
}

/// Message when sustained packet writes fail past [`LOST_AFTER_S`].
#[must_use]
pub fn lost_message(err: u32) -> String {
    format!("Lost the wheel (unplugged, switched off or taken; IOReturn 0x{err:08x})")
}

/// Tracks consecutive write failures: logs the first, declares loss after [`LOST_AFTER_S`], resets on any success.
#[derive(Clone, Copy, Debug, Default)]
pub struct LossTracker {
    first_fail: Option<f64>,
}

/// Classification of one write result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PacketOutcome {
    Ok,
    FirstFailure,
    Failing,
    Lost,
}

impl LossTracker {
    /// Updates failure state for a write at time `t` (s).
    pub fn record(&mut self, t: f64, ok: bool) -> PacketOutcome {
        if ok {
            self.first_fail = None;
            return PacketOutcome::Ok;
        }
        match self.first_fail {
            None => {
                self.first_fail = Some(t);
                PacketOutcome::FirstFailure
            }
            Some(t0) if t - t0 > LOST_AFTER_S => PacketOutcome::Lost,
            Some(_) => PacketOutcome::Failing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offset_binary_spans_the_range() {
        assert_eq!(offset_binary(0.0), 0x8000);
        assert_eq!(offset_binary(1.0), 0xffff);
        assert_eq!(offset_binary(-1.0), 0x0001);
        assert_eq!(offset_binary(5.0), 0xffff);
        assert_eq!(offset_binary(f64::NAN), 0x8000);
        assert_eq!(offset_binary(0.5 / 32767.0), 0x8001);
        assert_eq!(offset_binary(-0.5 / 32767.0), 0x7fff);
    }

    #[test]
    fn packets_are_the_helpers() {
        let mut e = KfEncoder::default();
        let p = e.stream(0.25);
        assert_eq!(p[..10], [0x01, 0, 0, 0, 0x01, 0x01, 0x00, 0xa0, 0x00, 0xa0]);
        assert!(p[10..].iter().all(|&b| b == 0));
        assert_eq!(e.stream(0.0)[5], 2, "sequence counts up");
        let rel = e.release();
        assert_eq!(rel.len(), RELEASE_NEUTRAL_PACKETS + 2);
        assert_eq!(rel[0][6..10], [0x00, 0x80, 0x00, 0x80]);
        assert_eq!(rel[20][4..7], [CMD_STOP, 23, 0]);
        assert_eq!(rel[21][4..7], [CMD_START, 24, 0]);
        let mut e = KfEncoder { seq: 255 };
        assert_eq!(e.stream(0.0)[5], 255);
        assert_eq!(e.stream(0.0)[5], 0, "wraps");
    }

    #[test]
    fn loss_after_a_quarter_second() {
        let mut l = LossTracker::default();
        assert_eq!(l.record(0.0, false), PacketOutcome::FirstFailure);
        assert_eq!(l.record(0.2, false), PacketOutcome::Failing);
        assert_eq!(l.record(0.26, false), PacketOutcome::Lost);
        assert_eq!(l.record(0.27, true), PacketOutcome::Ok);
        assert_eq!(l.record(0.3, false), PacketOutcome::FirstFailure);
    }

    #[test]
    fn messages() {
        assert!(open_failure_message(true, true, K_IO_RETURN_EXCLUSIVE_ACCESS).ends_with("(IOReturn 0xe00002c5)"));
        assert!(open_failure_message(true, false, K_IO_RETURN_NOT_PERMITTED).contains("Input Monitoring"));
        assert!(open_failure_message(false, false, 0).starts_with("No force-feedback wheel found"));
        assert_eq!(lost_message(0xe000_02d8), "Lost the wheel (unplugged, switched off or taken; IOReturn 0xe00002d8)");
        assert!(is_force_interface(0xfffd, 64) && !is_force_interface(0xfffd, 20) && !is_force_interface(0x01, 64));
    }
}
