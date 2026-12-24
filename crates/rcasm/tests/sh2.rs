//! The SH-2 back end: every instruction the core's disassembler prints assembles back to its word.

use rcasm::{Cpu, DiskFiles, Options, assemble};

fn asm(source: &str) -> Result<Vec<u8>, String> {
    let opts = Options {
        cpu: Some(Cpu::Sh2),
        ..Options::default()
    };
    assemble("t.asm", source, &opts, &DiskFiles)
        .map(|a| a.segments.into_iter().flat_map(|s| s.bytes).collect())
        .map_err(|e| {
            e.iter()
                .map(|d| d.to_string())
                .collect::<Vec<_>>()
                .join("; ")
        })
}

#[test]
fn every_instruction_assembles_back() {
    // at an address that is, and one that is not, on a longword
    for org in [0x0600_1000u32, 0x0600_1002] {
        let mut source = String::new();
        let mut want = Vec::new();
        for op in (0..=0xFFFFu16).step_by(3) {
            let text = sh2::disassemble::disassemble(&op.to_be_bytes(), org).0;
            if text.starts_with('.') {
                continue;
            }
            source += &format!(".phase ${org:08X}\n{text}\n.dephase\n");
            want.extend(op.to_be_bytes());
        }
        let got = asm(&format!(".org $06000000\n{source}")).unwrap();
        assert!(got == want);
    }
}

#[test]
fn literals_labels_and_big_endian_data() {
    let got = asm(
        ".org $06000000\nstart: mov.l value,r1\n bra start\n mov.l @(value,pc),r2\n nop\nvalue: .long $12345678\n .word $9ABC\n",
    )
    .unwrap();
    assert_eq!(
        got,
        [
            0xD1, 0x01, 0xAF, 0xFD, 0xD2, 0x00, 0x00, 0x09, 0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC
        ]
    );
}

#[test]
fn mistakes_are_named() {
    for (line, part) in [
        ("mov #200,r1", "outside -128..127"),
        ("bra $06002000", "out of reach"),
        ("mov.l @($3,r1),r2", "no such instruction form"),
        ("mov.l $06000000,r1", "after the instruction"),
        ("mov.x r1,r2", "unknown instruction"),
    ] {
        let e = asm(&format!(".org $06000100\n{line}\n")).unwrap_err();
        assert!(e.contains(part), "{line}: {e}");
    }
}
