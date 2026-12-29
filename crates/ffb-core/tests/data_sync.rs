// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Keeps the files in `data/` and `contrib/99-racing-wheels.rules` in lockstep with `ffb_core::devices`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::Value;

use ffb_core::database::{CSV_COLUMNS, devices_csv, devices_json_pretty, schema_pretty};
use ffb_core::devices::{DOC_DEVICES, DeviceKind, GAMEPADS, KNOWN_DEVICES, LOGITECH_VENDOR_ID, SHARED_VENDOR_IDS, SONY_VENDOR_ID};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Reads `data/<name>` and checks it is what the exporter writes.
fn assert_generated(name: &str, expected: &str, flag: &str) -> String {
    let path = repo_root().join("data").join(name);
    let on_disk = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    assert!(
        on_disk == expected,
        "data/{name} is out of sync with ffb_core::devices; regenerate with `cargo run -p librecorsa-ffb-bridge -- {flag} > data/{name}`"
    );
    on_disk
}

/// The parts of JSON Schema the generated schema uses. Returns where the value first breaks it.
fn check(value: &Value, schema: &Value, root: &Value, at: &str) -> Result<(), String> {
    let fail = |why: &str| Err(format!("{at}: {why}, got {value}"));
    if let Some(r) = schema["$ref"].as_str() {
        let target = root.pointer(r.trim_start_matches('#')).ok_or_else(|| format!("{at}: no {r}"))?;
        return check(value, target, root, at);
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(choices) = schema[key].as_array() {
            let fits = choices.iter().filter(|c| check(value, c, root, at).is_ok()).count();
            return if fits == 1 || (key == "anyOf" && fits > 0) { Ok(()) } else { fail(&format!("fits {fits} of {key}")) };
        }
    }
    if let Some(c) = schema.get("const")
        && value != c
    {
        return fail(&format!("expected {c}"));
    }
    if let Some(allowed) = schema["enum"].as_array()
        && !allowed.contains(value)
    {
        return fail("not in the enum");
    }
    let is = |t: &str| match t {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "integer" => value.is_i64() || value.is_u64(),
        "null" => value.is_null(),
        other => panic!("{at}: type {other} is not checked here"),
    };
    let types: Vec<&str> = match &schema["type"] {
        Value::String(t) => vec![t],
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    if !types.is_empty() && !types.iter().any(|t| is(t)) {
        return fail(&format!("expected {types:?}"));
    }
    if let Some(n) = value.as_i64()
        && (schema["minimum"].as_i64().is_some_and(|m| n < m) || schema["maximum"].as_i64().is_some_and(|m| n > m))
    {
        return fail("out of range");
    }
    if let Some(map) = value.as_object() {
        for required in schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if !map.contains_key(required) {
                return Err(format!("{at}: {required} is missing"));
            }
        }
        for (k, v) in map {
            let child = schema["properties"].get(k).or_else(|| schema.get("additionalProperties"));
            match child {
                Some(Value::Bool(false)) => return Err(format!("{at}: unexpected field {k}")),
                Some(s) => check(v, s, root, &format!("{at}.{k}"))?,
                None => {}
            }
        }
    }
    if let Some(items) = value.as_array() {
        for (i, v) in items.iter().enumerate() {
            check(v, &schema["items"], root, &format!("{at}[{i}]"))?;
        }
    }
    Ok(())
}

#[test]
fn data_wheels_json_matches_registry_and_its_schema() {
    let on_disk = assert_generated("wheels.json", &devices_json_pretty(), "--dump-devices");
    let schema_text = assert_generated("wheels.schema.json", &schema_pretty(), "--dump-schema");

    let data: Value = serde_json::from_str(&on_disk).expect("valid JSON");
    let schema: Value = serde_json::from_str(&schema_text).expect("valid schema JSON");
    check(&data, &schema, &schema, "$").unwrap();
    assert_eq!(data["devices"].as_array().map(Vec::len), Some(KNOWN_DEVICES.len() + DOC_DEVICES.len() + GAMEPADS.len()));
    assert!(on_disk.starts_with("{\n  \"credit\": \"Wheel support by LibreCorsa"), "the credit comes first");

    // The checker does fail on a wrong file
    let mut broken = data.clone();
    broken["devices"][0]["kind"] = "toaster".into();
    assert!(check(&broken, &schema, &schema, "$").is_err());
    let mut broken = data;
    broken["devices"][0].as_object_mut().expect("device").remove("ffb");
    assert!(check(&broken, &schema, &schema, "$").is_err());
}

#[test]
fn data_wheels_csv_matches_registry() {
    let csv = assert_generated("wheels.csv", &devices_csv(), "--dump-csv");
    let mut lines = csv.lines();
    assert_eq!(lines.next(), Some(CSV_COLUMNS.join(",").as_str()));
    assert_eq!(lines.count(), KNOWN_DEVICES.len() + DOC_DEVICES.len() + GAMEPADS.len());
}

