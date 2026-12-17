//! The Master System and Game Gear cartridge targets.
use std::path::Path;

fn link(toml: &str, asm: &str, output: &str, dir: &str) -> Result<Vec<u8>, String> {
    let dir = std::env::temp_dir().join(format!("rcld-{}-{dir}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("main.asm"), asm).map_err(|e| e.to_string())?;
    let layout = rcld::layout::parse(toml)?;
    let build = rcld::build(&layout, &dir, Path::new(output), &[]);
    let _ = std::fs::remove_dir_all(&dir);
    build.map(|b| b.bytes)
}

const ASM: &str = "    .org $0100\nstart:\n    di\n    jr start\n";

#[test]
fn a_master_system_rom_has_a_jump_a_header_and_the_right_checksum() {
    let toml = "machine = \"sms\"\nentry = \"start\"\n[[input]]\nasm = \"main.asm\"\n";
    let rom = link(toml, ASM, "a.sms", "sms").unwrap();
    assert_eq!(rom.len(), 0x8000);
    assert_eq!(rom[..3], [0xC3, 0x00, 0x01]);
    assert_eq!(&rom[0x7FF0..0x7FF8], b"TMR SEGA");
    let sum = rom[..0x7FF0]
        .iter()
        .fold(0u16, |s, &b| s.wrapping_add(u16::from(b)));
    assert_eq!(u16::from_le_bytes([rom[0x7FFA], rom[0x7FFB]]), sum);
    assert_eq!(rom[0x7FFF], 0x4C);
}

#[test]
fn a_game_gear_rom_says_so_and_takes_a_region() {
    let toml = "machine = \"gg\"\nentry = \"start\"\n[[input]]\nasm = \"main.asm\"\n\
                [options]\nregion = \"japan\"\nversion = 2\n";
    let rom = link(toml, ASM, "a.gg", "gg").unwrap();
    assert_eq!(rom[0x7FFE], 0x02);
    assert_eq!(rom[0x7FFF], 0x5C);
}

#[test]
fn code_behind_the_header_makes_48k_and_code_over_it_is_refused() {
    let toml = "machine = \"sms\"\n[[input]]\nasm = \"main.asm\"\n";
    let rom = link(
        toml,
        "    .org 0\n    ret\n    .org $8000\n    ret\n",
        "a.sms",
        "48k",
    )
    .unwrap();
    assert_eq!(rom.len(), 0xC000);
    assert!(link(toml, "    .org $7FF0\n    ret\n", "a.sms", "over").is_err());
    assert!(link(toml, "    .org $C000\n    ret\n", "a.sms", "ram").is_err());
}
