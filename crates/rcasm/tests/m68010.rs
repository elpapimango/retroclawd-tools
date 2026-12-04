//! The 68010 to 68040 back end: which processor an instruction needs, and the encodings. The decoder that checks every
//! instruction is `rc-m68k`'s disassembler for the model.

use m68k::Model;
use rcasm::Files;
use rcasm::m68k::{M68kOptions, assemble_m68k_for};
use std::path::Path;

struct NoFiles;

impl Files for NoFiles {
    fn read(&self, path: &Path) -> Result<Vec<u8>, String> {
        Err(format!("no file {}", path.display()))
    }
}

fn asm(model: Model, src: &str) -> Result<Vec<u8>, String> {
    assemble_m68k_for(model, "t.s", src, &M68kOptions::default(), &NoFiles)
        .map(|a| a.image())
        .map_err(|e| {
            e.iter()
                .map(|d| d.to_string())
                .collect::<Vec<_>>()
                .join("\n")
        })
}

fn words(model: Model, src: &str) -> Vec<u16> {
    let b = asm(model, src).unwrap_or_else(|e| panic!("{src}: {e}"));
    b.chunks(2)
        .map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)]))
        .collect()
}

#[test]
fn the_68000_assembler_is_unchanged_for_the_68000_and_68008() {
    for m in [Model::M68000, Model::M68008] {
        assert_eq!(words(m, "    move.w d1,d0\n"), [0x3001]);
    }
}

#[test]
fn movec_moves_rtd_and_bkpt_are_68010_instructions() {
    let m = Model::M68010;
    assert_eq!(words(m, "    movec d0,vbr\n"), [0x4E7B, 0x0801]);
    assert_eq!(words(m, "    movec vbr,d1\n"), [0x4E7A, 0x1801]);
    assert_eq!(words(m, "    movec a0,usp\n"), [0x4E7B, 0x8800]);
    assert_eq!(words(m, "    movec sfc,d7\n"), [0x4E7A, 0x7000]);
    assert_eq!(words(m, "    moves.l d0,(a0)\n"), [0x0E90, 0x0800]);
    assert_eq!(words(m, "    moves.w (a0),d1\n"), [0x0E50, 0x1000]);
    assert_eq!(words(m, "    moves.b a2,(a1)+\n"), [0x0E19, 0xA800]);
    assert_eq!(words(m, "    rtd #8\n"), [0x4E74, 0x0008]);
    assert_eq!(words(m, "    bkpt #3\n"), [0x484B]);
    assert_eq!(words(m, "    move ccr,d0\n"), [0x42C0]);
    for src in [
        "    movec d0,vbr\n",
        "    moves.l d0,(a0)\n",
        "    rtd #8\n",
        "    bkpt #3\n",
        "    move ccr,d0\n",
    ] {
        for m in [Model::M68000, Model::M68008] {
            let e = asm(m, src).expect_err(src);
            assert!(e.contains("68010"), "{src}: {e}");
        }
    }
}

#[test]
fn control_registers_belong_to_their_models() {
    // CAAR is a 68020/030 register: not on the 68010 or the 68040; the 68040's TC is not on the 68030
    assert!(asm(Model::M68010, "    movec d0,cacr\n").is_err());
    assert_eq!(
        words(Model::M68020, "    movec d0,cacr\n"),
        [0x4E7B, 0x0002]
    );
    assert_eq!(
        words(Model::M68030, "    movec d0,caar\n"),
        [0x4E7B, 0x0802]
    );
    assert!(asm(Model::M68040, "    movec d0,caar\n").is_err());
    assert_eq!(words(Model::M68040, "    movec d0,urp\n"), [0x4E7B, 0x0806]);
    assert!(asm(Model::M68030, "    movec d0,urp\n").is_err());
    assert!(asm(Model::M68020, "    movec d0,bogus\n").is_err());
}
