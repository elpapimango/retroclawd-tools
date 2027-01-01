//! `--json`, read by `serde_json` and checked against the schema (see `rc-testkit`).

use rc_testkit::{Tool, Value, folder, json};

fn rcasm(test: &str) -> Tool {
    Tool {
        name: "rcasm",
        exe: env!("CARGO_BIN_EXE_rcasm"),
        dir: folder(&format!("rcasm-{test}")),
    }
}

const FORWARD: &str = include_str!("fixtures/forward_zero_page.s");

#[test]
fn help_and_version_stay_text_and_mistakes_are_documents() {
    let t = rcasm("help");
    t.check_every_command();
    let d = t.failure(&["a.s", "--no-such-option"], 2);
    assert_eq!(d[0]["code"], "RC-CLI-E001");
    assert!(
        d[0]["message"]
            .as_str()
            .unwrap()
            .contains("--no-such-option")
    );
}

#[test]
fn an_assembly_lists_segments_files_and_warnings() {
    let t = rcasm("ok");
    std::fs::create_dir(t.dir.join("src")).unwrap();
    std::fs::write(t.dir.join("src/a.s"), FORWARD).unwrap();
    let source = format!("src{}a.s", std::path::MAIN_SEPARATOR);
    let args = ["--cpu", "6502", &source, "-o", "a.bin"];
    let doc = t.document(&args);
    assert_eq!(
        doc["result"],
        json!({
            "cpu": "6502",
            "segments": [{"start": 0xC000, "end": 0xC013, "bytes": 20, "bank": 0}],
            "written": [{"path": "a.bin", "bytes": 20}]
        })
    );
    let d = doc["diagnostics"].as_array().unwrap();
    let at: Vec<&Value> = d.iter().map(|d| &d["line"]).collect();
    assert_eq!(at, [2, 3]);
    assert!(d.iter().all(|d| d["file"] == "src/a.s"
        && d["severity"] == "warning"
        && d["code"] == "RC-ASM-W001"));

    // the output is there now
    let d = t.failure(&args, 1);
    assert_eq!(d[0]["code"], "RC-IO-E002");
    assert_eq!(d[0]["file"], "a.bin");
    // the same run gives the same text
    let check = ["--cpu", "6502", &source, "--check", "--json"];
    assert_eq!(t.output(&check).stdout, t.output(&check).stdout);
    let quiet = t.document(&["--cpu", "6502", &source, "--check", "--no-warnings"]);
    assert_eq!(quiet["diagnostics"], json!([]));
    assert_eq!(quiet["result"]["written"], json!([]));
}

#[test]
fn errors_have_places_in_order_and_codes() {
    let t = rcasm("bad");
    std::fs::write(t.dir.join("a.s"), " .org $c000\n lda nope\n bogus\n").unwrap();
    for cpu in ["6502", "68000"] {
        let d = t.failure(&["--cpu", cpu, "a.s", "--check"], 1);
        assert!(!d.is_empty());
        assert!(
            d.iter()
                .all(|d| d["file"] == "a.s" && d["code"] == "RC-ASM-E001")
        );
        assert!(d.is_sorted_by_key(|d| d["line"].as_u64()));
        assert!(d.iter().any(|d| d["line"] == 3), "{cpu}: {d:?}");
    }
    let d = t.failure(&["--cpu", "6502", "gone.s", "--check"], 1);
    assert_eq!(d[0]["code"], "RC-IO-E001");
    assert_eq!(d[0]["file"], "gone.s");
}

#[test]
fn denied_warnings_say_so_even_when_hidden() {
    let t = rcasm("deny");
    std::fs::write(t.dir.join("a.s"), FORWARD).unwrap();
    let base = ["--cpu", "6502", "a.s", "--check", "--deny-warnings"];
    let codes = |d: Vec<Value>| -> Vec<Value> { d.iter().map(|d| d["code"].clone()).collect() };
    assert_eq!(
        codes(t.failure(&base, 1)),
        ["RC-ASM-E002", "RC-ASM-W001", "RC-ASM-W001"]
    );
    let hidden = [&base[..], &["--no-warnings"]].concat();
    assert_eq!(codes(t.failure(&hidden, 1)), ["RC-ASM-E002"]);
}

#[test]
fn objects_and_68000_programs_have_results_too() {
    let t = rcasm("kinds");
    std::fs::write(t.dir.join("a.s"), " .import ext\n jmp ext\n").unwrap();
    let r = t.result(&["--cpu", "6502", "a.s", "-f", "object", "-o", "a.rco"]);
    assert_eq!(r["relocations"], 1);
    assert_eq!(r["written"][0]["path"], "a.rco");
    std::fs::write(t.dir.join("b.s"), " rts\n").unwrap();
    let r = t.result(&["--cpu", "68000", "b.s", "-f", "gemdos", "-o", "b.prg"]);
    assert_eq!((&r["cpu"], &r["text_bytes"]), (&json!("68000"), &json!(2)));
}
