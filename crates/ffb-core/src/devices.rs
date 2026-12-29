// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Racing wheel, pedal, shifter, handbrake, rim, and Sony gamepad hardware registry by USB
//! `vendor:product` ID: device classification, force-feedback protocol routing, Gamepad API button
//! and pedal defaults, and documented OS/firmware quirks.
//!
//! - [`KNOWN_DEVICES`]: 151 confirmed/documented PC-mode, compatibility-mode, console-mode, and
//!   start-up racing hardware IDs (see `docs/WHEELS.md` for full sources and confidence levels).
//! - [`DOC_DEVICES`]: 21 additional IDs documented in `docs/WHEELS.md` (start-up/console IDs,
//!   adapters, flight gear) with explicit confidence labels.
//! - [`GAMEPADS`]: 5 Sony DualSense / DualSense Edge / DualShock 4 IDs driven by the haptics path.
//! - [`devices_json`] / [`devices_json_pretty`]: canonical machine-readable JSON export kept in
//!   byte-for-byte sync with `data/wheels.json` (`tests/data_sync.rs`).
//!
//! Always match the full `(vendor_id, product_id)` pair: several makers share a vendor ID
//! ([`SHARED_VENDOR_IDS`]). Unknown pairs fall back to [`guess_by_name`].

#![forbid(unsafe_code)]

use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

/// Hardware category. Only [`DeviceKind::Base`] steers; flight gear is excluded; [`DeviceKind::Gamepad`]
/// covers Sony controllers ([`GAMEPADS`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceKind {
    Base,
    Pedals,
    Handbrake,
    Shifter,
    Rim,
    Accessory,
    Flight,
    Gamepad,
}

/// Operating mode represented by a USB product ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceMode {
    Pc,
    Compatible,
    Console,
    Startup,
}

/// Wheel base drive mechanism (for input filter and dead-zone defaults).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Drive {
    DirectDrive,
    BeltGear,
}

/// Pedal axes (Chrome/Edge Windows & macOS Gamepad API indices) and resting axis sign (`-1` or `+1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PedalLayout {
    pub throttle: u8,
    pub brake: u8,
    /// `None`: no documented clutch axis
    pub clutch: Option<u8>,
    pub rest: i8,
}

/// Pre-bound buttons on first setup, `(action, gamepad_button_index)`.
pub type ButtonMap = &'static [(&'static str, u8)];

/// One row of [`KNOWN_DEVICES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownDevice {
    pub vendor_id: u16,
    pub product_id: u16,
    pub name: &'static str,
    pub kind: DeviceKind,
    pub mode: DeviceMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drive: Option<Drive>,
    #[serde(skip_serializing_if = "<[_]>::is_empty", serialize_with = "ser_buttons")]
    pub buttons: ButtonMap,
    #[serde(skip_serializing_if = "is_false")]
    pub hat_dpad: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pedals: Option<PedalLayout>,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_false(b: &bool) -> bool {
    !*b
}

fn ser_buttons<S: Serializer>(buttons: &ButtonMap, s: S) -> Result<S::Ok, S::Error> {
    let mut map = s.serialize_map(Some(buttons.len()))?;
    for (action, index) in *buttons {
        map.serialize_entry(action, index)?;
    }
    map.end()
}

#[allow(clippy::too_many_arguments)]
const fn row(
    vendor_id: u16,
    product_id: u16,
    name: &'static str,
    kind: DeviceKind,
    mode: DeviceMode,
    drive: Option<Drive>,
    buttons: ButtonMap,
    hat_dpad: bool,
    pedals: Option<PedalLayout>,
) -> KnownDevice {
    KnownDevice { vendor_id, product_id, name, kind, mode, drive, buttons, hat_dpad, pedals }
}

const NO_BUTTONS: ButtonMap = &[];
const MOZA_RIM: ButtonMap = &[("shiftDown", 12), ("shiftUp", 13), ("mfdUp", 4), ("mfdNext", 5), ("mfdDown", 6), ("mfdPrev", 7), ("mfdPage", 0)];
const LOGITECH_PS_RIM: ButtonMap =
    &[("boost", 0), ("aero", 1), ("mfdPage", 2), ("camera", 3), ("shiftUp", 4), ("shiftDown", 5), ("restart", 8), ("pause", 9)];
const LOGITECH_XBOX_RIM: ButtonMap =
    &[("boost", 0), ("mfdPage", 1), ("aero", 2), ("camera", 3), ("shiftUp", 4), ("shiftDown", 5), ("pause", 6), ("restart", 7)];
const PADDLES_4_5: ButtonMap = &[("shiftUp", 4), ("shiftDown", 5)];
const TM_PADDLES: ButtonMap = &[("shiftDown", 0), ("shiftUp", 1)];

const MOZA_BASE_PEDALS: PedalLayout = PedalLayout { throttle: 2, brake: 5, clutch: Some(6), rest: -1 };
const MOZA_PEDAL_SET: PedalLayout = PedalLayout { throttle: 3, brake: 4, clutch: Some(5), rest: -1 };
const G29_PEDALS: PedalLayout = PedalLayout { throttle: 2, brake: 5, clutch: Some(1), rest: 1 };
const G920_PEDALS: PedalLayout = PedalLayout { throttle: 1, brake: 2, clutch: Some(5), rest: 1 };
const TM_PEDALS: PedalLayout = PedalLayout { throttle: 5, brake: 1, clutch: Some(6), rest: 1 };

