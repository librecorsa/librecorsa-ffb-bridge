// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! The registry as data for people who don't use Rust: `data/wheels.json`, its JSON Schema
//! `data/wheels.schema.json` and `data/wheels.csv`, all made here from [`crate::devices`] and checked
//! against the files by `tests/data_sync.rs`. `docs/DATABASE.md` explains the fields.

#![forbid(unsafe_code)]

use std::fmt::Write as _;

use serde::Serialize;
use serde::ser::{SerializeMap as _, Serializer};
use serde_json::{Value, json};

use crate::CREDIT;
use crate::devices::{
    Brand, ButtonMap, Confidence, DOC_DEVICES, Device, DeviceKind, DeviceMode, DeviceQuirks, DeviceSource, Drive, FfbProtocolKind, GAMEPADS,
    KNOWN_DEVICES, LOGITECH_CLASSIC_WHEELS, LOGITECH_HIDPP_WHEELS, LOGITECH_KF_WHEELS, LogitechClassicModel, LogitechHidppModel, LogitechKfModel,
    PedalLayout, SHARED_VENDOR_IDS, THRUSTMASTER_BRIDGE_ONLY_PRODUCT_IDS, THRUSTMASTER_PID_PRODUCT_IDS, THRUSTMASTER_STARTUP_PRODUCT_IDS,
    THRUSTMASTER_WHEELS, ThrustmasterModel, TmBackend, WHEEL_MAKER_VENDORS, ffb_protocol, known_device, quirks,
};

/// Version of the data files' layout. The first number goes up when a field is removed, renamed or
/// changes its meaning; the second when a field is added; the third when only rows change.
pub const DATABASE_VERSION: &str = "1.0.0";

/// The day the data last changed (`YYYY-MM-DD`). Set it by hand with every change to the registry.
pub const DATABASE_UPDATED: &str = "2026-12-29";

/// Columns of `data/wheels.csv`, named as in the JSON.
pub const CSV_COLUMNS: [&str; 10] = ["vendorId", "productId", "name", "brand", "kind", "mode", "drive", "ffbProtocol", "source", "confidence"];

