// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Verifies `ffb_core::backend::hid_pid` layout parsing and report encoding against seven wheel
//! descriptors bundled in `tests/fixtures/hid-pid-golden.json`.

use ffb_core::backend::hid_pid::{
    PidLayout, Report, ReportItem, ReportLayout, build_report, build_set_effect_report, force_to_raw, selector_value, usage as U,
};
use serde_json::{Value, json};

fn u32s(v: &Value) -> Vec<u32> {
    v.as_array().map_or_else(Vec::new, |a| a.iter().map(|x| u32::try_from(x.as_u64().expect("usage")).expect("usage")).collect())
}

fn item(v: &Value) -> ReportItem {
    let u = |k: &str| v[k].as_u64().map(|x| u32::try_from(x).expect("u32"));
    ReportItem {
        usages: u32s(&v["usages"]),
        usage_minimum: u("usageMinimum"),
        usage_maximum: u("usageMaximum"),
        is_range: v["isRange"].as_bool().unwrap_or(false),
        report_size: u("reportSize").unwrap_or(0),
        report_count: u("reportCount").unwrap_or(0),
        logical_minimum: v["logicalMinimum"].as_i64(),
        logical_maximum: v["logicalMaximum"].as_i64(),
        is_array: v["isArray"].as_bool().unwrap_or(false),
        is_constant: v["isConstant"].as_bool().unwrap_or(false),
    }
}

fn reports(collections: &Value, kind: &str, out: &mut Vec<Report>) {
    for c in collections.as_array().into_iter().flatten() {
        for r in c[kind].as_array().into_iter().flatten() {
            let id = u8::try_from(r["reportId"].as_u64().unwrap_or(0)).expect("id");
            out.push(Report { report_id: id, items: r["items"].as_array().into_iter().flatten().map(item).collect() });
        }
        reports(&c["children"], kind, out);
    }
}

fn summary(l: Option<&ReportLayout>) -> Value {
    l.map_or(Value::Null, |l| {
        json!({
            "reportId": l.report_id,
            "bitLength": l.bit_length,
            "fieldList": l.field_list.iter().map(|(u, f)| json!([u, f.bit_offset, f.bit_size, f.min, f.max, f.usages])).collect::<Vec<_>>(),
        })
    })
}

fn report((id, data): (u8, Vec<u8>)) -> Value {
    json!([id, data])
}

#[test]
#[allow(clippy::cast_precision_loss)]
fn pid_reports_match_golden_vectors() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/hid-pid-golden.json");
    let cases: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut n_reports = 0;
    for c in cases.as_array().expect("cases") {
        let name = c["name"].as_str().expect("name");
        let (mut output, mut feature) = (Vec::new(), Vec::new());
        reports(&c["collections"], "outputReports", &mut output);
        reports(&c["collections"], "featureReports", &mut feature);
        let layout = PidLayout::parse(&output, &feature);
        let Some(l) = layout else {
            assert!(c["layout"].is_null(), "{name}: parser found no layout");
            continue;
        };
        let want = &c["layout"];
        let got = json!({
            "constantForce": summary(Some(&l.constant_force)),
            "effectOperation": summary(Some(&l.effect_operation)),
            "setEffect": summary(l.set_effect.as_ref()),
            "setCondition": summary(l.set_condition.as_ref()),
            "deviceControl": summary(l.device_control.as_ref()),
            "deviceGain": summary(l.device_gain.as_ref()),
            "blockFree": summary(l.block_free.as_ref()),
            "createNewEffect": summary(l.create_new_effect.as_ref()),
            "blockLoad": summary(l.block_load.as_ref()),
            "pool": summary(l.pool.as_ref()),
        });
        for k in want.as_object().expect("layout").keys() {
            assert_eq!(got[k], want[k], "{name}: layout {k}");
        }

        let r = &c["reports"];
        if let Some(set) = &l.set_effect {
            for (i, b) in [0, 1, 2, 40].into_iter().enumerate() {
                assert_eq!(report(build_set_effect_report(set, b, U::ET_CONSTANT_FORCE)), r["setEffect"][i], "{name}: set effect block {b}");
                n_reports += 1;
            }
        }
        let mag = l.constant_force.field(U::MAGNITUDE).expect("magnitude");
        for case in r["force"].as_array().expect("forces") {
            let f = case[0].as_f64().expect("force");
            let raw = force_to_raw(mag, f);
            assert_eq!(json!(raw), case[1], "{name}: raw for {f}");
            let got = build_report(&l.constant_force, &[(U::EFFECT_BLOCK_INDEX, 3.0), (U::MAGNITUDE, raw as f64)]);
            assert_eq!(report(got), case[2], "{name}: force {f}");
            n_reports += 1;
        }
        let op = l.effect_operation.field(U::EFFECT_OPERATION).expect("operation");
        let loops = l.effect_operation.field(U::LOOP_COUNT).map_or(0, |f| f.max.min(255));
        let start = selector_value(op, U::OP_EFFECT_START).expect("start");
        let got =
            build_report(&l.effect_operation, &[(U::EFFECT_BLOCK_INDEX, 3.0), (U::EFFECT_OPERATION, start as f64), (U::LOOP_COUNT, loops as f64)]);
        assert_eq!(report(got), r["start"], "{name}: start");
        let dc =
            [U::DC_ENABLE_ACTUATORS, U::DC_DISABLE_ACTUATORS, U::DC_STOP_ALL_EFFECTS, U::DC_DEVICE_RESET, U::DC_DEVICE_PAUSE, U::DC_DEVICE_CONTINUE];
        for (i, u) in dc.into_iter().enumerate() {
            assert_eq!(l.device_control(u).map_or(Value::Null, report), r["deviceControl"][i], "{name}: device control {u:#x}");
        }
        let gain = l.device_gain.as_ref().map(|g| {
            let max = g.field(U::DEVICE_GAIN).expect("gain").max as f64;
            report(build_report(g, &[(U::DEVICE_GAIN, max)]))
        });
        assert_eq!(gain.unwrap_or(Value::Null), r["gain"], "{name}: gain");
        let create = l.create_new_effect.as_ref().map(|c| {
            let v = selector_value(c.field(U::EFFECT_TYPE).expect("type"), U::ET_CONSTANT_FORCE).expect("constant force") as f64;
            report(build_report(c, &[(U::EFFECT_TYPE, v), (U::BYTE_COUNT, 0.0)]))
        });
        assert_eq!(create.unwrap_or(Value::Null), r["create"], "{name}: create");
        n_reports += 9;
    }
    println!("hid-pid-golden: {} descriptors, {n_reports} reports matched byte for byte", cases.as_array().map_or(0, Vec::len));
}
