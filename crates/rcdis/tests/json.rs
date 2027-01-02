//! `--json`, read by `serde_json` and checked against the schema (see `rc-testkit`).

use rc_testkit::{Tool, folder, json};

#[test]
fn every_cpu_family_reports() {
    let t = Tool {
        name: "rcdis",
        exe: env!("CARGO_BIN_EXE_rcdis"),
        dir: folder("rcdis"),
    };
    t.check_every_command();
    // RTS on the 6502, RTS on the 68000, RTL on the 65816, RTS and NOP on the SH-2
    for (cpu, bytes, n, word) in [
        ("6502", &[0x60u8][..], 1, "RTS"),
        ("68000", &[0x4E, 0x75], 1, "RTS"),
        ("65816", &[0x6B], 1, "RTL"),
        ("sh2", &[0x00, 0x0B, 0x00, 0x09], 2, "RTS"),
    ] {
        std::fs::write(t.dir.join("a.bin"), bytes).unwrap();
        let args = ["a.bin", "--cpu", cpu, "--org", "$1000"];
        let r = t.result(&args);
        assert_eq!(r["instructions"], n, "{cpu}");
        let source = r["source"].as_str().unwrap();
        assert!(source.to_ascii_uppercase().contains(word), "{source}");
        assert_eq!(r["written"], json!([]));
        // the text mode prints that very source
        assert_eq!(t.output(&args).stdout, source.as_bytes());
        let out = format!("{cpu}.s");
        let r = t.result(&[&args[..], &["-o", &out]].concat());
        assert_eq!(r["source"], json!(null));
        assert_eq!(r["written"], json!([{"path": out, "bytes": source.len()}]));
    }
    assert_eq!(
        t.failure(&["gone.bin", "--cpu", "z80", "--org", "0"], 1)[0]["code"],
        "RC-IO-E001"
    );
    let d = t.failure(&["a.bin", "--cpu", "z80"], 1);
    assert!(d[0]["message"].as_str().unwrap().contains("--org"));
}
