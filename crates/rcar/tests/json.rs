//! `--json`, read by `serde_json` and checked against the schema (see `rc-testkit`). Every command runs once.

use rc_testkit::{Tool, folder, json};

#[test]
fn a_library_through_every_command() {
    let t = Tool {
        name: "rcar",
        exe: env!("CARGO_BIN_EXE_rcar"),
        dir: folder("rcar-all"),
    };
    t.check_every_command();
    for (name, source) in [
        ("a", ".export fa\n.import fb\nfa: jsr fb\n rts\n"),
        ("b", ".export fb\nfb: rts\n"),
    ] {
        let opts = rcasm::Options {
            cpu: Some(rcasm::Cpu::Mos6502),
            ..rcasm::Options::default()
        };
        let o = rcasm::assemble_object(name, source, &opts, &rcasm::DiskFiles).unwrap();
        std::fs::write(t.dir.join(format!("{name}.rco")), o.encode()).unwrap();
    }
    let r = t.result(&["create", "l.rca", "a.rco"]);
    assert_eq!(r["written"][0]["path"], "l.rca");
    assert_eq!(
        t.failure(&["create", "l.rca", "a.rco"], 1)[0]["code"],
        "RC-IO-E002"
    );
    assert_eq!(
        t.failure(&["create", "m.rca", "gone.rco"], 1)[0]["code"],
        "RC-IO-E001"
    );
    std::fs::write(t.dir.join("bad.rca"), "no").unwrap();
    assert_eq!(t.failure(&["list", "bad.rca"], 1)[0]["file"], "bad.rca");
    assert_eq!(t.result(&["add", "l.rca", "b.rco"])["members"], 2);
    let r = t.result(&["list", "l.rca"]);
    let a = &r["members"][0];
    assert_eq!((&a["name"], &a["code_bytes"]), (&json!("a.rco"), &json!(4)));
    assert_eq!(
        (&a["exports"], &a["imports"]),
        (&json!(["fa"]), &json!(["fb"]))
    );
    std::fs::create_dir(t.dir.join("out")).unwrap();
    let r = t.result(&["extract", "l.rca", "b.rco", "-d", "out"]);
    assert_eq!(r["written"][0]["path"], "out/b.rco");
    assert_eq!(t.result(&["delete", "l.rca", "a.rco"])["members"], 1);
}
