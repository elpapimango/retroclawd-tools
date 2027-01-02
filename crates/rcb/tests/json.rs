//! `--json`, read by `serde_json` and checked against the schema (see `rc-testkit`). Every command runs once.

use rc_testkit::{Tool, folder, json};

fn rcb(test: &str) -> Tool {
    Tool {
        name: "rcb",
        exe: env!("CARGO_BIN_EXE_rcb"),
        dir: folder(&format!("rcb-{test}")),
    }
}

#[test]
fn a_project_from_new_to_clean() {
    let t = rcb("project");
    t.check_every_command();
    assert_eq!(t.failure(&["build"], 1)[0]["code"], "RC-IO-E001");

    let r = t.result(&["new", "game", "--machine", "c64"]);
    let files = r["written"].as_array().unwrap();
    assert!(
        files
            .iter()
            .any(|f| f["path"].as_str().unwrap().ends_with("game/rcb.toml"))
    );
    let r = t.result(&["check", "-C", "game"]);
    assert_eq!((&r["machine"], &r["written"]), (&json!("c64"), &json!([])));
    let r = t.result(&["build", "-C", "game"]);
    let image = &r["written"][0];
    assert_eq!(image["path"], "game/build/game.prg");
    assert_eq!(image["bytes"], r["image_bytes"]);
    let on_disk = std::fs::metadata(t.dir.join("game/build/game.prg"))
        .unwrap()
        .len();
    assert_eq!(image["bytes"], on_disk);

    assert_eq!(
        t.result(&["clean", "-C", "game"])["removed"],
        json!(["game/build"])
    );
    assert_eq!(t.result(&["clean", "-C", "game"])["removed"], json!([]));
}

#[test]
fn the_lists() {
    let t = rcb("lists");
    let r = t.result(&["targets"]);
    let c64 = r["targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["machine"] == "c64")
        .unwrap();
    assert_eq!(
        (&c64["extension"], &c64["kind"]),
        (&json!("prg"), &json!("home computers"))
    );
    let kits = t.result(&["kits"]);
    let name = kits["kits"][0]["machine"].as_str().unwrap();
    assert!(
        !t.result(&["kit", name])["text"]
            .as_str()
            .unwrap()
            .is_empty()
    );
}

/// The emulator's own output must not get into the document. cargo stands in for it: it prints its version and ends.
#[test]
fn run_and_debug_keep_standard_output_for_the_document() {
    let t = rcb("run");
    t.result(&["new", "game", "--machine", "c64"]);
    let toml = t.dir.join("game/rcb.toml");
    let text = std::fs::read_to_string(&toml).unwrap();
    std::fs::write(&toml, format!("{text}\n[run]\nargs = [\"--version\"]\n")).unwrap();
    // SAFETY: the only test of this file that reads or writes the environment variable
    unsafe { std::env::set_var("RCB_EMULATOR", env!("CARGO")) };
    for command in ["run", "debug"] {
        let doc = t.document(&[command, "-C", "game"]);
        if command == "run" {
            assert_eq!(doc["result"]["args"], json!(["--version"]), "{doc:#}");
        }
    }
}