/// Canonical 151-row racing hardware table: MOZA, Logitech, Thrustmaster, Fanatec, and direct-drive / peripheral brands.
pub const KNOWN_DEVICES: &[KnownDevice] = &[
    row(
        0x346e,
        0x0000,
        "R16, R21, R21 Ultra or R25 Ultra",
        DeviceKind::Base,
        DeviceMode::Pc,
        Some(Drive::DirectDrive),
        MOZA_RIM,
        false,
        Some(MOZA_BASE_PEDALS),
    ),
    row(
        0x346e,
        0x0010,
        "R16, R21, R21 Ultra or R25 Ultra",
        DeviceKind::Base,
        DeviceMode::Compatible,
        Some(Drive::DirectDrive),
        NO_BUTTONS,
        false,
        None,
    ),
    row(0x346e, 0x0018, "R16", DeviceKind::Base, DeviceMode::Console, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x346e, 0x0019, "R21, R21 Ultra or R25 Ultra", DeviceKind::Base, DeviceMode::Console, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x346e, 0x0002, "R9", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), MOZA_RIM, false, Some(MOZA_BASE_PEDALS)),
    row(0x346e, 0x0012, "R9", DeviceKind::Base, DeviceMode::Compatible, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x346e, 0x001a, "R9", DeviceKind::Base, DeviceMode::Console, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x346e, 0x0004, "R5", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), MOZA_RIM, false, Some(MOZA_BASE_PEDALS)),
    row(0x346e, 0x0014, "R5", DeviceKind::Base, DeviceMode::Compatible, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x346e, 0x001b, "R5", DeviceKind::Base, DeviceMode::Console, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x346e, 0x0005, "R3", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), MOZA_RIM, false, Some(MOZA_BASE_PEDALS)),
    row(0x346e, 0x0015, "R3", DeviceKind::Base, DeviceMode::Compatible, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x346e, 0x0017, "R3", DeviceKind::Base, DeviceMode::Console, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x346e, 0x0006, "R12", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), MOZA_RIM, false, Some(MOZA_BASE_PEDALS)),
    row(0x346e, 0x0016, "R12", DeviceKind::Base, DeviceMode::Compatible, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x346e, 0x001c, "R12", DeviceKind::Base, DeviceMode::Console, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x346e, 0x0001, "CRP Pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, Some(MOZA_PEDAL_SET)),
    row(0x346e, 0x0003, "SR-P Pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, Some(MOZA_PEDAL_SET)),
    row(0x346e, 0x0011, "CRP or SR-P Pedals", DeviceKind::Pedals, DeviceMode::Compatible, None, NO_BUTTONS, false, None),
    row(0x346e, 0x0008, "mBooster", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x346e, 0x0013, "mBooster", DeviceKind::Pedals, DeviceMode::Compatible, None, NO_BUTTONS, false, None),
    row(0x346e, 0x001f, "Handbrake", DeviceKind::Handbrake, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x346e, 0x001e, "H Shifter", DeviceKind::Shifter, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x346e, 0x0023, "S Shifter", DeviceKind::Shifter, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x346e, 0x0020, "Universal Hub", DeviceKind::Accessory, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x346e, 0x0021, "E-Stop", DeviceKind::Accessory, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x346e, 0x0024, "Switches", DeviceKind::Accessory, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x346e, 0x0025, "CM2 Digital Dash", DeviceKind::Accessory, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x346e, 0x1000, "AB9", DeviceKind::Flight, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x346e, 0x1080, "AB9", DeviceKind::Flight, DeviceMode::Console, None, NO_BUTTONS, false, None),
    row(0x346e, 0x1002, "AB6", DeviceKind::Flight, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x346e, 0x1082, "AB6", DeviceKind::Flight, DeviceMode::Console, None, NO_BUTTONS, false, None),
    row(0x046d, 0xc24f, "G29", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), LOGITECH_PS_RIM, true, Some(G29_PEDALS)),
    row(
        0x046d,
        0xc266,
        "G923 for PlayStation (PC mode)",
        DeviceKind::Base,
        DeviceMode::Pc,
        Some(Drive::BeltGear),
        LOGITECH_PS_RIM,
        true,
        Some(G29_PEDALS),
    ),
    row(0x046d, 0xc260, "G29 (PS4 mode)", DeviceKind::Base, DeviceMode::Console, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(
        0x046d,
        0xc267,
        "G923 for PlayStation (PlayStation mode)",
        DeviceKind::Base,
        DeviceMode::Console,
        Some(Drive::BeltGear),
        NO_BUTTONS,
        false,
        None,
    ),
    row(0x046d, 0xc262, "G920", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), LOGITECH_XBOX_RIM, true, Some(G920_PEDALS)),
    row(0x046d, 0xc26e, "G923 for Xbox", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), LOGITECH_XBOX_RIM, true, Some(G920_PEDALS)),
    row(
        0x046d,
        0xc268,
        "G PRO (PlayStation / PC)",
        DeviceKind::Base,
        DeviceMode::Pc,
        Some(Drive::DirectDrive),
        LOGITECH_PS_RIM,
        true,
        Some(MOZA_PEDAL_SET),
    ),
    row(
        0x046d,
        0xc272,
        "G PRO (Xbox / PC), or an RS50 in compatibility mode",
        DeviceKind::Base,
        DeviceMode::Pc,
        Some(Drive::DirectDrive),
        LOGITECH_PS_RIM,
        true,
        Some(MOZA_PEDAL_SET),
    ),
    row(0x046d, 0xc276, "RS50", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), LOGITECH_PS_RIM, true, Some(MOZA_PEDAL_SET)),
    row(0x046d, 0xc269, "G PRO (PlayStation mode)", DeviceKind::Base, DeviceMode::Console, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x046d, 0xc274, "RS50 (PlayStation mode)", DeviceKind::Base, DeviceMode::Console, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x046d, 0xc275, "RS50", DeviceKind::Base, DeviceMode::Startup, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x046d, 0xc299, "G25", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), PADDLES_4_5, true, None),
    row(0x046d, 0xc29b, "G27", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), PADDLES_4_5, true, None),
    row(0x046d, 0xc29a, "Driving Force GT", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), PADDLES_4_5, true, None),
    row(0x046d, 0xc298, "Driving Force Pro", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(
        0x046d,
        0xc294,
        "Driving Force, or a wheel in compatibility mode",
        DeviceKind::Base,
        DeviceMode::Compatible,
        Some(Drive::BeltGear),
        NO_BUTTONS,
        false,
        None,
    ),
    row(0x046d, 0xc295, "MOMO Force", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x046d, 0xca03, "MOMO Racing", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x046d, 0xca04, "Formula Vibration Feedback", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x046d, 0xc293, "WingMan Formula Force GP", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x046d, 0xc29c, "Speed Force Wireless", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x046d, 0xc26a, "G PRO Racing Pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x046d, 0xc273, "G Racing Adapter", DeviceKind::Accessory, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x046d, 0xc26b, "RS Shifter", DeviceKind::Shifter, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x046d, 0xc278, "RS Shifter & Handbrake", DeviceKind::Shifter, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x044f, 0xb669, "TX", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), TM_PADDLES, true, Some(TM_PEDALS)),
    row(0x044f, 0xb677, "T150", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), TM_PADDLES, true, Some(TM_PEDALS)),
    row(0x044f, 0xb67f, "TMX", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), TM_PADDLES, true, Some(TM_PEDALS)),
    row(0x044f, 0xb66e, "T300RS or T-GT II", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), TM_PADDLES, true, Some(TM_PEDALS)),
    row(0x044f, 0xb66f, "T300RS (F1 / advanced mode)", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), TM_PADDLES, true, Some(TM_PEDALS)),
    row(0x044f, 0xb65e, "T500RS", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), TM_PADDLES, true, Some(TM_PEDALS)),
    row(0x044f, 0xb684, "T-GT or T-GT II", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), TM_PADDLES, true, Some(TM_PEDALS)),
    row(0x044f, 0xb689, "TS-PC Racer", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), TM_PADDLES, true, Some(TM_PEDALS)),
    row(0x044f, 0xb692, "TS-XW", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), TM_PADDLES, true, None),
    row(0x044f, 0xb696, "T248, T128, or a base in Advanced mode", DeviceKind::Base, DeviceMode::Pc, None, TM_PADDLES, true, Some(TM_PEDALS)),
    row(0x044f, 0xb66d, "T300RS (PS4 mode)", DeviceKind::Base, DeviceMode::Console, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x044f, 0xb69d, "T248 (PlayStation mode)", DeviceKind::Base, DeviceMode::Console, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x044f, 0xb67e, "TMX (Xbox mode)", DeviceKind::Base, DeviceMode::Console, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x044f, 0xb65d, "Thrustmaster FFB Wheel", DeviceKind::Base, DeviceMode::Startup, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x044f, 0xb664, "TX", DeviceKind::Base, DeviceMode::Startup, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x044f, 0xb691, "TS-XW", DeviceKind::Base, DeviceMode::Startup, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x044f, 0xb688, "TS-PC Racer", DeviceKind::Base, DeviceMode::Startup, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x044f, 0xb69c, "Thrustmaster wheel (likely a T128)", DeviceKind::Base, DeviceMode::Startup, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x044f, 0xb6a1, "T598", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x044f, 0xb662, "T500RS with F1 wheel", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x044f, 0xb668, "T80", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x044f, 0xb66a, "T80H", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x044f, 0xb660, "TH8A or TH8S shifter", DeviceKind::Shifter, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x044f, 0xb695, "TSS Handbrake", DeviceKind::Handbrake, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x044f, 0xb371, "T-LCM Pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x044f, 0xb370, "T-LCM Pro Pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x044f, 0xb678, "Thrustmaster USB pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x0eb7, 0x0020, "CSL DD, GT DD Pro or ClubSport DD", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), PADDLES_4_5, true, None),
    row(
        0x0eb7,
        0x0004,
        "ClubSport Wheel Base V2.5, or a DD base in compatibility mode",
        DeviceKind::Base,
        DeviceMode::Pc,
        None,
        PADDLES_4_5,
        true,
        None,
    ),
    row(0x0eb7, 0x0001, "ClubSport Wheel Base V2", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), PADDLES_4_5, true, None),
    row(0x0eb7, 0x0005, "CSL Elite Wheel Base+", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), PADDLES_4_5, true, None),
    row(0x0eb7, 0x0e03, "CSL Elite Wheel Base", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), PADDLES_4_5, true, None),
    row(0x0eb7, 0x0006, "Podium Wheel Base DD1", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), PADDLES_4_5, true, None),
    row(0x0eb7, 0x0007, "Podium Wheel Base DD2", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), PADDLES_4_5, true, None),
    row(0x0eb7, 0x0011, "CSR Elite", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), PADDLES_4_5, true, None),
    row(0x0eb7, 0x0197, "Porsche 911 wheel", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), PADDLES_4_5, true, None),
    row(0x0eb7, 0x038e, "ClubSport Wheel Base V1", DeviceKind::Base, DeviceMode::Pc, Some(Drive::BeltGear), NO_BUTTONS, false, None),
    row(0x0eb7, 0x0e07, "GT DD Pro (PlayStation mode)", DeviceKind::Base, DeviceMode::Console, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(
        0x0eb7,
        0x0e04,
        "GT DD Pro (PS4 compatibility mode)",
        DeviceKind::Base,
        DeviceMode::Console,
        Some(Drive::DirectDrive),
        NO_BUTTONS,
        false,
        None,
    ),
    row(0x0eb7, 0x183b, "ClubSport Pedals V3", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x0eb7, 0x6204, "CSL Elite Pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x0eb7, 0x6205, "CSL Pedals Load Cell", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x0eb7, 0x6206, "CSL Pedals LC V2", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(
        0x0483,
        0x0522,
        "Simagic Alpha, Alpha Mini, Alpha U or M10",
        DeviceKind::Base,
        DeviceMode::Pc,
        Some(Drive::DirectDrive),
        NO_BUTTONS,
        false,
        None,
    ),
    row(0x0483, 0x0525, "Simagic P1000 Pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x0483, 0x0529, "Simagic FX Pro", DeviceKind::Rim, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x0483, 0xa355, "VRS DirectForce Pro", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x0483, 0xcb52, "VRS DirectForce Pro", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x3670, 0x0500, "Simagic Alpha EVO Sport", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x3670, 0x0501, "Simagic Alpha EVO", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x3670, 0x0502, "Simagic Alpha EVO Pro", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x3670, 0x0805, "Simagic GT Neo", DeviceKind::Rim, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x3670, 0x0902, "Simagic P2000 Pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x3670, 0x0903, "Simagic P500 Pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x3670, 0x0905, "Simagic P700 Pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x16d0, 0x0d5a, "Simucube 1", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x16d0, 0x0d61, "Simucube 2 Sport", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x16d0, 0x0d60, "Simucube 2 Pro", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x16d0, 0x0d5f, "Simucube 2 Ultimate", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x16d0, 0x0d66, "Simucube Link Hub", DeviceKind::Accessory, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x2433, 0xf300, "Asetek Invicta", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x2433, 0xf301, "Asetek Forte", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x2433, 0xf303, "Asetek La Prima", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x2433, 0xf306, "Asetek Tony Kanaan Edition", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x2433, 0xf203, "Asetek La Prima wheel", DeviceKind::Rim, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x3416, 0x0301, "Cammus C5", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x3416, 0x0302, "Cammus C12", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x3416, 0x1021, "Cammus C5 wheel", DeviceKind::Rim, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x3416, 0x1023, "Cammus C12 wheel", DeviceKind::Rim, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x3416, 0x1018, "Cammus CP5 Pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x3514, 0x0301, "Conspit Ares", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x3514, 0x0300, "Conspit base controller", DeviceKind::Accessory, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x3514, 0x0005, "Conspit CPP.LITE Pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x3514, 0x0007, "Conspit H.AO wheel", DeviceKind::Rim, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x045b, 0x59d7, "FFBeast Wheel", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x045b, 0x58f9, "FFBeast Joystick", DeviceKind::Flight, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x045b, 0x5968, "FFBeast Rudder", DeviceKind::Flight, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x1209, 0xffb0, "OpenFFBoard", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x1fc9, 0x804c, "AccuForce Pro", DeviceKind::Base, DeviceMode::Pc, Some(Drive::DirectDrive), NO_BUTTONS, false, None),
    row(0x11ff, 0x3245, "PXN V10 or V99", DeviceKind::Base, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x11ff, 0x1212, "PXN V12", DeviceKind::Base, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x11ff, 0x1112, "PXN V12 Lite", DeviceKind::Base, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x11ff, 0x1211, "PXN V12 Lite 2", DeviceKind::Base, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x11ff, 0x2141, "Lite Star GT987", DeviceKind::Base, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x11ff, 0x3501, "Imola FFB wheel", DeviceKind::Base, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x11ff, 0xf045, "Ardor Silverstone V2", DeviceKind::Base, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x36e6, 0x400f, "PXN VD6", DeviceKind::Base, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x36e6, 0x400b, "PXN V10 Pro", DeviceKind::Base, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x36e6, 0x400d, "PXN VD4", DeviceKind::Base, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x10f5, 0x7077, "Turtle Beach VelocityOne Race", DeviceKind::Base, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x10f5, 0x7096, "Turtle Beach VelocityOne Multi-Shift", DeviceKind::Shifter, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x10c4, 0x8b02, "Heusinkveld Pedals", DeviceKind::Pedals, DeviceMode::Pc, None, NO_BUTTONS, false, None),
    row(0x16c0, 0x05b7, "BU0836-LC load-cell interface", DeviceKind::Handbrake, DeviceMode::Pc, None, NO_BUTTONS, false, None),
];

