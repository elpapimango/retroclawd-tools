//! `--json`, read by `serde_json` and checked against the schema (see `rc-testkit`). Every command runs once.

use rc_testkit::{Tool, folder, json};

fn rcchd(test: &str) -> Tool {
    Tool {
        name: "rcchd",
        exe: env!("CARGO_BIN_EXE_rcchd"),
        dir: folder(&format!("rcchd-{test}")),
    }
}

fn paths(r: &rc_testkit::Value) -> Vec<&str> {
    let files = r["written"].as_array().unwrap();
    files.iter().map(|f| f["path"].as_str().unwrap()).collect()
}

#[test]
fn raw_data_and_metadata() {
    let t = rcchd("raw");
    t.check_every_command();
    let data: Vec<u8> = (0..32768u32).map(|i| (i / 64) as u8).collect();
    std::fs::write(t.dir.join("a.bin"), &data).unwrap();
    let create = [
        "createraw",
        "-i",
        "a.bin",
        "-o",
        "a.chd",
        "-hs",
        "4096",
        "-us",
        "512",
    ];
    let made = t.result(&create);
    assert_eq!((&made["hunks"], paths(&made)), (&json!(8), vec!["a.chd"]));
    let d = t.failure(&create, 1);
    assert_eq!(
        (&d[0]["code"], &d[0]["file"]),
        (&json!("RC-IO-E002"), &json!("a.chd"))
    );
    for command in ["info", "verify", "delmeta"] {
        let tag: &[&str] = if command == "delmeta" {
            &["-t", "TEST"]
        } else {
            &[]
        };
        let d = t.failure(&[&[command, "-i", "gone.chd"], tag].concat(), 1);
        assert_eq!(
            (&d[0]["code"], &d[0]["file"]),
            (&json!("RC-IO-E001"), &json!("gone.chd"))
        );
    }

    t.result(&["addmeta", "-i", "a.chd", "-t", "TEST", "-vt", "hello"]);
    let info = t.result(&["info", "-i", "a.chd", "-v"]);
    assert_eq!(info["logical_bytes"], 32768);
    assert_eq!(info["data_sha1"], made["data_sha1"]);
    assert_eq!(info["metadata"][0]["text"], "hello");
    assert_eq!(
        t.result(&["dumpmeta", "-i", "a.chd", "-t", "TEST"])["hex"],
        "68656c6c6f00"
    );
    let r = t.result(&["dumpmeta", "-i", "a.chd", "-t", "TEST", "-o", "m.bin"]);
    assert_eq!(r["written"], json!([{"path": "m.bin", "bytes": 6}]));
    t.result(&["delmeta", "-i", "a.chd", "-t", "TEST"]);

    assert_eq!(t.result(&["verify", "-i", "a.chd"])["overall_ok"], true);
    t.result(&["copy", "-i", "a.chd", "-o", "b.chd", "-c", "none"]);
    let r = t.result(&["extractraw", "-i", "b.chd", "-o", "b.bin"]);
    assert_eq!(r["written"], json!([{"path": "b.bin", "bytes": 32768}]));
    assert_eq!(std::fs::read(t.dir.join("b.bin")).unwrap(), data);

    // a wrong hash in the header (the overall SHA-1 is at 84): the result stays, the outcome is not ok
    let mut bytes = std::fs::read(t.dir.join("a.chd")).unwrap();
    bytes[84] ^= 1;
    std::fs::write(t.dir.join("a.chd"), bytes).unwrap();
    let doc = t.document(&["verify", "-i", "a.chd"]);
    assert_eq!((&doc["exit"], &doc["ok"]), (&json!(1), &json!(false)));
    assert_eq!(doc["diagnostics"][0]["code"], "RC-CHD-E001");
    assert_eq!(
        (&doc["result"]["data_ok"], &doc["result"]["overall_ok"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(t.result(&["verify", "-i", "a.chd", "--fix"])["fixed"], true);
    assert_eq!(t.result(&["verify", "-i", "a.chd"])["overall_ok"], true);
}

#[test]
fn disks_and_discs() {
    let t = rcchd("discs");
    std::fs::write(t.dir.join("d.iso"), vec![7u8; 2048 * 20]).unwrap();
    t.result(&["createdvd", "-i", "d.iso", "-o", "d.chd"]);
    t.result(&["extractdvd", "-i", "d.chd", "-o", "d2.iso"]);
    t.result(&["createhd", "-chs", "10,2,8", "-o", "h.chd"]);
    let r = t.result(&["extracthd", "-i", "h.chd", "-o", "h.img"]);
    assert_eq!(r["written"][0]["bytes"], 10 * 2 * 8 * 512);
    t.result(&["createcd", "-i", "d.iso", "-o", "c.chd"]);
    let r = t.result(&["extractcd", "-i", "c.chd", "-o", "c.cue"]);
    assert_eq!(paths(&r), ["c.bin", "c.cue"]);
    assert_eq!(r["written"][0]["bytes"], 2048 * 20);
    let d = t.failure(&["extractcd", "-i", "c.chd", "-o", "c.cue"], 1);
    assert_eq!(
        (&d[0]["code"], &d[0]["file"]),
        (&json!("RC-IO-E002"), &json!("c.bin"))
    );
    assert_eq!(
        t.result(&["listtemplates"])["templates"]
            .as_array()
            .unwrap()
            .len(),
        17
    );
    for command in ["createld", "extractld"] {
        assert!(!t.failure(&[command, "-i", "x"], 1).is_empty());
    }
}
