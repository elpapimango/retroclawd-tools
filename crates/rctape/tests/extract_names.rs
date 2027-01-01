//! The name in a `.p81` is data from somebody else: `extract` must write into the output folder whatever it says.

use rc_testkit::{Tool, files_below, folder};

/// The ZX81 codes of the characters used here (the character set in the ZX81 BASIC manual, appendix A).
fn zx81(name: &str) -> Vec<u8> {
    let mut out: Vec<u8> = name
        .chars()
        .map(|c| match c {
            ' ' => 0,
            ':' => 14,
            '/' => 24,
            '.' => 27,
            '0'..='9' => 28 + (c as u8 - b'0'),
            'A'..='Z' => 38 + (c as u8 - b'A'),
            _ => panic!("{c}"),
        })
        .collect();
    *out.last_mut().unwrap() |= 0x80;
    out
}

#[test]
fn p81_names_stay_in_the_folder() {
    for (stored, file) in [
        ("DEMO", "demo.p"),
        ("MY GAME 1.2", "my_game_1.2.p"),
        ("../EVIL", ".._evil.p"),
        ("../../EVIL", ".._.._evil.p"),
        ("/EVIL", "_evil.p"),
        ("C:EVIL", "c_evil.p"),
        ("C:/EVIL", "c__evil.p"),
        ("SUB/EVIL", "sub_evil.p"),
        ("..", "...p"),
        (" ", ".p"),
    ] {
        let t = Tool {
            name: "rctape",
            exe: env!("CARGO_BIN_EXE_rctape"),
            dir: folder("rctape-names"),
        };
        let mut tape = zx81(stored);
        tape.extend_from_slice(&[0; 200]);
        std::fs::write(t.dir.join("a.p81"), tape).unwrap();
        let o = t.output(&["extract", "a.p81", "-d", "deep/out"]);
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success(), "{stored}: {err}");
        assert_eq!(
            files_below(&t.dir),
            ["a.p81".to_string(), format!("deep/out/{file}")],
            "{stored}"
        );
    }
}
