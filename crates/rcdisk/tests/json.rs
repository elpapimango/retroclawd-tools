//! `--json`, read by `serde_json` and checked against the schema (see `rc-testkit`). Every command runs once.

use rc_testkit::{Tool, folder, json};

fn rcdisk(test: &str) -> Tool {
    Tool {
        name: "rcdisk",
        exe: env!("CARGO_BIN_EXE_rcdisk"),
        dir: folder(&format!("rcdisk-{test}")),
    }
}

#[test]
fn help_stays_text_and_mistakes_are_documents() {
    let t = rcdisk("help");
    t.check_every_command();
    assert_eq!(t.failure(&["frobnicate"], 2)[0]["code"], "RC-CLI-E001");
    let d = t.failure(&["list", "gone.d64"], 1);
    assert_eq!(
        (&d[0]["code"], &d[0]["file"]),
        (&json!("RC-IO-E001"), &json!("gone.d64"))
    );
}

#[test]
fn a_commodore_disk_through_every_command() {
    let t = rcdisk("cbm");
    std::fs::write(t.dir.join("one.prg"), [1, 8, 0x60]).unwrap();
    let r = t.result(&["create", "a.d64", "--name", "TEST", "--id", "ab"]);
    // 683 sectors of 256 bytes
    assert_eq!(r["written"], json!([{"path": "a.d64", "bytes": 174848}]));
    assert_eq!(t.failure(&["create", "a.d64"], 1)[0]["code"], "RC-IO-E002");
    assert_eq!(
        t.result(&["add", "a.d64", "one.prg"])["names"],
        json!(["ONE"])
    );

    let r = t.result(&["list", "a.d64"]);
    assert_eq!((&r["name"], &r["id"]), (&json!("TEST"), &json!("AB")));
    // 664 blocks on an empty 1541 disk, and the file takes one
    assert_eq!(r["free_blocks"], 663);
    let files = r["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0]["name"], "ONE");
    assert_eq!(files[0]["name_hex"], "4F4E45");
    assert_eq!(
        (&files[0]["type"], &files[0]["blocks"]),
        (&json!("PRG"), &json!(1))
    );

    assert!(t.result(&["info", "a.d64"]).as_object().unwrap().len() > 2);
    let r = t.result(&["rename", "a.d64", "ONE", "TWO"]);
    assert_eq!((&r["old"], &r["new"]), (&json!("ONE"), &json!("TWO")));
    let r = t.result(&["extract", "a.d64", "-d", "out"]);
    assert_eq!(r["names"], json!(["TWO"]));
    let path = r["written"][0]["path"].as_str().unwrap();
    assert!(path.starts_with("out/"), "{path}");
    assert_eq!(std::fs::read(t.dir.join(path)).unwrap(), [1, 8, 0x60]);
    let r = t.result(&["convert", "a.d64", "a.d81"]);
    assert_eq!(r["format"], "d81");
    assert!(r["notes"].is_array());
    assert_eq!(t.result(&["rm", "a.d64", "TWO"])["deleted"], json!(["TWO"]));
}

#[test]
fn damage_fails_but_keeps_the_result() {
    let t = rcdisk("damage");
    t.result(&["create", "a.d64"]);
    assert_eq!(t.result(&["validate", "a.d64"])["ok"], true);
    // the BAM (track 18 sector 0) says the directory sector 18/1 is free
    let mut raw = std::fs::read(t.dir.join("a.d64")).unwrap();
    raw[17 * 21 * 256 + 4 + 17 * 4 + 1] |= 2;
    std::fs::write(t.dir.join("a.d64"), raw).unwrap();
    let doc = t.document(&["validate", "a.d64"]);
    assert_eq!((&doc["ok"], &doc["exit"]), (&json!(false), &json!(1)));
    assert!(!doc["result"]["errors"].as_array().unwrap().is_empty());
    assert_eq!(doc["diagnostics"][0]["code"], "RC-DISK-E001");
    assert_eq!(doc["diagnostics"][0]["file"], "a.d64");
}

#[test]
fn the_other_kinds() {
    let t = rcdisk("others");
    let r = t.result(&["formats"]);
    let names: Vec<_> = r["formats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| &f["name"])
        .collect();
    assert!(names.contains(&&json!("d64")) && names.contains(&&json!("atr")));

    std::fs::write(t.dir.join("code.bin"), [0x4E, 0x75]).unwrap();
    t.result(&["create", "a.st"]);
    assert_eq!(t.result(&["boot", "a.st", "code.bin"])["code_bytes"], 2);

    t.result(&["create", "a.atr"]);
    std::fs::write(t.dir.join("sector.bin"), [7; 128]).unwrap();
    t.result(&["add", "a.atr", "sector.bin", "--sector", "4"]);
    let r = t.result(&["extract", "a.atr", "--sector", "4", "-o", "back.bin"]);
    assert_eq!(r["written"], json!([{"path": "back.bin", "bytes": 128}]));

    let r = t.result(&["hd", "new", "hd.img", "--size", "8M"]);
    assert_eq!(r["sectors"], 16384);
    t.result(&["hd", "add", "hd.img", "code.bin"]);
    let r = t.result(&["hd", "list", "hd.img"]);
    assert_eq!(r["partitions"].as_array().unwrap().len(), 1);
    assert_eq!(
        r["files"],
        json!([{"name": "CODE.BIN", "size": 2, "directory": false}])
    );
    let r = t.result(&["hd", "extract", "hd.img", "-d", "hd"]);
    assert_eq!(r["written"], json!([{"path": "hd/CODE.BIN", "bytes": 2}]));

    let r = t.result(&["backup", "new", "mcd", "b.brm"]);
    assert_eq!(r["written"][0]["bytes"], 8192);
    let r = t.result(&["backup", "info", "b.brm"]);
    assert_eq!((&r["kind"], &r["formatted"]), (&json!("mcd"), &json!(true)));
}
