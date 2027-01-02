//! Warnings, judged by running the program. The expected bytes are hand-assembled from MOS's opcode table
//! (MCS6500 programming manual), not taken from rcasm.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn out_file(test: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("warnings-{test}.bin"));
    let _ = std::fs::remove_file(&path);
    path
}

fn rcasm(source: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rcasm"))
        .args(["--cpu", "6502"])
        .arg(fixture(source))
        .args(args)
        .output()
        .unwrap()
}

/// The lines of standard error that are warnings, as (line number, text).
fn warnings(o: &Output, source: &str) -> Vec<(u32, String)> {
    let prefix = format!("{}:", fixture(source).display());
    String::from_utf8_lossy(&o.stderr)
        .lines()
        .filter(|l| l.contains(": warning: "))
        .map(|l| {
            let rest = l.strip_prefix(&prefix).expect("starts with the file");
            let (line, text) = rest.split_once(": warning: ").unwrap();
            (line.parse().unwrap(), text.to_string())
        })
        .collect()
}

const FORWARD: [u8; 19] = [
    0xAD, 0x20, 0x00, 0x9D, 0x20, 0x00, 0xB9, 0x20, 0x00, 0x4C, 0x20, 0x00, 0xA9, 0x20, 0xF0, 0x00,
    0xAD, 0x34, 0x12,
];

#[test]
fn only_operands_that_lost_their_zero_page_form_warn_and_the_bytes_stay() {
    let out = out_file("forward");
    let o = rcasm("forward_zero_page.s", &["-o", out.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0));
    let w = warnings(&o, "forward_zero_page.s");
    assert_eq!(w.iter().map(|w| w.0).collect::<Vec<_>>(), [2, 3], "{w:?}");
    assert!(w[0].1.contains("lda later"), "{w:?}");
    let bytes = std::fs::read(out).unwrap();
    assert_eq!(bytes[..19], FORWARD);
    assert_eq!(bytes[19..], [0x60]);
}

#[test]
fn a_macro_line_warns_once() {
    let o = rcasm("forward_zero_page_macro.s", &["--check"]);
    assert_eq!(o.status.code(), Some(0));
    let w = warnings(&o, "forward_zero_page_macro.s");
    assert_eq!(w.iter().map(|w| w.0).collect::<Vec<_>>(), [3]);
}

#[test]
fn a_clean_source_has_no_warnings_and_the_same_bytes() {
    let out = out_file("clean");
    let o = rcasm("clean.s", &["--deny-warnings", "-o", out.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0));
    assert!(warnings(&o, "clean.s").is_empty());
    assert_eq!(
        std::fs::read(out).unwrap(),
        [0xA5, 0x20, 0xAD, 0x20, 0x00, 0x95, 0x20, 0x4C, 0x00, 0xC0]
    );
}

#[test]
fn deny_warnings_fails_and_writes_nothing() {
    for extra in [
        &["--deny-warnings"][..],
        &["--deny-warnings", "--no-warnings"],
    ] {
        let out = out_file("denied");
        let mut args = vec!["-o", out.to_str().unwrap()];
        args.extend(extra);
        let o = rcasm("forward_zero_page.s", &args);
        assert_eq!(o.status.code(), Some(1));
        assert!(!out.exists());
    }
    let o = rcasm("forward_zero_page.s", &["--check", "--deny-warnings"]);
    assert_eq!(o.status.code(), Some(1));
}

#[test]
fn no_warnings_hides_them() {
    let o = rcasm("forward_zero_page.s", &["--check", "--no-warnings"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(warnings(&o, "forward_zero_page.s").is_empty());
}

#[test]
fn objects_warn_about_constants_but_not_about_addresses_the_linker_chooses() {
    let source = " .import ext\n lda later\n lda ext\n lda label\nlabel: rts\nlater = $20\n";
    let opts = rcasm::Options {
        cpu: Some(rcasm::Cpu::Mos6502),
        ..rcasm::Options::default()
    };
    let (object, w) =
        rcasm::assemble_object_with_warnings("t.s", source, &opts, &rcasm::DiskFiles).unwrap();
    assert_eq!(w.iter().map(|w| w.line).collect::<Vec<_>>(), [2], "{w:?}");
    assert_eq!(object.sections[0].bytes[..3], [0xAD, 0x20, 0x00]);
    assert_eq!(object.relocs.len(), 2);
}
