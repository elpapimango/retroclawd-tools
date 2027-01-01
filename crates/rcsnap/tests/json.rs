//! `--json`, read by `serde_json` and checked against the schema (see `rc-testkit`). Every command runs once.

use rc_testkit::{Tool, folder, json};

#[test]
fn every_command_reports() {
    let t = Tool {
        name: "rcsnap",
        exe: env!("CARGO_BIN_EXE_rcsnap"),
        dir: folder("rcsnap"),
    };
    t.check_every_command();
    assert_eq!(t.failure(&["info", "gone.sna"], 2)[0]["code"], "RC-IO-E001");

    std::fs::write(t.dir.join("code.bin"), [0xF3, 0x76]).unwrap();
    let r = t.result(&["create", "a.sna", "-l", "0x8000:code.bin", "--sp", "0xFF00"]);
    assert_eq!(r["pc"], 0x8000);
    // a 48K .sna is 27 bytes of registers and the RAM
    assert_eq!(
        r["written"],
        json!([{"path": "a.sna", "bytes": 27 + 49152}])
    );
    assert!(t.result(&["info", "a.sna"])["details"].is_array());

    let r = t.result(&["dump", "a.sna", "--range", "0x8000:2"]);
    assert_eq!((&r["bytes"], &r["hex"]), (&json!(2), &json!("f376")));
    let r = t.result(&["dump", "a.sna", "--range", "0x8000:2", "-o", "b.bin"]);
    assert_eq!(
        (&r["hex"], &r["written"][0]["bytes"]),
        (&json!(null), &json!(2))
    );
    assert!(t.result(&["convert", "a.sna", "a.z80"])["notes"].is_array());
    assert_eq!(
        t.failure(&["convert", "a.sna", "a.z80"], 2)[0]["code"],
        "RC-IO-E002"
    );

    std::fs::write(t.dir.join("rom.bin"), [0x55; 8192]).unwrap();
    t.result(&["convert", "rom.bin", "rom.crt"]);
    let r = t.result(&["extract", "rom.crt", "-d", "chips"]);
    let chip = &r["written"][0];
    assert!(chip["path"].as_str().unwrap().starts_with("chips/chip01"));
    assert_eq!(chip["bytes"], 8192);
}
