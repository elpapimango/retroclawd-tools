//! `--json`, read by `serde_json` and checked against the schema (see `rc-testkit`). Every command runs once.

use rc_testkit::{Tool, folder, json};

#[test]
fn every_command() {
    let t = Tool {
        name: "rcrom",
        exe: env!("CARGO_BIN_EXE_rcrom"),
        dir: folder("rcrom-all"),
    };
    t.check_every_command();
    let mut md = vec![0u8; 0x8000];
    md[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    md[0x120..0x130].copy_from_slice(b"TEST CART       ");
    md[0x201] = 5;
    std::fs::write(t.dir.join("a.md"), &md).unwrap();
    let r = t.result(&["info", "a.md"]);
    assert_eq!(r["fields"]["domestic title"], "TEST CART", "{r:#}");
    // the sum of the words from $200, by the console's rule
    let r = t.result(&["fix", "a.md"]);
    assert_eq!(
        (&r["old_checksum"], &r["new_checksum"]),
        (&json!(0), &json!(5))
    );
    assert_eq!(r["written"], json!([{"path": "a.md", "bytes": 0x8000}]));
    let r = t.result(&["convert", "a.md", "a.smd"]);
    assert_eq!(r["written"][0]["bytes"], 0x8200);
    assert_eq!(
        t.failure(&["convert", "a.md", "a.smd"], 1)[0]["code"],
        "RC-IO-E002"
    );

    std::fs::write(t.dir.join("l.bin"), vec![1u8; 0x20000]).unwrap();
    let r = t.result(&["wrap", "l.bin", "l.lnx", "--title", "T"]);
    assert_eq!(r["written"][0]["bytes"], 0x20040);
    assert_eq!(t.result(&["strip", "l.lnx", "l2.bin"])["removed_bytes"], 64);
    std::fs::write(t.dir.join("c.pce"), vec![0u8; 0x2200]).unwrap();
    assert_eq!(t.result(&["strip", "c.pce", "d.pce"])["removed_bytes"], 512);
    assert_eq!(t.failure(&["info", "gone.md"], 1)[0]["code"], "RC-IO-E001");
}

/// The header checksum is over `$134`-`$14C`, the ROM checksum the sum of every other byte (Pan Docs, "The Cartridge Header").
#[test]
fn a_game_boy_fix() {
    let t = Tool {
        name: "rcrom",
        exe: env!("CARGO_BIN_EXE_rcrom"),
        dir: folder("rcrom-gb"),
    };
    std::fs::write(t.dir.join("a.gb"), vec![0u8; 0x8000]).unwrap();
    let r = t.result(&["fix", "a.gb"]);
    // 25 zero bytes give -25; the ROM then holds only that byte
    assert_eq!(
        (&r["old_header_checksum"], &r["new_header_checksum"]),
        (&json!(0), &json!(0xE7))
    );
    assert_eq!(
        (&r["old_checksum"], &r["new_checksum"]),
        (&json!(0), &json!(0xE7))
    );
    assert_eq!(r["written"], json!([{"path": "a.gb", "bytes": 0x8000}]));
}