#[test]
fn udev_rules_syntax_safety_and_full_coverage() {
    let path = repo_root().join("contrib/99-racing-wheels.rules");
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));

    let mut usb_pairs: BTreeSet<(u16, u16)> = BTreeSet::new();
    let mut bt_pairs: BTreeSet<(u16, u16)> = BTreeSet::new();
    let mut labels: BTreeSet<String> = BTreeSet::new();
    let mut gotos: BTreeSet<String> = BTreeSet::new();
    let mut saw_hidraw_branch = false;
    let mut saw_input_branch = false;

    for (idx, line) in raw.lines().enumerate() {
        let lineno = idx + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let tokens: Vec<&str> = trimmed.split(',').map(str::trim).collect();
        assert!(!tokens.is_empty(), "line {lineno}: empty rule");

        let mut vid: Option<u16> = None;
        let mut pid: Option<u16> = None;
        let mut grants_uaccess = false;
        let mut mode_ok = false;

        for tok in &tokens {
            let (op, key, val) = parse_udev_token(tok, lineno);
            assert!(matches!(op, "==" | "!=" | "=" | "+="), "line {lineno}: invalid udev operator in {tok:?}");
            assert!(val.starts_with('"') && val.ends_with('"') && val.len() >= 2, "line {lineno}: value must be double-quoted in {tok:?}");
            let inner = &val[1..val.len() - 1];
            match key {
                "ATTRS{idVendor}" => {
                    assert_eq!(inner.len(), 4, "line {lineno}: idVendor must be 4 lowercase hex digits");
                    assert_eq!(inner, inner.to_ascii_lowercase(), "line {lineno}: idVendor must be lowercase hex");
                    vid = Some(u16::from_str_radix(inner, 16).unwrap_or_else(|e| panic!("line {lineno}: bad hex {inner}: {e}")));
                }
                "ATTRS{idProduct}" => {
                    assert_eq!(inner.len(), 4, "line {lineno}: idProduct must be 4 lowercase hex digits");
                    assert_eq!(inner, inner.to_ascii_lowercase(), "line {lineno}: idProduct must be lowercase hex");
                    pid = Some(u16::from_str_radix(inner, 16).unwrap_or_else(|e| panic!("line {lineno}: bad hex {inner}: {e}")));
                }
                "KERNELS" if inner.starts_with("0005:") => {
                    let parts: Vec<&str> = inner.trim_end_matches(".*").split(':').collect();
                    assert_eq!(parts.len(), 3, "line {lineno}: malformed Bluetooth KERNELS {inner:?}");
                    let bvid = u16::from_str_radix(parts[1], 16).expect("BT vid hex");
                    let bpid = u16::from_str_radix(parts[2], 16).expect("BT pid hex");
                    bt_pairs.insert((bvid, bpid));
                }
                "TAG" if op == "+=" && inner == "uaccess" => grants_uaccess = true,
                "MODE" if op == "=" && inner == "0660" => mode_ok = true,
                "LABEL" => {
                    assert_eq!(op, "=", "line {lineno}: LABEL must use '='");
                    labels.insert(inner.to_owned());
                }
                "GOTO" => {
                    assert_eq!(op, "=", "line {lineno}: GOTO must use '='");
                    gotos.insert(inner.to_owned());
                }
                "SUBSYSTEM" if inner == "hidraw" => saw_hidraw_branch = true,
                "SUBSYSTEM" if inner == "input" => saw_input_branch = true,
                _ => {}
            }
        }

        // Strict safety rule: never match a shared VID, Logitech, or Sony without an explicit idProduct.
        if let Some(v) = vid {
            let must_be_scoped = SHARED_VENDOR_IDS.contains(&v) || v == LOGITECH_VENDOR_ID || v == SONY_VENDOR_ID;
            assert!(
                !must_be_scoped || pid.is_some(),
                "line {lineno}: VID {v:04x} MUST include ATTRS{{idProduct}} so unrelated devices are untouched"
            );
            if let Some(p) = pid
                && grants_uaccess
            {
                assert!(mode_ok, "line {lineno}: uaccess rule for {v:04x}:{p:04x} must also set MODE=\"0660\"");
                usb_pairs.insert((v, p));
            }
        }
    }

    assert!(saw_hidraw_branch, "udev rules must cover SUBSYSTEM==\"hidraw\"");
    assert!(saw_input_branch, "udev rules must cover SUBSYSTEM==\"input\"");
    for target in &gotos {
        assert!(labels.contains(target), "GOTO target {target:?} has no matching LABEL");
    }

    // Every wheel base in KNOWN_DEVICES and DOC_DEVICES must be covered.
    for d in KNOWN_DEVICES.iter().filter(|d| d.kind == DeviceKind::Base) {
        assert!(
            usb_pairs.contains(&(d.vendor_id, d.product_id)),
            "missing udev rule for known base {:04x}:{:04x} ({})",
            d.vendor_id,
            d.product_id,
            d.name
        );
    }
    for d in DOC_DEVICES.iter().filter(|d| d.kind == DeviceKind::Base) {
        assert!(
            usb_pairs.contains(&(d.vendor_id, d.product_id)),
            "missing udev rule for documented base {:04x}:{:04x} ({})",
            d.vendor_id,
            d.product_id,
            d.name
        );
    }
    // Every Sony gamepad must be covered over USB, and every wireless controller over Bluetooth too.
    for d in GAMEPADS {
        assert!(
            usb_pairs.contains(&(d.vendor_id, d.product_id)),
            "missing USB udev rule for Sony gamepad {:04x}:{:04x} ({})",
            d.vendor_id,
            d.product_id,
            d.name
        );
        if d.product_id != 0x0ba0 {
            assert!(
                bt_pairs.contains(&(d.vendor_id, d.product_id)),
                "missing Bluetooth udev rule for Sony gamepad {:04x}:{:04x} ({})",
                d.vendor_id,
                d.product_id,
                d.name
            );
        }
    }
}

fn parse_udev_token(tok: &str, lineno: usize) -> (&str, &str, &str) {
    for op in ["==", "!=", "+=", "="] {
        if let Some((k, v)) = tok.split_once(op) {
            return (op, k.trim(), v.trim());
        }
    }
    panic!("line {lineno}: missing operator in udev token {tok:?}");
}