// ---- Force-feedback protocol tables ----

pub const LOGITECH_VENDOR_ID: u16 = 0x046d;
pub const THRUSTMASTER_VENDOR_ID: u16 = 0x044f;
pub const MOZA_VENDOR_ID: u16 = 0x346e;
pub const FANATEC_VENDOR_ID: u16 = 0x0eb7;
pub const SIMAGIC_VENDOR_ID: u16 = 0x3670;
pub const SONY_VENDOR_ID: u16 = 0x054c;

/// A Logitech wheel driven with classic `lg4ff` 7-byte commands (40°–900°).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogitechClassicModel {
    pub product_id: u16,
    pub name: &'static str,
    /// Five rev LEDs on the rim
    #[serde(skip_serializing_if = "is_false")]
    pub rev_leds: bool,
}

pub const LOGITECH_CLASSIC_WHEELS: &[LogitechClassicModel] = &[
    LogitechClassicModel { product_id: 0xc299, name: "G25", rev_leds: false },
    LogitechClassicModel { product_id: 0xc29b, name: "G27", rev_leds: true },
    LogitechClassicModel { product_id: 0xc29a, name: "Driving Force GT", rev_leds: false },
    LogitechClassicModel { product_id: 0xc24f, name: "G29", rev_leds: true },
    LogitechClassicModel { product_id: 0xc266, name: "G923 for PlayStation (PC mode)", rev_leds: true },
];
pub const LG4FF_RANGE_DEG: (u16, u16) = (40, 900);

/// A Logitech wheel driven with HID++ 2.0 force feedback (feature `0x8123`), 180°–900°.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogitechHidppModel {
    pub product_id: u16,
    pub name: &'static str,
}

pub const LOGITECH_HIDPP_WHEELS: &[LogitechHidppModel] =
    &[LogitechHidppModel { product_id: 0xc262, name: "G920" }, LogitechHidppModel { product_id: 0xc26e, name: "G923 for Xbox" }];
