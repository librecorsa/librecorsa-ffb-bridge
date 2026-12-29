// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Verifies `ffb_core::backend::lg4ff` classic Logitech commands against bundled
//! `tests/fixtures/lg4ff-golden.json`.

use ffb_core::backend::lg4ff::{AUTOCENTER_FULL, AUTOCENTER_OFF, Command as Lg, constant_force, leds, level_for_force, range};
use serde_json::Value;

fn bytes(v: &Value) -> Vec<Vec<u8>> {
    v.as_array()
        .expect("sends")
        .iter()
        .map(|s| {
            assert_eq!(s[0].as_u64(), Some(0), "report id");
            s[1].as_array().expect("data").iter().map(|b| u8::try_from(b.as_u64().expect("byte")).expect("byte")).collect()
        })
        .collect()
}

fn vecs(cmds: &[Lg]) -> Vec<Vec<u8>> {
    cmds.iter().map(|c| c.to_vec()).collect()
}

fn applied(deg: Option<f64>) -> Option<u16> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    deg.map(|d| (d + 0.5).floor() as i64).filter(|d| (40..=900).contains(d)).map(|d| d as u16)
}

#[test]
fn lg4ff_commands_match_golden_vectors() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/lg4ff-golden.json");
    let dump: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();

    let mut n = 0;
    for s in dump["setups"].as_array().expect("setups") {
        let r = applied(s["rotationDeg"].as_f64());
        let mut want = vecs(&[AUTOCENTER_OFF]);
        want.extend(r.map(|d| range(d).to_vec()));
        assert_eq!(bytes(&s["setup"]), want, "setup for {}", s["rotationDeg"]);
        let mut rel = vec![constant_force(0x80).to_vec(), leds(0).to_vec()];
        rel.extend(r.map(|_| range(900).to_vec()));
        rel.extend(vecs(&AUTOCENTER_FULL));
        assert_eq!(bytes(&s["teardown"]), rel, "teardown for {}", s["rotationDeg"]);
        n += want.len() + rel.len();
    }
    for c in dump["forces"].as_array().expect("forces") {
        let f = c["force"].as_f64().unwrap_or(f64::NAN);
        let sent = bytes(&c["sent"]);
        let level = level_for_force(f);
        let want = vec![constant_force(level).to_vec()];
        assert_eq!(sent, want, "force {f}");
        n += sent.len();
    }
    println!("lg4ff-golden: {n} commands matched byte for byte");
    assert!(n > 150);
}
