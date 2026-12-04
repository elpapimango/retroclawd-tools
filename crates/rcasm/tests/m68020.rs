//! The 68020 to 68040 assembler against the core's disassembler: every word the disassembler knows must assemble
//! back to the same bytes.

use m68k::Model;
use rcasm::Files;
use rcasm::m68k::{M68kOptions, assemble_m68k_for};
use std::collections::BTreeMap;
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
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect()
}

/// The addresses are kept below 2^24: the assembler's branch arithmetic wraps there.
const ORG: u32 = 0x2000;

fn sweep(
    model: Model,
    ops: impl Iterator<Item = u16>,
    seeds: u32,
) -> BTreeMap<String, Vec<String>> {
    sweep_counted(model, ops, seeds).0
}

/// The failures, and how many instructions the disassembler knew.
fn sweep_counted(
    model: Model,
    ops: impl Iterator<Item = u16>,
    seeds: u32,
) -> (BTreeMap<String, Vec<String>>, usize) {
    let mut known = 0;
    let mut state = 0x1234_5678_9ABC_DEF1u64 ^ u64::from(seeds);
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut bad: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for op in ops {
        for _ in 0..seeds {
            let mut bytes = op.to_be_bytes().to_vec();
            for _ in 0..6 {
                let w = next() as u16;
                // extension words that are mostly small, so displacements fit and index words look like index words
                bytes.extend(if next() % 3 == 0 { w } else { w & 0xFF7F }.to_be_bytes());
            }
            let (text, len) = m68k::disassemble::disassemble(&bytes, ORG, model);
            if text.starts_with("dc.") {
                continue;
            }
            known += 1;
            let want = &bytes[..len];
            let src = format!("    .org ${ORG:x}\n    {text}\n");
            let mnemonic = text.split([' ', '.']).next().unwrap_or("").to_string();
            match asm(model, &src) {
                Ok(got) => {
                    // unused bits of the extension words do not survive: the same instruction must come back
                    let (again, again_len) = m68k::disassemble::disassemble(&got, ORG, model);
                    if again != text || again_len != got.len() {
                        bad.entry(mnemonic)
                            .or_default()
                            .push(format!("{text}  want {want:02x?} got {got:02x?} = {again}"));
                    }
                }
                // the disassembler also decodes combinations that are no instruction (`add d0,d(pc)`)
                Err(e)
                    if [
                        "combination of operands",
                        "cannot go to",
                        "movea is",
                        "movem takes",
                        "division by zero",
                        "undefined symbol \"a",
                    ]
                    .iter()
                    .any(|m| e.contains(m)) => {}

                Err(e) => bad
                    .entry(format!(
                        "{mnemonic}: {}",
                        e.split(':')
                            .next_back()
                            .unwrap_or("")
                            .trim()
                            .chars()
                            .take(40)
                            .collect::<String>()
                    ))
                    .or_default()
                    .push(format!("{text}  {e}")),
            }
        }
    }
    (bad, known)
}

