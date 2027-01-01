//! The SM83: every instruction the disassembler shows assembles back to the same bytes, and the other spellings.
use rcasm::{Cpu, DiskFiles, Options, assemble, flat_image};

fn asm(source: &str) -> Result<Vec<u8>, String> {
    let options = Options {
        cpu: Some(Cpu::Sm83),
        ..Options::default()
    };
    let a = assemble("t.asm", source, &options, &DiskFiles)
        .map_err(|e| e.iter().map(|d| d.to_string()).collect::<String>())?;
    Ok(flat_image(&a, 0)?.1)
}

#[test]
fn every_instruction_assembles_back() {
    let mut checked = 0;
    for n in [0x00u8, 0x12, 0x80, 0xFF] {
        for op in 0..=255u8 {
            let all: Vec<u8> = if op == 0xCB {
                (0..=255).collect()
            } else {
                vec![n]
            };
            for second in all {
                let bytes = [op, second, 0x34];
                let (text, len) = sm83::disassemble::disassemble_at(&bytes, 0x4000);
                if text.starts_with('.') || (op == 0x10 && n != 0) {
                    continue; // no instruction; `stop` is written with a zero
                }
                let back = asm(&format!(" .org $4000\n {text}\n")).expect(&text);
                assert_eq!(back, bytes[..len], "{text}");
                checked += 1;
            }
        }
    }
    // 256 less the prefix and the eleven codes that are none, four times; `stop` once; the prefix's 256 four times
    assert_eq!(checked, 243 * 4 + 1 + 256 * 4);
}

/// Opcodes from the published instruction table (Pan Docs), so the disassembler is not its own judge.
#[test]
fn other_spellings_and_the_published_opcodes() {
    for (text, want) in [
        ("ld a,[hl+]", &[0x2A][..]),
        ("LD [HLI],A", &[0x22]),
        ("ldd a,(hl)", &[0x3A]),
        ("ldi (hl),a", &[0x22]),
        ("ldh a,[$ff44]", &[0xF0, 0x44]),
        ("ldh ($40),a", &[0xE0, 0x40]),
        ("ld a,($ff44)", &[0xFA, 0x44, 0xFF]),
        ("ld [c],a", &[0xE2]),
        ("ld a,($ff00+c)", &[0xF2]),
        ("ld hl,sp-2", &[0xF8, 0xFE]),
        ("ld hl,sp+5", &[0xF8, 0x05]),
        ("add sp,-2", &[0xE8, 0xFE]),
        ("ld ($c000),sp", &[0x08, 0x00, 0xC0]),
        ("sub a,b", &[0x90]),
        ("add b", &[0x80]),
        ("cp a,3+4", &[0xFE, 0x07]),
        ("xor a", &[0xAF]),
        ("jp (hl)", &[0xE9]),
        ("swap a", &[0xCB, 0x37]),
        ("bit 7,h", &[0xCB, 0x7C]),
        ("rst $38", &[0xFF]),
        ("rst 8", &[0xCF]),
        ("stop", &[0x10, 0x00]),
        ("reti", &[0xD9]),
    ] {
        assert_eq!(
            asm(&format!(" .org 0\n {text}\n")).as_deref(),
            Ok(want),
            "{text}"
        );
    }
    assert_eq!(
        asm(
            " .org $150\nloop: ldh a,(LY)\n cp 144\n jr nz,loop\n jr next\nnext: ret\nLY = $ff44\n"
        ),
        Ok(vec![0xF0, 0x44, 0xFE, 144, 0x20, 0xFA, 0x18, 0x00, 0xC9])
    );
}

#[test]
fn what_it_cannot_do_is_an_error() {
    for text in [
        "ld ix,0",
        "djnz 0",
        "ex de,hl",
        "jp po,0",
        "in a,(1)",
        "ldir",
        "ldh a,($c000)",
        "ld hl,sp+128",
        "ld a,256",
        "bit 8,a",
        "rst 9",
        "jr 200",
        "ld ($fe00+c),a",
    ] {
        assert!(asm(&format!(" .org 0\n {text}\n")).is_err(), "{text}");
    }
}
