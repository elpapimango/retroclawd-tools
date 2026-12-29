//! The V30 sweep: what it writes assembles back to the same bytes, whatever they are.

use rcasm::{Cpu, DiskFiles, Options};
use rcdis::v30::{V30Options, disassemble};

fn assemble(source: &str) -> Vec<u8> {
    let opts = Options {
        cpu: Some(Cpu::V30),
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
    let mut seed = 1u32;
    let image: Vec<u8> = (0..30_000)
        .map(|_| {
            seed = seed.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
            (seed >> 24) as u8
        })
        .collect();
    // at the start of memory, over the end of a segment, and up to the last byte
    for (org, comments) in [(0, false), (0x4_F123, true), (0x10_0000 - 30_000, false)] {
        let d = disassemble(&image, &V30Options { org, comments }).unwrap();
        assert!(assemble(&d.source) == image, "at {org:05X}");
        assert!(d.instructions > 5000, "{}", d.instructions);
    }
    let past = V30Options {
        org: 0xF_FFFF,
        comments: false,
    };
    assert!(disassemble(&image, &past).is_err());
}

#[test]
fn branches_get_labels() {
    let image =
        assemble(".org $1FFF0\nagain: dec cw\n bnz again\n call $1FFF9\n nop\n ret\n br $20100\n");
    let d = disassemble(
        &image,
        &V30Options {
            org: 0x1_FFF0,
            comments: false,
        },
    )
    .unwrap();
    for want in [
        "L_1FFF0:\n        dec cw\n        bnz L_1FFF0",
        "call $1FFF9",
        "br $20100",
    ] {
        assert!(d.source.contains(want), "{want}\n{}", d.source);
    }
    assert_eq!(assemble(&d.source), image);
}