pub const HIDPP_RANGE_DEG: (u16, u16) = (180, 900);

/// A Logitech direct-drive base driven on macOS via vendor HID interface `0xFFFD` (64-byte report `0x01`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogitechKfModel {
    pub product_id: u16,
    pub name: &'static str,
}

pub const LOGITECH_KF_WHEELS: &[LogitechKfModel] = &[
    LogitechKfModel { product_id: 0xc276, name: "Logitech RS50" },
    LogitechKfModel { product_id: 0xc272, name: "Logitech G PRO (or an RS50 in compatibility mode)" },
    LogitechKfModel { product_id: 0xc268, name: "Logitech G PRO for PlayStation" },
];

/// Which `hid-tmff2` command dialect drives a Thrustmaster belt base.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TmBackend {
    T300rs,
    T248,
}

/// A Thrustmaster belt base driven with `hid-tmff2` commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThrustmasterModel {
    pub product_id: u16,
    pub name: &'static str,
    pub min_range_deg: u16,
    pub max_range_deg: u16,
    pub backend: TmBackend,
    /// Data bytes of command report: 63, or 31 for T300RS in PS4 mode
    pub report_bytes: u8,
}

const fn tm(product_id: u16, name: &'static str, min: u16, max: u16, backend: TmBackend, bytes: u8) -> ThrustmasterModel {
    ThrustmasterModel { product_id, name, min_range_deg: min, max_range_deg: max, backend, report_bytes: bytes }
}

pub const THRUSTMASTER_WHEELS: &[ThrustmasterModel] = &[
    tm(0xb66e, "T300RS or T-GT II", 40, 1080, TmBackend::T300rs, 63),
    tm(0xb66f, "T300RS (F1 mode)", 40, 1080, TmBackend::T300rs, 63),
    tm(0xb66d, "T300RS (PS4 mode)", 40, 1080, TmBackend::T300rs, 31),
    tm(0xb696, "T248, T128, or a base in Advanced mode", 140, 900, TmBackend::T248, 63),
    tm(0xb669, "TX", 140, 900, TmBackend::T248, 63),
    tm(0xb692, "TS-XW", 140, 1080, TmBackend::T248, 63),
    tm(0xb689, "TS-PC Racer", 140, 1080, TmBackend::T248, 63),
];
/// IDs a Thrustmaster base presents before USB control request 83 switches it: no FFB on these.
pub const THRUSTMASTER_STARTUP_PRODUCT_IDS: &[u16] = &[0xb65d, 0xb664, 0xb69c, 0xb691, 0xb688];
/// Driven by DirectInput only (T500RS).
pub const THRUSTMASTER_BRIDGE_ONLY_PRODUCT_IDS: &[u16] = &[0xb65e];
/// T150 and TMX: HID PID where the host exposes a PID collection.
pub const THRUSTMASTER_PID_PRODUCT_IDS: &[u16] = &[0xb677, 0xb67f];

// ---- Additional documented IDs beyond KNOWN_DEVICES ----

/// Evidence confidence level in `docs/WHEELS.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    /// Two independent sources agree, or manufacturer documentation confirms it
    Confirmed,
    /// Single report or driver entry
    Single,
    /// Sources disagree or identity is uncertain
    Unclear,
}

/// An ID documented in `docs/WHEELS.md` outside [`KNOWN_DEVICES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocDevice {
    pub vendor_id: u16,
    pub product_id: u16,
    pub name: &'static str,
    pub kind: DeviceKind,
    pub mode: DeviceMode,
    pub confidence: Confidence,
}

const fn doc(vendor_id: u16, product_id: u16, name: &'static str, kind: DeviceKind, mode: DeviceMode, confidence: Confidence) -> DocDevice {
    DocDevice { vendor_id, product_id, name, kind, mode, confidence }
}

use Confidence::{Confirmed, Single, Unclear};
use DeviceKind as K;
use DeviceMode as M;

pub const DOC_DEVICES: &[DocDevice] = &[
    doc(0x046d, 0xc261, "Logitech G920 (Xbox mode, before the switch)", K::Base, M::Startup, Single),
    doc(0x046d, 0xc26d, "Logitech G923 for Xbox (Xbox mode, before the switch)", K::Base, M::Startup, Confirmed),
    doc(0x044f, 0xb6a5, "Thrustmaster base (start-up id)", K::Base, M::Startup, Single),
    doc(0x044f, 0xb681, "Thrustmaster T-GT (unsupported mode)", K::Base, M::Compatible, Single),
    doc(0x044f, 0xb698, "Thrustmaster TH8A shifter?", K::Shifter, M::Pc, Unclear),
    doc(0x044f, 0xb667, "Thrustmaster T80", K::Base, M::Pc, Single),
    doc(0x044f, 0xb697, "Thrustmaster T80 variant", K::Base, M::Pc, Single),
    doc(0x1234, 0xbead, "Simagic base in compatibility mode (vJoy's default id)", K::Base, M::Compatible, Single),
    doc(0x0483, 0xa44c, "VRS R295 joystick", K::Flight, M::Pc, Confirmed),
    doc(0x11ff, 0x0511, "PXN V900 (XInput mode)", K::Base, M::Console, Confirmed),
    doc(0x0079, 0x1864, "PXN V900 (other mode)", K::Base, M::Compatible, Single),
    doc(0x10f5, 0x7084, "Turtle Beach VelocityOne Flight", K::Flight, M::Pc, Single),
    doc(0x10f5, 0x7085, "Turtle Beach VelocityOne Flight", K::Flight, M::Pc, Single),
    doc(0x0f0d, 0x0151, "Hori Racing Wheel Overdrive (Xbox)", K::Base, M::Console, Confirmed),
    doc(0x0f0d, 0x0152, "Hori Racing Wheel Overdrive (Xbox)", K::Base, M::Console, Confirmed),
    doc(0xcafe, 0xa301, "Simnet pedals", K::Pedals, M::Pc, Single),
    doc(0x16d0, 0x0d04, "Gamepad adapter (not wheel gear)", K::Accessory, M::Pc, Single),
    doc(0x16d0, 0x0d05, "Gamepad adapter (not wheel gear)", K::Accessory, M::Pc, Single),
    doc(0x16d0, 0x0d06, "Gamepad adapter (not wheel gear)", K::Accessory, M::Pc, Single),
    doc(0x16d0, 0x0d07, "Gamepad adapter (not wheel gear)", K::Accessory, M::Pc, Single),
    doc(0x16d0, 0x0a60, "Gamepad adapter (not wheel gear)", K::Accessory, M::Pc, Single),
];

/// Sony controllers supported by the DualSense / DualShock haptics path.
pub const GAMEPADS: &[DocDevice] = &[
    doc(SONY_VENDOR_ID, 0x0ce6, "DualSense Wireless Controller", K::Gamepad, M::Pc, Confirmed),
    doc(SONY_VENDOR_ID, 0x0df2, "DualSense Edge Wireless Controller", K::Gamepad, M::Pc, Confirmed),
    doc(SONY_VENDOR_ID, 0x05c4, "DualShock 4 Wireless Controller", K::Gamepad, M::Pc, Confirmed),
    doc(SONY_VENDOR_ID, 0x09cc, "DualShock 4 Wireless Controller (second generation)", K::Gamepad, M::Pc, Confirmed),
    doc(SONY_VENDOR_ID, 0x0ba0, "DualShock 4 USB Wireless Adaptor", K::Gamepad, M::Pc, Confirmed),
];

/// Vendor IDs shared by multiple manufacturers: always match the full `VID:PID` pair.
pub const SHARED_VENDOR_IDS: &[u16] = &[0x0483, 0x16d0, 0x045b, 0x1209, 0x1fc9, 0x11ff, 0x10c4, 0x16c0, 0xcafe, 0x1234];

