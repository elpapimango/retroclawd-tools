//! `--json`, read by `serde_json` and checked against the schema (see `rc-testkit`). Every command runs once.

use rc_testkit::{Tool, folder, json};

fn rcld(test: &str) -> Tool {
    let t = Tool {
        name: "rcld",
        exe: env!("CARGO_BIN_EXE_rcld"),
        dir: folder(&format!("rcld-{test}")),
    };
    std::fs::create_dir(t.dir.join("src")).unwrap();
    t
}

/// A layout with one source, assembled in one piece (`asm`) or to an object that is linked (`src`).
fn layout(t: &Tool, machine: &str, kind: &str) {
    std::fs::write(
        t.dir.join("game.toml"),
        format!("machine = \"{machine}\"\n[[input]]\n{kind} = \"src/a.s\"\n"),
    )
    .unwrap();
}

#[test]
fn help_stays_text_and_mistakes_are_documents() {
    let t = rcld("help");
    t.check_every_command();
    assert_eq!(
        t.failure(&["build", "gone.toml"], 2)[0]["code"],
        "RC-IO-E001"
    );
    std::fs::write(t.dir.join("bad.toml"), "machine = 5\n").unwrap();
    assert_eq!(t.failure(&["build", "bad.toml"], 2)[0]["file"], "bad.toml");
    assert!(
        t.result(&["template", "c64"])["text"]
            .as_str()
            .unwrap()
            .contains("machine")
    );
}

#[test]
fn a_build_lists_its_files_and_the_assemblers_warnings() {
    let t = rcld("build");
    layout(&t, "generic\"\ncpu = \"6502", "asm");
    std::fs::write(
        t.dir.join("src/a.s"),
        " .cpu 6502\n .org $1000\n lda later\n rts\nlater = $20\n",
    )
    .unwrap();
    let args = ["build", "game.toml", "-o", "a.bin", "--map", "a.map"];
    let doc = t.document(&args);
    assert_eq!(doc["ok"], true, "{doc:#}");
    assert_eq!(
        doc["result"]["written"][0],
        json!({"path": "a.bin", "bytes": 4})
    );
    assert_eq!(doc["result"]["written"][1]["path"], "a.map");
    let w = &doc["diagnostics"][0];
    assert_eq!((&w["code"], &w["line"]), (&json!("RC-ASM-W001"), &json!(3)));
    assert!(w["file"].as_str().unwrap().ends_with("src/a.s"), "{w}");
    assert_eq!(t.failure(&args, 2)[0]["code"], "RC-IO-E002");
    // the text output does not mention it
    let o = t.output(&["build", "game.toml", "-o", "b.bin"]);
    assert!(!String::from_utf8_lossy(&o.stderr).contains("warning"));
}

/// Each machine has its own way to the assembler; on all of them an error keeps its place.
#[test]
fn source_errors_keep_their_file_and_line_on_every_machine() {
    let t = rcld("errors");
    for (machine, kind, ext) in [
        ("c64", "asm", "prg"),
        ("c64", "src", "prg"),
        ("nes", "asm", "nes"),
        ("snes", "asm", "sfc"),
        ("pcengine", "asm", "pce"),
        ("genesis", "asm", "bin"),
        ("genesis", "src", "bin"),
        ("atari-st", "asm", "prg"),
        ("atari-st", "src", "prg"),
        ("amiga", "asm", "adf"),
        ("x68000", "asm", "x"),
    ] {
        layout(&t, machine, kind);
        std::fs::write(t.dir.join("src/a.s"), "\n\n frobnicate\n").unwrap();
        let out = format!("a.{ext}");
        let d = t.failure(&["build", "game.toml", "-o", &out], 2);
        let found = d.iter().any(|d| {
            d["code"] == "RC-ASM-E001"
                && d["line"] == 3
                && d["file"].as_str().unwrap().ends_with("src/a.s")
        });
        assert!(found, "{machine} {kind}: {d:#?}");
    }
}

#[test]
fn an_atari_program_lists_its_segments() {
    let t = rcld("xex");
    std::fs::write(
        t.dir.join("a.xex"),
        [0xFF, 0xFF, 0x00, 0x20, 0x01, 0x20, 0xEA, 0x60],
    )
    .unwrap();
    assert_eq!(
        t.result(&["inspect", "a.xex"])["segments"],
        json!([{"start": 0x2000, "end": 0x2001, "bytes": 2}])
    );
}
