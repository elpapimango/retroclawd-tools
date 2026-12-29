//! The V30 back end. That the core's disassembler names every instruction as NEC does is checked in `rc-v30` against a suite
//! recorded from the chip; here everything it prints has to assemble back.

use rcasm::{Cpu, DiskFiles, Options, assemble};

fn asm(source: &str) -> Result<Vec<u8>, String> {
    let opts = Options {
        cpu: Some(Cpu::V30),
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
    // every opcode with every byte after it, the rest varying; with and without prefixes
    let mut source = String::from(".org $8000\n");
    let mut want: Vec<u8> = Vec::new();
    let mut forms = 0;
    let mut seed = 0x1234_5678u32;
    for prefix in [
        &[][..],
        &[0x26],
        &[0xF3],
        &[0xF0, 0x2E],
        &[0x65, 0x36],
        &[0x0F],
    ] {
        for n in 0..0x10000u32 {
            // the plain opcodes whole, a sample behind the prefixes
            if !matches!(prefix, [] | [0x0F]) && n % 7 != 0 {
                continue;
            }
            seed = seed.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
            let bytes = [
                prefix,
                &(n as u16).to_be_bytes(),
                &seed.to_be_bytes(),
                &[0x7F, 0x80],
            ]
            .concat();
            let (text, length) = v30::disassemble::disassemble(&bytes, 0x8000);
            if text.starts_with('.') {
                continue;
            }
            source += &format!(".phase $8000\n{text}\n.dephase\n");
            want.extend(&bytes[..length]);
            forms += 1;
            // keep the image below the end of memory
            if want.len() > 0xE_0000 {
                assert!(asm(&source).unwrap() == want);
                source = String::from(".org $8000\n");
                want.clear();
            }
        }
    }
    assert!(asm(&source).unwrap() == want);
    assert!(forms > 70_000, "{forms}");
}

/// Encodings from the instruction tables of NEC's user's manual.
#[test]
fn the_ways_to_write_an_operand() {
    for (line, bytes) in [
        ("mov aw,$1234", &[0xB8, 0x34, 0x12][..]),
        ("MOV AL,'A'", &[0xB0, 0x41]),
        ("mov aw,[ix + bw + 2]", &[0x8B, 0x40, 0x02]),
        ("mov aw,[bw-2+ix]", &[0x8B, 0x40, 0xFE]),
        ("mov aw,[bw+$0002]", &[0x8B, 0x87, 0x02, 0x00]),
        ("mov aw,[bp]", &[0x8B, 0x46, 0x00]),
        ("mov aw,ds1:[iy]", &[0x26, 0x8B, 0x05]),
        (
            "add byte ps:[$1234],-1",
            &[0x2E, 0x80, 0x06, 0x34, 0x12, 0xFF],
        ),
        ("shl aw,1", &[0xD1, 0xE0]),
        ("shl aw,$01", &[0xC1, 0xE0, 0x01]),
        ("shl aw,4", &[0xC1, 0xE0, 0x04]),
        ("brk 3", &[0xCC]),
        ("brk $21", &[0xCD, 0x21]),
        ("rep movbkw", &[0xF3, 0xA5]),
        ("repe cmpbkb", &[0xF3, 0xA6]),
        ("rep ds1: movbkb", &[0xF3, 0x26, 0xA4]),
        ("ds1: movbkb", &[0x26, 0xA4]),
        ("start: ds1: movbkb", &[0x26, 0xA4]),
        ("buslock xch [bw],al", &[0xF0, 0x86, 0x07]),
        ("br far $F000:$1234", &[0xEA, 0x34, 0x12, 0x00, 0xF0]),
        ("call far [bw]", &[0xFF, 0x1F]),
        ("br short $20100", &[0xEB, 0xFE]),
        ("bnz $20102", &[0x75, 0x00]),
        ("br $18103", &[0xE9, 0x00, 0x80]),
        ("test1 byte [bw],7", &[0x0F, 0x18, 0x07, 0x07]),
        ("mov aw,(1+2)*3", &[0xB8, 0x09, 0x00]),
    ] {
        assert_eq!(
            asm(&format!(".org $20100\n{line}\n")).as_deref(),
            Ok(bytes),
            "{line}"
        );
    }
}

#[test]
fn a_symbol_defined_later_keeps_the_size_it_was_given() {
    let source = ".org $100\n mov aw,[bw+later]\n bz end\n mov al,later\nend: ret\nlater = 5\n";
    let want = [0x8B, 0x87, 0x05, 0x00, 0x74, 0x02, 0xB0, 0x05, 0xC3];
    assert_eq!(asm(source).unwrap(), want);
}

#[test]
fn mistakes_are_named() {
    for (line, part) in [
        ("mov al,256", "does not fit in a byte"),
        ("mov aw,$20100", "does not fit in a word"),
        ("bz $20300", "bytes away"),
        ("inc [bw]", "say the size"),
        ("mov aw,[bw+bp]", "two registers"),
        ("mov aw,al", "no such instruction form"),
        ("movsb", "unknown instruction"),
        ("mov aw,[bw", "] expected"),
    ] {
        let e = asm(&format!(".org $20100\n {line}\n")).unwrap_err();
        assert!(e.contains(part), "{line}: {e}");
    }
}