fn button_map<S: Serializer>(buttons: &ButtonMap, s: S) -> Result<S::Ok, S::Error> {
    let mut m = s.serialize_map(Some(buttons.len()))?;
    for (action, index) in *buttons {
        m.serialize_entry(action, index)?;
    }
    m.end()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    #[serde(flatten)]
    device: Device,
    ffb: FfbProtocolKind,
    #[serde(serialize_with = "button_map")]
    buttons: ButtonMap,
    hat_dpad: bool,
    pedals: Option<PedalLayout>,
    quirks: DeviceQuirks,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MakerVendor {
    vendor_id: u16,
    brand: Brand,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Database {
    credit: &'static str,
    version: &'static str,
    updated: &'static str,
    devices: Vec<Row>,
    logitech_classic: &'static [LogitechClassicModel],
    logitech_hidpp: &'static [LogitechHidppModel],
    logitech_kf: &'static [LogitechKfModel],
    thrustmaster_wheels: &'static [ThrustmasterModel],
    thrustmaster_startup: &'static [u16],
    thrustmaster_bridge_only: &'static [u16],
    thrustmaster_pid: &'static [u16],
    shared_vendor_ids: &'static [u16],
    wheel_maker_vendors: Vec<MakerVendor>,
}

/// Every device of the three tables, in table order.
fn rows() -> Vec<Row> {
    KNOWN_DEVICES
        .iter()
        .map(Device::from_known)
        .chain(DOC_DEVICES.iter().map(|d| Device::from_doc(d, DeviceSource::Docs)))
        .chain(GAMEPADS.iter().map(|d| Device::from_doc(d, DeviceSource::Gamepad)))
        .map(|device| {
            // Only the core table carries layouts
            let known = (device.source == DeviceSource::Known).then(|| known_device(device.vendor_id, device.product_id)).flatten();
            Row {
                ffb: ffb_protocol(device.vendor_id, device.product_id),
                buttons: known.map_or(&[], |k| k.buttons),
                hat_dpad: known.is_some_and(|k| k.hat_dpad),
                pedals: known.and_then(|k| k.pedals),
                quirks: quirks(device.vendor_id, device.product_id),
                device,
            }
        })
        .collect()
}

fn database() -> Database {
    Database {
        credit: CREDIT,
        version: DATABASE_VERSION,
        updated: DATABASE_UPDATED,
        devices: rows(),
        logitech_classic: LOGITECH_CLASSIC_WHEELS,
        logitech_hidpp: LOGITECH_HIDPP_WHEELS,
        logitech_kf: LOGITECH_KF_WHEELS,
        thrustmaster_wheels: THRUSTMASTER_WHEELS,
        thrustmaster_startup: THRUSTMASTER_STARTUP_PRODUCT_IDS,
        thrustmaster_bridge_only: THRUSTMASTER_BRIDGE_ONLY_PRODUCT_IDS,
        thrustmaster_pid: THRUSTMASTER_PID_PRODUCT_IDS,
        shared_vendor_ids: SHARED_VENDOR_IDS,
        wheel_maker_vendors: WHEEL_MAKER_VENDORS.iter().map(|&(vendor_id, brand)| MakerVendor { vendor_id, brand }).collect(),
    }
}

/// The whole registry (every device with its protocol, layout and quirks, and the model tables) as a
/// JSON value.
#[must_use]
pub fn devices_json() -> Value {
    serde_json::to_value(database()).expect("the registry serializes")
}

/// The text of `data/wheels.json`: [`devices_json`] with the fields in their written order.
#[must_use]
pub fn devices_json_pretty() -> String {
    pretty(&database())
}

fn pretty(v: &impl Serialize) -> String {
    let mut s = serde_json::to_string_pretty(v).expect("the registry serializes");
    s.push('\n');
    s
}

/// The name a value has in the JSON.
fn json_name(v: impl Serialize) -> String {
    match serde_json::to_value(v) {
        Ok(Value::String(s)) => s,
        _ => String::new(),
    }
}

fn csv_field(out: &mut String, v: &str) {
    if v.contains([',', '"', '\n', '\r']) {
        let _ = write!(out, "\"{}\"", v.replace('"', "\"\""));
    } else {
        out.push_str(v);
    }
}

/// The text of `data/wheels.csv`: one line per device with the columns of [`CSV_COLUMNS`]. Ids are
/// four lower-case hex digits, as device managers print them.
#[must_use]
pub fn devices_csv() -> String {
    let mut out = CSV_COLUMNS.join(",");
    out.push('\n');
    for row in rows() {
        let d = row.device;
        let protocol = serde_json::to_value(row.ffb).ok().and_then(|v| v["protocol"].as_str().map(str::to_owned)).unwrap_or_default();
        let fields = [
            format!("{:04x}", d.vendor_id),
            format!("{:04x}", d.product_id),
            d.name.to_owned(),
            json_name(d.brand),
            json_name(d.kind),
            json_name(d.mode),
            d.drive.map(json_name).unwrap_or_default(),
            protocol,
            json_name(d.source),
            d.confidence.map(json_name).unwrap_or_default(),
        ];
        for (i, f) in fields.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            csv_field(&mut out, f);
        }
        out.push('\n');
    }
    out
}

// ---- Schema ----

fn names<T: Serialize + Copy>(all: &[T]) -> Vec<Value> {
    all.iter().map(|v| Value::String(json_name(v))).collect()
}

/// An object with exactly these properties, all of them present.
fn object(properties: Value) -> Value {
    let required: Vec<String> = properties.as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
    json!({ "type": "object", "additionalProperties": false, "required": required, "properties": properties })
}

fn list(items: Value) -> Value {
    json!({ "type": "array", "items": items })
}

/// The text of `data/wheels.schema.json` (JSON Schema, draft 2020-12).
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn schema_pretty() -> String {
    use Brand::{
        AccuForce, Asetek, Cammus, Conspit, Fanatec, Ffbeast, Heusinkveld, Hori, LeoBodnar, Logitech, Moza, OpenFfboard, Other, Pxn, Simagic, Simnet,
        Simucube, Sony, Thrustmaster, TurtleBeach, Vrs,
    };
    let brand = json!({ "enum": names(&[
        Moza, Logitech, Thrustmaster, Fanatec, Simagic, Simucube, Vrs, Asetek, Cammus, Conspit, Pxn, Ffbeast, OpenFfboard, AccuForce,
        TurtleBeach, Heusinkveld, LeoBodnar, Hori, Simnet, Sony, Other,
    ]) });
    let id = json!({ "type": "integer", "minimum": 0, "maximum": 65535 });
    let text = json!({ "type": "string" });
    let flag = json!({ "type": "boolean" });
    let axis = json!({ "type": "integer", "minimum": 0, "maximum": 255 });
    let ids = list(id.clone());

    let kinds = names(&[
        DeviceKind::Base,
        DeviceKind::Pedals,
        DeviceKind::Handbrake,
        DeviceKind::Shifter,
        DeviceKind::Rim,
        DeviceKind::Accessory,
        DeviceKind::Flight,
        DeviceKind::Gamepad,
    ]);
    let mut drives = names(&[Drive::DirectDrive, Drive::BeltGear]);
    drives.push(Value::Null);
    let mut confidences = names(&[Confidence::Confirmed, Confidence::Single, Confidence::Unclear]);
    confidences.push(Value::Null);

    let plain = names(&["hidPid", "logitechHidpp", "logitechKf", "directInputOnly", "needsModeSwitch", "sonyPad", "none"]);
    let tm_backend = json!({ "enum": names(&[TmBackend::T300rs, TmBackend::T248]) });
    let ffb = json!({ "oneOf": [
        object(json!({ "protocol": { "enum": plain } })),
        object(json!({ "protocol": { "const": "logitechClassic" }, "revLeds": flag })),
        object(json!({ "protocol": { "const": "thrustmaster" }, "backend": tm_backend, "reportBytes": axis })),
    ] });

    let pedals = json!({ "anyOf": [
        { "type": "null" },
        object(json!({
            "throttle": axis,
            "brake": axis,
            "clutch": { "type": ["integer", "null"], "minimum": 0, "maximum": 255 },
            "rest": { "enum": [-1, 1] },
        })),
    ] });
    let selector_order = json!({ "anyOf": [
        { "type": "null" },
        object(json!({ "effectType": ids, "effectOperation": ids, "blockLoadStatus": ids, "deviceControl": ids })),
    ] });
    let quirk_object = object(json!({
        "needsPlusXDirection": flag,
        "autocenterBusyIsNote": flag,
        "polarityReportedInverted": flag,
        "sharedVendorId": flag,
        "ambiguousId": flag,
        "rimOnOwnUsb": flag,
        "highTorqueMode": flag,
        "powerSavingMode": flag,
        "periodicAsSine": flag,
        "pidSelectorOrder": selector_order,
        "modeSwitchValues": ids,
        "notes": list(text.clone()),
    }));
    let device = object(json!({
        "vendorId": id,
        "productId": id,
        "name": text,
        "kind": { "enum": kinds },
        "mode": { "enum": names(&[DeviceMode::Pc, DeviceMode::Compatible, DeviceMode::Console, DeviceMode::Startup]) },
        "drive": { "enum": drives },
        "brand": { "$ref": "#/$defs/brand" },
        "source": { "enum": names(&[DeviceSource::Known, DeviceSource::Docs, DeviceSource::Gamepad]) },
        "confidence": { "enum": confidences },
        "ffb": ffb,
        "buttons": { "type": "object", "additionalProperties": axis },
        "hatDpad": flag,
        "pedals": pedals,
        "quirks": quirk_object,
    }));

    let model = object(json!({ "productId": id, "name": text }));
    let mut classic = object(json!({ "productId": id, "name": text, "revLeds": flag }));
    // Left out when false
    classic["required"] = json!(["name", "productId"]);
    let tm = object(json!({
        "productId": id,
        "name": text,
        "minRangeDeg": id,
        "maxRangeDeg": id,
        "backend": tm_backend,
        "reportBytes": axis,
    }));

    let mut root = object(json!({
        "credit": text,
        "version": text,
        "updated": { "type": "string", "format": "date" },
        "devices": list(json!({ "$ref": "#/$defs/device" })),
        "logitechClassic": list(classic),
        "logitechHidpp": list(model.clone()),
        "logitechKf": list(model),
        "thrustmasterWheels": list(tm),
        "thrustmasterStartup": ids,
        "thrustmasterBridgeOnly": ids,
        "thrustmasterPid": ids,
        "sharedVendorIds": ids,
        "wheelMakerVendors": list(object(json!({ "vendorId": id, "brand": { "$ref": "#/$defs/brand" } }))),
    }));
    root["$schema"] = json!("https://json-schema.org/draft/2020-12/schema");
    root["title"] = json!("LibreCorsa racing wheel database (data/wheels.json)");
    root["$defs"] = json!({ "brand": brand, "device": device });
    pretty(&root)
}
