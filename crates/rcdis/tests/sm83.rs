//! What rcdis writes for the SM83, rcasm turns back into the same bytes.
use rcasm::{Cpu, DiskFiles, assemble, flat_image};
use rcdis::{Options, disassemble};

fn round_trip(opts: &Options, bytes: &[u8]) -> String {
    let source = disassemble(bytes, opts).unwrap().source;
    let asm = assemble("t.asm", &source, &rcasm::Options::default(), &DiskFiles)
        .unwrap_or_else(|e| panic!("{}\n{source}", e[0]));
    assert!(flat_image(&asm, 0).unwrap().1 == bytes, "{source}");
    source
}

#[test]
fn noise_comes_back_linear_and_by_flow() {
    let mut x = 0x1234_5678_9ABC_DEF1u64;
    let bytes: Vec<u8> = (0..0xFF80)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect();
    let mut opts = Options::new(Cpu::Sm83, 0x0040);
    round_trip(&opts, &bytes);
    opts.entries = vec![0x0100, 0x4000, 0x8000];
    round_trip(&opts, &bytes);
}

#[test]
fn flow_follows_jumps_and_calls_and_names_registers() {
    let program = [
        0xCD, 0x08, 0x01, // 0100 call $0108
        0x20, 0xFB, // 0103 jr nz,$0100
        0xE9, // 0105 jp hl
        0x48, 0x49, // 0106 data
        0xF0, 0x44, // 0108 ldh a,($ff44)
        0xFE, 0x90, // 010A cp $90
        0xC0, // 010C ret nz
        0xD9, // 010D reti
        0xFF, // 010E data
    ];
    let mut opts = Options::new(Cpu::Sm83, 0x0100);
    opts.entries = vec![0x0100];
    opts.symbols.insert(0xFF44, "LY");
    let source = round_trip(&opts, &program);
    for line in [
        "call L_0108",
        "jr nz,L_0100",
        ".byte $48,$49",
        "ldh a,(LY)",
        "ret nz",
        ".byte $FF",
    ] {
        assert!(source.contains(line), "{line}\n{source}");
    }
}
