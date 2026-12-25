//! The 32X target: the headers, the jumps for the exceptions, the SDRAM block and what it refuses.

use rcld::layout;
use std::path::PathBuf;

struct Project(PathBuf);

impl Project {
    fn new(tag: &str, main: &str, sub: &str) -> Project {
        let dir = std::env::temp_dir().join(format!("rcld-32x-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.s"), main).unwrap();
        std::fs::write(dir.join("sub.s"), sub).unwrap();
        Project(dir)
    }
    fn build(&self, more: &str) -> Result<rcld::Build, String> {
        let text =
            format!("machine = \"sega32x\"\n{more}\n[[input]]\nasm = [\"main.s\", \"sub.s\"]\n");
        rcld::build(
            &layout::parse(&text)?,
            &self.0,
            &self.0.join("game.32x"),
            &[],
        )
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const MAIN: &str = "        .org $880800\nstart:  bra.s start\nvint:   rte\n";
const SUB: &str = ".cpu sh2\n        .org $06000100\nmaster: bra master\n        nop\nslave:  bra slave\n        nop\n        .word 1\n";

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(b[at..at + 4].try_into().unwrap())
}

#[test]
fn the_cartridge_has_both_headers_the_jumps_and_the_sdram_block() {
    let p = Project::new("ok", MAIN, SUB);
    let b = p.build("name = \"DEMO\"").unwrap();
    let d = &b.bytes;
    assert_eq!(d.len(), 0x2_0000);
    assert_eq!((be32(d, 0), be32(d, 4)), (0x0100_0000, 0x3F0));
    // the vertical interrupt: the vector, the jump there, its label; one without a label loops
    assert_eq!(be32(d, 0x78), 0x88_02B4);
    assert_eq!(
        (&d[0x2B4..0x2B6], be32(d, 0x2B6)),
        (&[0x4E, 0xF9][..], 0x88_0802)
    );
    assert_eq!(be32(d, 0x20E), 0x88_020C);
    assert_eq!(&d[0x100..0x124], b"SEGA 32X        (C)RCLD 2026.DECDEMO");
    assert_eq!(&d[0x3C0..0x3D0], b"MARS CHECK MODE ");
    // version, source, destination, length, starts, vectors
    let user: Vec<u32> = (0..8).map(|i| be32(d, 0x3D0 + 4 * i)).collect();
    assert_eq!(
        user,
        [
            0,
            0x810,
            0x100,
            12,
            0x0600_0100,
            0x0600_0104,
            0x0600_0100,
            0x0600_0100
        ]
    );
    assert_eq!(&d[0x800..0x804], &[0x60, 0xFE, 0x4E, 0x73]);
    assert_eq!(
        &d[0x810..0x81C],
        &[0xAF, 0xFE, 0, 9, 0xAF, 0xFE, 0, 9, 0, 1, 0, 0]
    );
    let sum = d[0x200..].chunks(2).fold(0u16, |s, w| {
        s.wrapping_add(u16::from_be_bytes([w[0], w[1]]))
    });
    assert_eq!(d[0x18E..0x190], sum.to_be_bytes());
    assert!(b.notes.iter().any(|n| n.contains("security")));
    assert!(b.symbols_text.contains("master = $6000100"));
}

#[test]
fn the_initial_program_comes_from_a_file_or_a_cartridge() {
    let p = Project::new("sec", MAIN, SUB);
    let code: Vec<u8> = (0..0x410u32).map(|i| (i * 7) as u8).collect();
    std::fs::write(p.0.join("code.bin"), &code).unwrap();
    let options = |f: &str| format!("[options]\nsecurity = \"{f}\"");
    let b = p.build(&options("code.bin")).unwrap();
    assert!(b.notes.is_empty(), "{:?}", b.notes);
    assert_eq!(&b.bytes[0x3F0..0x800], &code[..]);
    // the cartridge just made serves as well
    std::fs::write(p.0.join("game.32x"), &b.bytes).unwrap();
    assert_eq!(p.build(&options("game.32x")).unwrap().bytes, b.bytes);
    std::fs::write(p.0.join("bad.bin"), [0; 100]).unwrap();
    assert!(p.build(&options("bad.bin")).unwrap_err().contains("1040"));
}

#[test]
fn what_cannot_be_a_cartridge_is_refused_in_words() {
    for (tag, main, sub, says) in [
        ("low", "        .org $880400\nstart: rts\n", SUB, "$880800"),
        ("ram", "        .org $FF0000\nstart: rts\n", SUB, "$880800"),
        (
            "late",
            "        .org $880900\nstart: rts\n",
            SUB,
            "nothing at $880800",
        ),
        (
            "none",
            MAIN,
            ".cpu sh2\n .org $06000000\nmaster: nop\n",
            "slave",
        ),
        (
            "over",
            MAIN,
            ".cpu sh2\n .org $02000800\nmaster:\nslave: nop\n",
            "overlaps",
        ),
        (
            "two",
            MAIN,
            "        .org $890000\n        rts\n",
            "SH-2 source",
        ),
    ] {
        let e = Project::new(tag, main, sub)
            .build("")
            .map(|_| ())
            .unwrap_err();
        assert!(e.contains(says), "{tag}: {e}");
    }
}