// ---- Brands, protocols, quirks ----

/// Hardware manufacturer inferred from USB IDs or product string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Brand {
    Moza,
    Logitech,
    Thrustmaster,
    Fanatec,
    Simagic,
    Simucube,
    Vrs,
    Asetek,
    Cammus,
    Conspit,
    /// PXN and other brands on Lite Star's OEM VID (`11ff`: Ardor, GT987, Imola)
    Pxn,
    Ffbeast,
    OpenFfboard,
    AccuForce,
    TurtleBeach,
    Heusinkveld,
    LeoBodnar,
    Hori,
    Simnet,
    Sony,
    Other,
}

/// Resolves brand from a full `(vendor_id, product_id)` pair.
#[must_use]
pub const fn brand_of(vendor_id: u16, product_id: u16) -> Brand {
    match (vendor_id, product_id) {
        (0x346e, _) => Brand::Moza,
        (0x046d, _) => Brand::Logitech,
        (0x044f, _) => Brand::Thrustmaster,
        (0x0eb7, _) => Brand::Fanatec,
        (0x3670, _) | (0x1234, 0xbead) | (0x0483, 0x0522 | 0x0525 | 0x0529) => Brand::Simagic,
        (0x0483, 0xa355 | 0xcb52 | 0xa44c) => Brand::Vrs,
        (0x16d0, 0x0d5a..=0x0d66) => Brand::Simucube,
        (0x2433, _) => Brand::Asetek,
        (0x3416, _) => Brand::Cammus,
        (0x3514, _) => Brand::Conspit,
        (0x11ff, _) | (0x36e6, _) | (0x0079, 0x1864) => Brand::Pxn,
        (0x045b, _) => Brand::Ffbeast,
        (0x1209, 0xffb0) => Brand::OpenFfboard,
        (0x1fc9, 0x804c) => Brand::AccuForce,
        (0x10f5, _) => Brand::TurtleBeach,
        (0x10c4, 0x8b02) => Brand::Heusinkveld,
        (0x16c0, 0x05b7) => Brand::LeoBodnar,
        (0x0f0d, _) => Brand::Hori,
        (0xcafe, 0xa301) => Brand::Simnet,
        (0x054c, _) => Brand::Sony,
        _ => Brand::Other,
    }
}

/// Makers of sim-racing gear whose vendor id is their own, so an unlisted product id under it is still
/// wheel gear. Shared ids are left out, and so are Logitech and Thrustmaster, who make other things too.
pub const WHEEL_MAKER_VENDORS: &[(u16, Brand)] = &[
    (0x346e, Brand::Moza),
    (0x0eb7, Brand::Fanatec),
    (0x3670, Brand::Simagic),
    (0x2433, Brand::Asetek),
    (0x3416, Brand::Cammus),
    (0x3514, Brand::Conspit),
];

/// The sim-racing maker that alone uses this vendor id, or `None` for a shared or unknown one.
#[must_use]
pub fn wheel_maker_of(vendor_id: u16) -> Option<Brand> {
    WHEEL_MAKER_VENDORS.iter().find(|(v, _)| *v == vendor_id).map(|&(_, brand)| brand)
}

/// Force-feedback protocol family for a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "protocol")]
pub enum FfbProtocolKind {
    /// USB HID PID (usage page `0x0F`): DirectInput on Windows, `FF_CONSTANT` via `hid-pidff` on
    /// Linux, HID PID encoder on macOS
    HidPid,
    /// Classic Logitech 7-byte commands (`hid-lg4ff`)
    LogitechClassic { rev_leds: bool },
    /// Logitech HID++ 2.0 feature `0x8123`
    LogitechHidpp,
    /// Logitech RS50 / G PRO direct-drive vendor interface (`0xFFFD`, 64-byte report `0x01`)
    LogitechKf,
    /// Thrustmaster `hid-tmff2` command set
    Thrustmaster { backend: TmBackend, report_bytes: u8 },
    /// DirectInput only (vendor Windows driver translates to hardware protocol)
    DirectInputOnly,
    /// Start-up or console mode ID: requires mode switch before accepting FFB
    NeedsModeSwitch,
    /// Sony controller: rumble, adaptive triggers, and voice-coil HD haptics
    SonyPad,
    /// No force feedback (pedals, shifters, handbrakes, rims, flight gear)
    None,
}

/// Resolves the force-feedback protocol family for a `(vendor_id, product_id)` pair.
#[must_use]
pub fn ffb_protocol(vendor_id: u16, product_id: u16) -> FfbProtocolKind {
    if vendor_id == LOGITECH_VENDOR_ID {
        if let Some(m) = LOGITECH_CLASSIC_WHEELS.iter().find(|m| m.product_id == product_id) {
            return FfbProtocolKind::LogitechClassic { rev_leds: m.rev_leds };
        }
        if LOGITECH_HIDPP_WHEELS.iter().any(|m| m.product_id == product_id) {
            return FfbProtocolKind::LogitechHidpp;
        }
        if LOGITECH_KF_WHEELS.iter().any(|m| m.product_id == product_id) {
            return FfbProtocolKind::LogitechKf;
        }
    }
    if vendor_id == THRUSTMASTER_VENDOR_ID {
        if let Some(m) = THRUSTMASTER_WHEELS.iter().find(|m| m.product_id == product_id) {
            return FfbProtocolKind::Thrustmaster { backend: m.backend, report_bytes: m.report_bytes };
        }
        if THRUSTMASTER_PID_PRODUCT_IDS.contains(&product_id) {
            return FfbProtocolKind::HidPid;
        }
        if THRUSTMASTER_BRIDGE_ONLY_PRODUCT_IDS.contains(&product_id) {
            return FfbProtocolKind::DirectInputOnly;
        }
        if THRUSTMASTER_STARTUP_PRODUCT_IDS.contains(&product_id) {
            return FfbProtocolKind::NeedsModeSwitch;
        }
    }
    if vendor_id == SONY_VENDOR_ID && GAMEPADS.iter().any(|d| d.product_id == product_id) {
        return FfbProtocolKind::SonyPad;
    }
    let Some(device) = lookup(vendor_id, product_id) else { return FfbProtocolKind::HidPid };
    if device.kind != DeviceKind::Base {
        return FfbProtocolKind::None;
    }
    match device.mode {
        DeviceMode::Startup | DeviceMode::Console => FfbProtocolKind::NeedsModeSwitch,
        DeviceMode::Pc | DeviceMode::Compatible => match device.brand {
            Brand::Fanatec if device.drive != Some(Drive::DirectDrive) => FfbProtocolKind::DirectInputOnly,
            Brand::Logitech | Brand::Thrustmaster => FfbProtocolKind::DirectInputOnly,
            _ => FfbProtocolKind::HidPid,
        },
    }
}

/// The order a driver declares its HID PID selector arrays in, as usage ids on page `0x0F`. A selector's
/// value is its array's logical minimum plus the usage's position here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PidSelectorOrder {
    pub effect_type: &'static [u16],
    pub effect_operation: &'static [u16],
    pub block_load_status: &'static [u16],
    pub device_control: &'static [u16],
}

/// What Thrustmaster's Windows driver (2.11.57) declares, which is not the PID spec's order: Effect Operation
/// `1` is Stop, and Device Control `1` is Reset. Measured on a TS-PC Racer (`b689`, `b696`).
pub const THRUSTMASTER_PID_SELECTOR_ORDER: PidSelectorOrder = PidSelectorOrder {
    // Constant, Square, Triangle, Sine, Sawtooth Up, Sawtooth Down, Spring, Damper
    effect_type: &[0x26, 0x30, 0x32, 0x31, 0x33, 0x34, 0x40, 0x41],
    // Stop, Start, Start Solo
    effect_operation: &[0x7b, 0x79, 0x7a],
    // Success, Full, Error
    block_load_status: &[0x8c, 0x8d, 0x8e],
    // Reset, Stop All, Enable Actuators, Disable Actuators, Pause, Continue
    device_control: &[0x9a, 0x99, 0x97, 0x98, 0x9b, 0x9c],
};

