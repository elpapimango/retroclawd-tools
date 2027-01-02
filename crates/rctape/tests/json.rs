//! `--json`, read by `serde_json` and checked against the schema (see `rc-testkit`). Every command runs once.

use rc_testkit::{Tool, folder, json};

fn rctape(test: &str) -> Tool {
    Tool {
        name: "rctape",
        exe: env!("CARGO_BIN_EXE_rctape"),
        dir: folder(&format!("rctape-{test}")),
    }
}

#[test]
fn help_stays_text_and_mistakes_are_documents() {
    let t = rctape("help");
    t.check_every_command();
    assert_eq!(t.failure(&["list", "gone.tap"], 2)[0]["code"], "RC-IO-E001");
}

#[test]
fn a_spectrum_tape_through_every_command() {
    let t = rctape("spectrum");
    std::fs::write(t.dir.join("one.bin"), [1, 2, 3]).unwrap();
    let r = t.result(&["add", "a.tap", "one.bin"]);
    assert_eq!(r["blocks"], 2);
    // two length words, a 19-byte header block, the data with flag and checksum
    assert_eq!(
        r["written"],
        json!([{"path": "a.tap", "bytes": 2 + 19 + 2 + 5}])
    );

    let r = t.result(&["list", "a.tap"]);
    let blocks = r["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 2);
    assert_eq!(
        (&blocks[1]["block"], &blocks[1]["checksum_ok"]),
        (&json!(2), &json!(true))
    );
    let r = t.result(&["info", "a.tap"]);
    assert_eq!((&r["blocks"], &r["bad_checksums"]), (&json!(2), &json!(0)));
    assert_eq!(t.result(&["validate", "a.tap"])["problems"], json!([]));

    let r = t.result(&["cat", "a.tap", "2"]);
    assert_eq!(
        (&r["bytes"], &r["hex"], &r["text"]),
        (&json!(3), &json!("010203"), &json!(null))
    );
    let r = t.result(&["cat", "a.tap", "2", "--hex"]);
    assert!(r["text"].as_str().unwrap().contains("01 02 03"));

    assert_eq!(t.result(&["cut", "a.tap", "2", "-o", "b.tap"])["blocks"], 1);
    assert_eq!(
        t.result(&["merge", "a.tap", "b.tap", "-o", "c.tzx"])["blocks"],
        3
    );
    assert!(t.result(&["convert", "c.tzx", "c.tap"])["notes"].is_array());
    let r = t.result(&["rm", "c.tzx", "3"]);
    assert_eq!((&r["removed"], &r["blocks"]), (&json!(1), &json!(2)));
    assert_eq!(
        t.result(&["split", "a.tap", "-d", "parts"])["written"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        t.result(&["cleanup", "a.tap", "--all", "-o", "d.tap"])["blocks"],
        2
    );
    let r = t.result(&["extract", "a.tap", "2", "-o", "back.bin"]);
    assert_eq!(r["written"], json!([{"path": "back.bin", "bytes": 3}]));

    // a wrong checksum: the check finishes, fails and says where
    let mut raw = std::fs::read(t.dir.join("a.tap")).unwrap();
    *raw.last_mut().unwrap() ^= 1;
    std::fs::write(t.dir.join("a.tap"), raw).unwrap();
    let doc = t.document(&["validate", "a.tap"]);
    assert_eq!(
        (&doc["exit"], &doc["result"]["ok"]),
        (&json!(1), &json!(false))
    );
    assert_eq!(doc["diagnostics"][0]["code"], "RC-TAPE-E001");
}

/// A `.t64` and a raw C64 `.tap`, built from their published layouts; both once ignored `--json`.
#[test]
fn commodore_tapes() {
    let t = rctape("commodore");
    let mut t64 = b"C64S tape image file".to_vec();
    t64.resize(32, 0);
    t64.extend([0, 1, 1, 0, 1, 0, 0, 0]);
    t64.extend([b' '; 24]);
    t64.extend([
        1, 0x82, 0x01, 0x08, 0x03, 0x08, 0, 0, 96, 0, 0, 0, 0, 0, 0, 0,
    ]);
    t64.extend(b"HELLO           ");
    t64.extend([0xAA, 0xBB]);
    std::fs::write(t.dir.join("a.t64"), t64).unwrap();
    let r = t.result(&["info", "a.t64"]);
    assert_eq!((&r["entries"], &r["data_bytes"]), (&json!(1), &json!(2)));
    let e = &t.result(&["list", "a.t64"])["entries"][0];
    assert_eq!(
        (&e["name"], &e["start"], &e["size"]),
        (&json!("HELLO"), &json!(0x801), &json!(2))
    );

    let mut tap = b"C64-TAPE-RAW".to_vec();
    tap.extend([1, 0, 0, 0, 3, 0, 0, 0, 0x30, 0x42, 0x56]);
    std::fs::write(t.dir.join("a.tap"), tap).unwrap();
    assert_eq!(t.result(&["list", "a.tap"])["pulses"], 3);
    assert_eq!(t.result(&["info", "a.tap"])["pulses"], 3);

    std::fs::write(t.dir.join("v.prg"), [1, 0x10, 0x60]).unwrap();
    assert_eq!(t.result(&["from-prg", "v.prg", "v.tap"])["name"], "V");
    assert_eq!(t.result(&["list", "v.tap"])["region"], "PAL");
    assert_eq!(t.result(&["validate", "v.tap"])["ok"], true);
}

#[test]
fn an_msx_tape() {
    let t = rctape("msx");
    std::fs::write(t.dir.join("code.bin"), [0xC9; 9]).unwrap();
    let add = ["add", "a.cas", "code.bin", "--load", "0x9000"];
    let r = t.result(&add);
    assert_eq!(r["written"][0]["path"], "a.cas");
    assert_eq!(t.result(&["list", "a.cas"])["records"][0]["kind"], "name");
    assert_eq!(t.result(&["validate", "a.cas"])["ok"], true);
    let r = t.result(&["extract", "a.cas", "-d", "out"]);
    assert_eq!(r["written"], json!([{"path": "out/code.bin", "bytes": 16}]));
    let gone = t.failure(&["add", "a.cas", "gone.bin", "--load", "0x9000"], 2);
    assert_eq!(gone[0]["code"], "RC-IO-E001");
}
