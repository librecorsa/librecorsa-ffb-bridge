// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Verifies `ffb_core::haptics::HapticSynth` sample-for-sample (within 1e-9) against the bundled
//! waveform in `tests/fixtures/haptics-golden.json`.

use ffb_core::haptics::{HapticParams, HapticSynth, Pulse, Side};
use serde_json::Value;

const KEYS: [&str; 17] = [
    "gain", "kerbL", "kerbR", "kerbHz", "bumpL", "bumpR", "roughL", "roughR", "lockL", "lockR", "spinL", "spinR", "scrub", "slide", "impact",
    "engine", "engineHz",
];

#[test]
fn synth_matches_golden_waveform() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/haptics-golden.json");
    let golden: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let want_l: Vec<f64> = golden["left"].as_array().expect("left").iter().map(|v| v.as_f64().expect("f64")).collect();
    let want_r: Vec<f64> = golden["right"].as_array().expect("right").iter().map(|v| v.as_f64().expect("f64")).collect();

    let mut synth = HapticSynth::new(golden["sampleRate"].as_f64().expect("rate"));
    let (mut l, mut r) = (Vec::new(), Vec::new());
    for s in golden["steps"].as_array().expect("steps") {
        if let Some(p) = s.get("params") {
            synth.set_params(&HapticParams::from_array(std::array::from_fn(|i| p[KEYS[i]].as_f64().expect("param"))));
        }
        if let Some(p) = s.get("pulse") {
            let side = match p["side"].as_str() {
                Some("left") => Side::Left,
                Some("right") => Side::Right,
                _ => Side::Both,
            };
            let f = |k: &str| p[k].as_f64().expect("pulse");
            assert!(synth.pulse(&Pulse { side, seconds: f("seconds"), hz: f("hz"), amp: f("amp") }));
        }
        for _ in 0..s.get("render").and_then(Value::as_u64).unwrap_or(0) * 128 {
            let (a, b) = synth.next_frame();
            l.push(a);
            r.push(b);
        }
    }
    assert_eq!(l.len(), want_l.len());
    let mut worst: f64 = 0.0;
    for i in 0..l.len() {
        worst = worst.max((l[i] - want_l[i]).abs()).max((r[i] - want_r[i]).abs());
        assert!(
            (l[i] - want_l[i]).abs() < 1e-9 && (r[i] - want_r[i]).abs() < 1e-9,
            "sample {i}: {} / {} vs {} / {}",
            l[i],
            r[i],
            want_l[i],
            want_r[i]
        );
    }
    let loud = want_l.iter().chain(&want_r).filter(|v| v.abs() > 0.05).count();
    assert!(loud > 1000, "golden waveform must be non-trivial: {loud}");
    println!("haptics-golden: {} stereo samples matched, max delta {worst:e}", l.len());
}
