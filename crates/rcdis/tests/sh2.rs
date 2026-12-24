//! The SH-2 sweep: what it writes assembles back to the same bytes, and constants are data.

use rcasm::{Cpu, DiskFiles, Options};
use rcdis::sh2::{Sh2Options, disassemble};

fn assemble(source: &str) -> Vec<u8> {
    let opts = Options {
        cpu: Some(Cpu::Sh2),
        ..Options::default()
    };
    let a = rcasm::assemble("t", source, &opts, &DiskFiles).unwrap_or_else(|e| {
        panic!(
            "{}",
            e.iter()
                .map(|d| d.to_string())
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    a.segments.into_iter().flat_map(|s| s.bytes).collect()
}

#[test]
fn any_bytes_come_back() {
    // every opcode in steps, at an odd length, on and off a longword
    let mut image: Vec<u8> = (0..0x10000u32)
        .step_by(23)
        .flat_map(|op| (op as u16).to_be_bytes())
        .collect();
    image.push(0x5A);
    for org in [0x0600_0000, 0x0200_0802] {
        for comments in [false, true] {
            let d = disassemble(&image, &Sh2Options { org, comments }).unwrap();
            assert!(assemble(&d.source) == image, "at {org:08X}");
            assert!(d.instructions > 1000, "{}", d.instructions);
        }
    }
}

#[test]
fn constants_and_branch_targets_get_labels() {
    let source = ".org $06001000\nstart: mov.l big,r1\n mov.w small,r2\n mova table,r0\nagain: bt again\n rts\n nop\n .align 4\nbig: .long $20004020\ntable: .long 0\nsmall: .word $1234\n";
    let image = assemble(source);
    let d = disassemble(
        &image,
        &Sh2Options {
            org: 0x0600_1000,
            comments: false,
        },
    )
    .unwrap();
    for want in [
        "mov.l @(L_0600100C,pc),r1",
        "L_0600100C:\n        .long $20004020",
        "mov.w @(L_06001014,pc),r2",
        "L_06001014:\n        .word $1234",
        "mova @(L_06001010,pc),r0",
        "L_06001006:\n        bt L_06001006",
    ] {
        assert!(d.source.contains(want), "{want}\n{}", d.source);
    }
    assert_eq!(assemble(&d.source), image);
    assert!(
        disassemble(
            &image,
            &Sh2Options {
                org: 1,
                comments: false
            }
        )
        .is_err()
    );
}