/// Hardware and OS driver quirks documented for a `(vendor_id, product_id)` pair.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceQuirks {
    /// DirectInput: constant force requires explicit `+X` direction vector (`1`); `0` outputs no force
    pub needs_plus_x_direction: bool,
    /// DirectInput: `SetProperty(AUTOCENTER)` may fail with `ERROR_BUSY` (`0x800700AA`) while force still works
    pub autocenter_busy_is_note: bool,
    /// Player test observed inverted polarity; no default flip (use Invert + Test direction)
    pub polarity_reported_inverted: bool,
    /// Vendor ID is shared across multiple makers
    pub shared_vendor_id: bool,
    /// Same `VID:PID` represents multiple physical models or modes
    pub ambiguous_id: bool,
    /// Rim enumerates as its own USB device (buttons separate from base steering)
    pub rim_on_own_usb: bool,
    /// Requires enabling high-torque mode after power-up for full force
    pub high_torque_mode: bool,
    /// Has a power-saving mode that drops FFB temporarily while inputs keep working
    pub power_saving_mode: bool,
    /// Linux converts periodic effects to sine waves (`hid-universal-pidff` quirk)
    pub periodic_as_sine: bool,
    /// The order the maker's Windows driver declares its PID selectors in, where it is not the PID spec's
    pub pid_selector_order: Option<PidSelectorOrder>,
    /// USB control request 83 values to switch off start-up/console ID, in order
    pub mode_switch_values: &'static [u16],
    /// Plain-language diagnostic notes
    pub notes: Vec<&'static str>,
}

/// Returns known hardware/driver quirks for `(vendor_id, product_id)`.
#[must_use]
pub fn quirks(vendor_id: u16, product_id: u16) -> DeviceQuirks {
    let mut q = DeviceQuirks { shared_vendor_id: SHARED_VENDOR_IDS.contains(&vendor_id), ..DeviceQuirks::default() };
    let brand = brand_of(vendor_id, product_id);
    let device = lookup(vendor_id, product_id);
    let kind = device.map(|d| d.kind);
    if q.shared_vendor_id {
        q.notes.push("Its vendor id is shared with other makers: matched by the full vendor:product pair");
    }
    match brand {
        Brand::Moza => {
            q.needs_plus_x_direction = true;
            q.notes.push("DirectInput direction must be the explicit +X vector (--direction 1): 0 gives no force on MOZA's driver");
        }
        Brand::Simagic => {
            q.autocenter_busy_is_note = true;
            q.notes.push("May refuse SetProperty(AUTOCENTER) with ERROR_BUSY (0x800700AA) and still take force: logged as a note");
            if matches!((vendor_id, product_id), (0x3670, 0x0500..=0x0502)) {
                q.polarity_reported_inverted = true;
                q.notes.push("An Alpha EVO pulled the other way round in a player's test: use Invert and Test direction");
            }
            if (vendor_id, product_id) == (0x1234, 0xbead) {
                q.notes.push("Compatibility mode shows vJoy's default id: software that skips virtual joysticks may skip it");
            }
        }
        Brand::Fanatec if product_id == 0x0004 => {
            q.ambiguous_id = true;
            q.notes.push("0004 is a ClubSport V2.5 or any DD base in compatibility mode: the product string does not tell them apart");
        }
        Brand::Asetek if kind == Some(DeviceKind::Base) => {
            q.high_torque_mode = true;
            q.notes.push("Enable high-torque mode after power-up for full force");
        }
        Brand::Vrs if kind == Some(DeviceKind::Base) => {
            q.power_saving_mode = true;
            q.notes.push("Its power-saving mode turns force feedback off for a while; inputs keep working");
        }
        Brand::Pxn if vendor_id == 0x11ff => {
            q.periodic_as_sine = true;
            q.notes.push("Lite Star firmware: Linux plays periodic effects as sine waves");
        }
        Brand::Thrustmaster => {
            // A wheel base in PC mode, listed or not
            if device.is_none_or(|d| d.kind == DeviceKind::Base && matches!(d.mode, DeviceMode::Pc | DeviceMode::Compatible)) {
                q.pid_selector_order = Some(THRUSTMASTER_PID_SELECTOR_ORDER);
                q.notes.push(
                    "Thrustmaster's Windows driver declares its HID PID selectors in its own order (Stop before Start, Reset before Enable): take it from the driver, never from the PID spec. Measured on a TS-PC base only",
                );
            }
            q.mode_switch_values = match product_id {
                0xb664 => &[0x0001, 0x0004],
                0xb67e => &[0x0001, 0x0007],
                0xb691 => &[0x000a],
                _ => &[],
            };
            if THRUSTMASTER_STARTUP_PRODUCT_IDS.contains(&product_id) || product_id == 0xb6a5 {
                q.notes.push("Start-up id: Thrustmaster's driver (or tmdrv / hid-tminit) must switch it before it takes force");
            }
            if product_id == 0xb65e {
                q.notes.push("The T500RS is driven through DirectInput only");
            }
        }
        Brand::Logitech if LOGITECH_KF_WHEELS.iter().any(|m| m.product_id == product_id) => {
            q.notes.push("macOS: driven through its vendor interface (usage page 0xFFFD, report 0x01), with no TrueForce set-up");
        }
        _ => {}
    }
    if kind == Some(DeviceKind::Rim) {
        q.rim_on_own_usb = true;
        q.notes.push("A rim on its own USB: its buttons arrive on a separate device from steering");
    }
    q
}

// ---- Lookup ----

/// Which registry table a [`Device`] came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DeviceSource {
    /// Core wheel/peripheral table ([`KNOWN_DEVICES`])
    Known,
    /// Additional documented IDs ([`DOC_DEVICES`])
    Docs,
    /// Sony gamepad table ([`GAMEPADS`])
    Gamepad,
}

/// Unified hardware record returned by [`lookup`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub vendor_id: u16,
    pub product_id: u16,
    pub name: &'static str,
    pub kind: DeviceKind,
    pub mode: DeviceMode,
    pub drive: Option<Drive>,
    pub brand: Brand,
    pub source: DeviceSource,
    /// `None` for core [`KNOWN_DEVICES`] rows
    pub confidence: Option<Confidence>,
}

impl Device {
    pub(crate) const fn from_known(d: &KnownDevice) -> Self {
        Self {
            vendor_id: d.vendor_id,
            product_id: d.product_id,
            name: d.name,
            kind: d.kind,
            mode: d.mode,
            drive: d.drive,
            brand: brand_of(d.vendor_id, d.product_id),
            source: DeviceSource::Known,
            confidence: None,
        }
    }

    pub(crate) const fn from_doc(d: &DocDevice, source: DeviceSource) -> Self {
        Self {
            vendor_id: d.vendor_id,
            product_id: d.product_id,
            name: d.name,
            kind: d.kind,
            mode: d.mode,
            drive: None,
            brand: brand_of(d.vendor_id, d.product_id),
            source,
            confidence: Some(d.confidence),
        }
    }
}

/// Looks up a row in [`KNOWN_DEVICES`] by exact `(vendor_id, product_id)`.
#[must_use]
pub fn known_device(vendor_id: u16, product_id: u16) -> Option<&'static KnownDevice> {
    KNOWN_DEVICES.iter().find(|d| d.vendor_id == vendor_id && d.product_id == product_id)
}

