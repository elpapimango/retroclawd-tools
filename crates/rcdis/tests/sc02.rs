//! Every 65SC02 instruction the disassembler shows assembles back to the same bytes.
use rcasm::cmos::disassemble;
use rcasm::cpu::{Cpu, Site, encode};
use rcasm::expr::Scope;

/// Operands are numbers, so there are no symbols.
struct Nothing;
impl Scope for Nothing {
    fn symbol(&self, _: &str) -> Option<i64> {
        None
    }
    fn pc(&self) -> i64 {
        0x1000
    }
}

#[test]
fn every_opcode_round_trips() {
    let mut checked = 0;
    for opcode in 0..=255u8 {
        let bytes = [opcode, 0x44, 0x12];
        let (text, len) = disassemble(&bytes, 0x1000);
        if text == "???" {
            continue;
        }
        let (mnemonic, operand) = text.split_once(' ').unwrap_or((&text, ""));
        let site = Site {
            addr: 0x1000,
            scope: &Nothing,
            strict: true,
            illegal: false,
            force_wide: false,
            m16: false,
            x16: false,
            rec: None,
            probe: Default::default(),
        };
        let back = encode(Cpu::Sc02, mnemonic, operand, &site).expect(&text);
        assert_eq!(back.bytes, bytes[..len], "{opcode:02x} {text}");
        checked += 1;
    }
    // the 256 less the chip's 78 unused opcodes
    assert_eq!(checked, 178);
}