fn report(bad: &BTreeMap<String, Vec<String>>) -> String {
    bad.iter()
        .map(|(m, v)| format!("{m}: {} (e.g. {})", v.len(), v[0]))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn what_the_68020_disassembler_prints_assembles_back() {
    let bad = sweep(Model::M68020, 0..=0xFFFFu16, 3);
    assert!(bad.is_empty(), "{}", report(&bad));
}

#[test]
fn the_68030_and_68040_integer_sets_assemble_back_too() {
    for model in [Model::M68030, Model::M68040] {
        let bad = sweep(model, 0..=0xFFFFu16, 2);
        assert!(
            bad.is_empty(),
            "{model:?}
{}",
            report(&bad)
        );
    }
}

#[test]
fn full_format_examples() {
    let m = Model::M68020;
    // ([bd,an,xn*4],od): word bd and od
    assert_eq!(
        words(
            m,
            "    move.l ([$10,a0,d1.w*4],$20),d0
"
        ),
        [0x2030, 0x1522, 0x0010, 0x0020]
    );
    // memory indirect, post-indexed, no outer displacement
    assert_eq!(
        words(
            m,
            "    move.l ([a0],d1.l),d0
"
        ),
        [0x2030, 0x1915]
    );
    // (an,xn) is the full format, 0(an,xn) the brief one
    assert_eq!(
        words(
            m,
            "    lea (a0,d1.l*2),a1
"
        ),
        [0x43F0, 0x1B10]
    );
    assert_eq!(
        words(
            m,
            "    lea 4(a0,d1.l*2),a1
"
        ),
        [0x43F0, 0x1A04]
    );
    assert_eq!(
        words(
            m,
            "    lea 0(a0,d1.w),a1
"
        ),
        [0x43F0, 0x1000]
    );
    // a long base displacement, and one that would fit but is marked long
    assert_eq!(
        words(
            m,
            "    lea ($12345678,a0),a1
"
        ),
        [0x43F0, 0x0170, 0x1234, 0x5678]
    );
    assert_eq!(
        words(
            m,
            "    lea ($10.l,a0),a1
"
        ),
        [0x43F0, 0x0170, 0x0000, 0x0010]
    );
    // suppressed base register and PC
    assert_eq!(
        words(
            m,
            "    lea ($1000,za0,d0.w),a1
"
        ),
        [0x43F0, 0x01A0, 0x1000]
    );
    // a model without the full format refuses it
    assert!(
        asm(
            Model::M68010,
            "    lea ($10,a0,d1.w),a1
"
        )
        .is_err()
    );
}

#[test]
fn the_68020_instructions() {
    let m = Model::M68020;
    assert_eq!(words(m, "    cas.l d1,d2,(a0)\n"), [0x0ED0, 0x0081]);
    assert_eq!(
        words(m, "    cas2.w d0:d1,d2:d3,(a0):(a1)\n"),
        [0x0CFC, 0x8080, 0x90C1]
    );
    assert_eq!(words(m, "    chk2.w (a0),d3\n"), [0x02D0, 0x3800]);
    assert_eq!(words(m, "    cmp2.l (a0),a3\n"), [0x04D0, 0xB000]);
    assert_eq!(words(m, "    pack d0,d1,#$30\n"), [0x8340, 0x0030]);
    assert_eq!(words(m, "    unpk -(a0),-(a1),#$3030\n"), [0x8388, 0x3030]);
    assert_eq!(words(m, "    bfextu (a0){4:8},d1\n"), [0xE9D0, 0x1108]);
    assert_eq!(words(m, "    bfins d1,(a0){d2:d3}\n"), [0xEFD0, 0x18A3]);
    assert_eq!(words(m, "    bfset d0{0:32}\n"), [0xEEC0, 0x0000]);
    assert_eq!(words(m, "    mulu.l (a0),d1\n"), [0x4C10, 0x1000]);
    assert_eq!(words(m, "    muls.l d0,d2:d1\n"), [0x4C00, 0x1C02]);
    assert_eq!(words(m, "    divu.l d0,d1\n"), [0x4C40, 0x1001]);
    assert_eq!(words(m, "    divu.l d0,d2:d1\n"), [0x4C40, 0x1402]);
    assert_eq!(words(m, "    divsl.l d0,d2:d1\n"), [0x4C40, 0x1802]);
    assert_eq!(words(m, "    extb.l d3\n"), [0x49C3]);
    assert_eq!(
        words(m, "    link.l a6,#-$10000\n"),
        [0x480E, 0xFFFF, 0x0000]
    );
    assert_eq!(words(m, "    chk.l (a0),d2\n"), [0x4510]);
    assert_eq!(words(m, "    trapne\n"), [0x56FC]);
    assert_eq!(words(m, "    trapeq.w #5\n"), [0x57FA, 0x0005]);
    assert_eq!(words(m, "    trapge.l #$10000\n"), [0x5CFB, 0x0001, 0x0000]);
    assert_eq!(
        words(m, "    .org $1000\nl:  bra.l l\n"),
        [0x60FF, 0xFFFF, 0xFFFE]
    );
    // not on the 68010
    for src in [
        "    cas.l d1,d2,(a0)\n",
        "    extb.l d3\n",
        "    bfset d0{0:32}\n",
        "    trapne\n",
    ] {
        assert!(asm(Model::M68010, src).is_err(), "{src}");
    }
}

#[test]
fn the_coprocessor_instructions_assemble_back() {
    for (model, minimum) in [
        (Model::M68020, 9000),
        (Model::M68030, 12000),
        (Model::M68040, 12000),
    ] {
        let (bad, known) = sweep_counted(model, 0xF000..=0xF7FF, 120);
        assert!(
            known >= minimum,
            "{model:?}: only {known} instructions were known"
        );
        assert!(
            bad.is_empty(),
            "{model:?}
{}",
            report(&bad)
        );
    }
}

#[test]
fn coprocessor_examples_from_the_manuals() {
    let f = Model::M68020;
    assert_eq!(words(f, "    fmove.x fp0,fp1\n"), [0xF200, 0x0080]);
    assert_eq!(words(f, "    fadd.x fp1,fp0\n"), [0xF200, 0x0422]);
    assert_eq!(
        words(
            f,
            "    fabs.x fp1
"
        ),
        [0xF200, 0x0498]
    );
    assert_eq!(words(f, "    fmove.s (a0),fp2\n"), [0xF210, 0x4500]);
    assert_eq!(words(f, "    fmove.d fp3,-(a7)\n"), [0xF227, 0x7580]);
    assert_eq!(words(f, "    fmovem.x fp0-fp3,-(a7)\n"), [0xF227, 0xE00F]);
    assert_eq!(words(f, "    fmovem.x (a7)+,fp0-fp3\n"), [0xF21F, 0xD0F0]);
    assert_eq!(words(f, "    fmove.l d0,fpcr\n"), [0xF200, 0x9000]);
    assert_eq!(words(f, "    fmovem.l fpcr/fpsr,-(a7)\n"), [0xF227, 0xB800]);
    assert_eq!(words(f, "    fmovecr #0,fp0\n"), [0xF200, 0x5C00]);
    assert_eq!(words(f, "    fsincos.x fp0,fp1:fp2\n"), [0xF200, 0x0131]);
    assert_eq!(words(f, "    fsave -(a7)\n"), [0xF327]);
    assert_eq!(words(f, "    .org $1000\nl:  fbeq.w l\n"), [0xF281, 0xFFFE]);
    assert_eq!(
        words(f, "    fmove.s #1.5,fp0\n"),
        [0xF23C, 0x4400, 0x3FC0, 0x0000]
    );
    assert_eq!(
        words(f, "    fmove.d #2.0,fp0\n"),
        [0xF23C, 0x5400, 0x4000, 0, 0, 0]
    );
    assert_eq!(
        words(f, "    fmove.x #1.0,fp0\n"),
        [0xF23C, 0x4800, 0x3FFF, 0, 0x8000, 0, 0, 0]
    );
    // the 68881 has no 68040 forms; the 68040 does
    assert!(asm(f, "    fsadd.x fp1,fp0\n").is_err());
    let d = Model::M68040;
    assert_eq!(words(d, "    fsadd.x fp1,fp0\n"), [0xF200, 0x0462]);
    assert_eq!(words(d, "    move16 (a0)+,(a1)+\n"), [0xF620, 0x9000]);
    assert_eq!(
        words(d, "    move16 (a2)+,$12345670\n"),
        [0xF602, 0x1234, 0x5670]
    );
    assert_eq!(words(d, "    cinva dc\n"), [0xF458]);
    assert_eq!(words(d, "    cpushl dc,(a0)\n"), [0xF468]);
    assert_eq!(words(d, "    pflusha\n"), [0xF518]);
    assert_eq!(words(d, "    ptestr (a1)\n"), [0xF569]);
    // the 68030 PMMU
    let p = Model::M68030;
    assert_eq!(words(p, "    pflusha\n"), [0xF000, 0x2400]);
    assert_eq!(words(p, "    pmove tc,(a0)\n"), [0xF010, 0x4200]);
    assert_eq!(words(p, "    pmove (a0),crp\n"), [0xF010, 0x4C00]);
    assert_eq!(words(p, "    ptestr #1,(a0),#7\n"), [0xF010, 0x9E11]);
    assert!(asm(d, "    pmove tc,(a0)\n").is_err());
}