/// Looks up any registered device across [`KNOWN_DEVICES`], [`DOC_DEVICES`], and [`GAMEPADS`].
#[must_use]
pub fn lookup(vendor_id: u16, product_id: u16) -> Option<Device> {
    if let Some(d) = known_device(vendor_id, product_id) {
        return Some(Device::from_known(d));
    }
    let same = |d: &&DocDevice| d.vendor_id == vendor_id && d.product_id == product_id;
    DOC_DEVICES
        .iter()
        .find(same)
        .map(|d| Device::from_doc(d, DeviceSource::Docs))
        .or_else(|| GAMEPADS.iter().find(same).map(|d| Device::from_doc(d, DeviceSource::Gamepad)))
}

/// Heuristic brand and drive inferred from a product name when USB IDs are unlisted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NameGuess {
    pub brand: Brand,
    /// `None` when the name does not imply drive type
    pub drive: Option<Drive>,
}

const NAME_BRANDS: &[(&str, Brand, Option<Drive>)] = &[
    ("moza", Brand::Moza, Some(Drive::DirectDrive)),
    ("simucube", Brand::Simucube, Some(Drive::DirectDrive)),
    ("simagic", Brand::Simagic, Some(Drive::DirectDrive)),
    ("directforce", Brand::Vrs, Some(Drive::DirectDrive)),
    ("vrs", Brand::Vrs, Some(Drive::DirectDrive)),
    ("asetek", Brand::Asetek, Some(Drive::DirectDrive)),
    ("cammus", Brand::Cammus, Some(Drive::DirectDrive)),
    ("conspit", Brand::Conspit, Some(Drive::DirectDrive)),
    ("ffbeast", Brand::Ffbeast, Some(Drive::DirectDrive)),
    ("openffboard", Brand::OpenFfboard, Some(Drive::DirectDrive)),
    ("accuforce", Brand::AccuForce, Some(Drive::DirectDrive)),
    ("rs50", Brand::Logitech, Some(Drive::DirectDrive)),
    ("g pro", Brand::Logitech, Some(Drive::DirectDrive)),
    ("logitech", Brand::Logitech, Some(Drive::BeltGear)),
    ("thrustmaster", Brand::Thrustmaster, Some(Drive::BeltGear)),
    ("fanatec", Brand::Fanatec, None),
    ("pxn", Brand::Pxn, None),
    ("turtle beach", Brand::TurtleBeach, None),
    ("hori", Brand::Hori, None),
    ("heusinkveld", Brand::Heusinkveld, None),
    ("dualsense", Brand::Sony, None),
    ("dualshock", Brand::Sony, None),
    ("wireless controller", Brand::Sony, None),
];

/// Infers brand and drive type from whole words in a product string.
#[must_use]
pub fn guess_by_name(name: &str) -> Option<NameGuess> {
    let mut words = String::with_capacity(name.len() + 2);
    words.push(' ');
    for w in name.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()) {
        words.push_str(&w.to_ascii_lowercase());
        words.push(' ');
    }
    let has = |phrase: &str| words.contains(&format!(" {phrase} "));
    let says_dd = has("dd") || has("direct drive");
    let (brand, drive) = NAME_BRANDS.iter().find(|(phrase, _, _)| has(phrase)).map_or((Brand::Other, None), |&(_, b, d)| (b, d));
    if brand == Brand::Other && !says_dd {
        return None;
    }
    Some(NameGuess { brand, drive: if says_dd { Some(Drive::DirectDrive) } else { drive } })
}

/// Identification outcome for an attached USB/HID device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Identified {
    Listed(Device),
    ByName(NameGuess),
    /// The name says nothing, but the vendor id belongs to one sim-racing maker ([`WHEEL_MAKER_VENDORS`]):
    /// it is that maker's wheel gear. Whether it is the wheel base is not known.
    ByMaker(Brand),
    Unknown,
}

/// Identifies a device by exact `(vendor_id, product_id)`, then [`guess_by_name`], then the maker of the
/// vendor id. A name that only says "DD" takes the maker's brand.
#[must_use]
pub fn identify(vendor_id: u16, product_id: u16, name: &str) -> Identified {
    if let Some(d) = lookup(vendor_id, product_id) {
        return Identified::Listed(d);
    }
    let maker = wheel_maker_of(vendor_id);
    match guess_by_name(name) {
        Some(g) if g.brand == Brand::Other => Identified::ByName(NameGuess { brand: maker.unwrap_or(Brand::Other), ..g }),
        Some(g) => Identified::ByName(g),
        None => maker.map_or(Identified::Unknown, Identified::ByMaker),
    }
}

/// How sure it is that a force-feedback device is the steering wheel, to pick one of several:
///
/// | Rank | Device |
/// | :-- | :-- |
/// | 4 | a listed wheel base |
/// | 3 | an unlisted device whose name says it is wheel gear |
/// | 2 | an unlisted device known only by a wheel maker's vendor id |
/// | 1 | any other force-feedback device |
/// | 0 | pedals, a handbrake, a shifter, a rim or a virtual joystick |
///
/// The rank only orders the devices. A rank 0 device is still opened when nothing else is there.
#[must_use]
pub fn steering_rank(vendor_id: u16, product_id: u16, name: &str) -> u8 {
    let lower = name.to_lowercase();
    if lower.contains("vjoy") || lower.contains("virtual joystick") {
        return 0;
    }
    let says_wheel = lower.contains("wheel");
    if let Identified::Listed(d) = identify(vendor_id, product_id, name) {
        return match d.kind {
            DeviceKind::Base => 4,
            DeviceKind::Flight | DeviceKind::Gamepad => 1,
            _ => 0,
        };
    }
    if !says_wheel && ["pedal", "srp", "sr-p", "handbrake", "shifter", "hgp", "sequential"].iter().any(|w| lower.contains(w)) {
        return 0;
    }
    match guess_by_name(name) {
        Some(g) if !matches!(g.brand, Brand::Sony | Brand::Heusinkveld) => 3,
        _ if says_wheel => 3,
        _ if wheel_maker_of(vendor_id).is_some() => 2,
        _ => 1,
    }
}

// ---- Export ----

pub use crate::database::{devices_json, devices_json_pretty};

/// Core wheel and protocol lists in the browser table format (`KNOWN_DEVICES` + FFB model lists).
#[must_use]
pub fn ts_tables_json() -> serde_json::Value {
    serde_json::json!({
        "knownDevices": KNOWN_DEVICES,
        "logitechClassic": LOGITECH_CLASSIC_WHEELS,
        "logitechHidpp": LOGITECH_HIDPP_WHEELS,
        "thrustmasterWheels": THRUSTMASTER_WHEELS,
        "thrustmasterStartup": THRUSTMASTER_STARTUP_PRODUCT_IDS,
        "thrustmasterBridgeOnly": THRUSTMASTER_BRIDGE_ONLY_PRODUCT_IDS,
        "thrustmasterPid": THRUSTMASTER_PID_PRODUCT_IDS,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thrustmaster_bases_in_pc_mode_carry_their_drivers_selector_order() {
        for pid in [0xb689, 0xb696, 0xb677, 0xb67f, 0x7777] {
            assert_eq!(quirks(0x044f, pid).pid_selector_order, Some(THRUSTMASTER_PID_SELECTOR_ORDER), "{pid:04x}");
        }
        for pid in [0xb65d, 0xb664, 0xb691] {
            assert_eq!(quirks(0x044f, pid).pid_selector_order, None, "start-up id {pid:04x}");
        }
        assert_eq!(quirks(0x046d, 0xc24f).pid_selector_order, None);
    }

    #[test]
    fn an_unlisted_id_falls_back_to_the_maker() {
        assert_eq!(identify(0x346e, 0x7777, "Base"), Identified::ByMaker(Brand::Moza));
        assert_eq!(
            identify(0x0eb7, 0x7777, "Something DD"),
            Identified::ByName(NameGuess { brand: Brand::Fanatec, drive: Some(Drive::DirectDrive) })
        );
        // Shared ids and makers of other things never do
        for vid in [0x0483, 0x16d0, 0x046d, 0x044f] {
            assert_eq!(identify(vid, 0x7777, "Device"), Identified::Unknown, "{vid:04x}");
        }
        // A listed id wins, and no maker vendor is a shared one
        assert!(matches!(identify(0x346e, 0x0002, "x"), Identified::Listed(_)));
        assert!(WHEEL_MAKER_VENDORS.iter().all(|&(v, brand)| !SHARED_VENDOR_IDS.contains(&v) && brand_of(v, 0x7777) == brand));
    }

    #[test]
    fn the_wheel_base_ranks_over_other_force_feedback_devices() {
        assert_eq!(steering_rank(0x346e, 0x0002, "MOZA R9 Base"), 4);
        assert_eq!(steering_rank(0, 0, "Acme Racing Wheel"), 3);
        assert_eq!(steering_rank(0, 0, "Simagic Alpha"), 3);
        assert_eq!(steering_rank(0x3670, 0x7777, "Unknown product"), 2);
        assert_eq!(steering_rank(0, 0, "Joystick"), 1);
        assert_eq!(steering_rank(0x346e, 0x7777, "MOZA mBooster Pedal"), 0);
        assert_eq!(steering_rank(0x1234, 0xbead, "vJoy - Virtual Joystick"), 0);
    }

    #[test]
    fn every_pair_is_listed_once() {
        let mut pairs: Vec<(u16, u16)> = KNOWN_DEVICES
            .iter()
            .map(|d| (d.vendor_id, d.product_id))
            .chain(DOC_DEVICES.iter().chain(GAMEPADS).map(|d| (d.vendor_id, d.product_id)))
            .collect();
        let n = pairs.len();
        pairs.sort_unstable();
        pairs.dedup();
        assert_eq!(pairs.len(), n, "a vendor:product pair is listed twice");
        assert_eq!(KNOWN_DEVICES.len(), 151);
        assert_eq!(n, 151 + DOC_DEVICES.len() + GAMEPADS.len());
    }

    #[test]
    fn layouts_only_on_pc_ids() {
        for d in KNOWN_DEVICES {
            if !d.buttons.is_empty() || d.pedals.is_some() || d.hat_dpad {
                assert_eq!(d.mode, DeviceMode::Pc, "{}", d.name);
            }
        }
    }

    #[test]
    fn protocols() {
        assert_eq!(ffb_protocol(0x046d, 0xc24f), FfbProtocolKind::LogitechClassic { rev_leds: true });
        assert_eq!(ffb_protocol(0x046d, 0xc262), FfbProtocolKind::LogitechHidpp);
        assert_eq!(ffb_protocol(0x046d, 0xc276), FfbProtocolKind::LogitechKf);
        assert_eq!(ffb_protocol(0x044f, 0xb66d), FfbProtocolKind::Thrustmaster { backend: TmBackend::T300rs, report_bytes: 31 });
        assert_eq!(ffb_protocol(0x044f, 0xb677), FfbProtocolKind::HidPid);
        assert_eq!(ffb_protocol(0x044f, 0xb65e), FfbProtocolKind::DirectInputOnly);
        assert_eq!(ffb_protocol(0x044f, 0xb65d), FfbProtocolKind::NeedsModeSwitch);
        assert_eq!(ffb_protocol(0x346e, 0x0000), FfbProtocolKind::HidPid);
        assert_eq!(ffb_protocol(0x0eb7, 0x0020), FfbProtocolKind::HidPid);
        assert_eq!(ffb_protocol(0x0eb7, 0x0001), FfbProtocolKind::DirectInputOnly);
        assert_eq!(ffb_protocol(0x0eb7, 0x6206), FfbProtocolKind::None);
        assert_eq!(ffb_protocol(0x054c, 0x0ce6), FfbProtocolKind::SonyPad);
        assert_eq!(ffb_protocol(0x046d, 0xc26d), FfbProtocolKind::NeedsModeSwitch);
    }

    #[test]
    fn quirks_cover_the_known_cases() {
        assert!(quirks(0x346e, 0x0000).needs_plus_x_direction);
        let evo = quirks(0x3670, 0x0501);
        assert!(evo.autocenter_busy_is_note && evo.polarity_reported_inverted && !evo.shared_vendor_id);
        let alpha = quirks(0x0483, 0x0522);
        assert!(alpha.autocenter_busy_is_note && alpha.shared_vendor_id && !alpha.polarity_reported_inverted);
        assert!(quirks(0x0eb7, 0x0004).ambiguous_id);
        assert!(quirks(0x0483, 0xa355).power_saving_mode);
        assert!(!quirks(0x0483, 0xa44c).power_saving_mode, "the R295 joystick is no base");
        assert_eq!(quirks(0x044f, 0xb664).mode_switch_values, &[0x0001, 0x0004]);
        assert!(quirks(0x11ff, 0x3245).periodic_as_sine);
        assert_eq!(brand_of(0x0483, 0xa355), Brand::Vrs);
        assert_eq!(brand_of(0x0483, 0x0522), Brand::Simagic);
        for d in KNOWN_DEVICES.iter().filter(|d| d.kind == DeviceKind::Rim) {
            assert!(quirks(d.vendor_id, d.product_id).rim_on_own_usb, "{}", d.name);
        }
        assert!(quirks(0x2433, 0xf303).high_torque_mode);
        assert!(!quirks(0x2433, 0xf203).high_torque_mode, "the rim needs no torque mode");
    }

    #[test]
    fn every_listed_device_has_a_brand() {
        for d in KNOWN_DEVICES.iter().map(Device::from_known).chain(DOC_DEVICES.iter().map(|d| Device::from_doc(d, DeviceSource::Docs))) {
            if d.kind != DeviceKind::Accessory {
                assert_ne!(d.brand, Brand::Other, "{:04x}:{:04x} {}", d.vendor_id, d.product_id, d.name);
            }
        }
    }

    #[test]
    fn name_fallback() {
        assert_eq!(identify(0xffff, 1, "MOZA R9 Base"), Identified::ByName(NameGuess { brand: Brand::Moza, drive: Some(Drive::DirectDrive) }));
        assert_eq!(identify(0xffff, 1, "FANATEC Wheel DD"), Identified::ByName(NameGuess { brand: Brand::Fanatec, drive: Some(Drive::DirectDrive) }));
        assert_eq!(identify(0xffff, 1, "Generic USB Joystick"), Identified::Unknown);
        // Whole words only: "drivers" is not VRS, "rig pro" is not G PRO
        assert_eq!(identify(0xffff, 1, "HID drivers rig pro"), Identified::Unknown);
        assert_eq!(identify(0xffff, 1, "VRS DirectForce Pro"), Identified::ByName(NameGuess { brand: Brand::Vrs, drive: Some(Drive::DirectDrive) }));
        assert!(matches!(identify(0x046d, 0xc24f, "whatever"), Identified::Listed(d) if d.brand == Brand::Logitech));
    }

    #[test]
    fn export_has_every_device() {
        let v = devices_json();
        assert_eq!(v["devices"].as_array().map(Vec::len), Some(KNOWN_DEVICES.len() + DOC_DEVICES.len() + GAMEPADS.len()));
        assert_eq!(v["devices"][0]["ffb"]["protocol"], "hidPid");
        assert_eq!(v["devices"][0]["quirks"]["needsPlusXDirection"], true);
    }
}
