//! The PET program and the ColecoVision and MSX cartridge targets.
use std::path::Path;

fn link(machine: &str, asm: &str, output: &str) -> Result<Vec<u8>, String> {
    let dir = std::env::temp_dir().join(format!("rcld-{}-{output}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("main.asm"), asm).map_err(|e| e.to_string())?;
    let toml =
        format!("machine = \"{machine}\"\nentry = \"start\"\n[[input]]\nasm = \"main.asm\"\n");
    let build = rcld::build(&rcld::layout::parse(&toml)?, &dir, Path::new(output), &[]);
    let _ = std::fs::remove_dir_all(&dir);
    build.map(|b| b.bytes)
}

#[test]
fn a_pet_program_starts_behind_a_basic_line() {
    let prg = link("pet", "* = $040D\nstart: rts\n", "a.prg").unwrap();
    assert_eq!(prg[..2], [0x01, 0x04]);
    assert_eq!(&prg[6..12], b"\x9E1037\0"); // SYS 1037
    assert_eq!(prg[2 + 0x0C], 0x60);
}

#[test]
fn a_colecovision_cartridge_starts_at_once_and_returns_from_its_vectors() {
    let rom = link("colecovision", " .org $8024\nstart: jr start\n", "a.col").unwrap();
    assert_eq!(rom.len(), 0x4000);
    assert_eq!(rom[..2], [0x55, 0xAA]);
    assert_eq!(rom[0x0A..0x0C], [0x24, 0x80]);
    assert_eq!((rom[0x0C], rom[0x1E]), (0xC9, 0xC9));
    assert_eq!(rom[0x21..0x23], [0xED, 0x45]);
}

#[test]
fn an_msx_cartridge_has_its_header_and_its_size() {
    let rom = link(
        "msx",
        " .org $4010\nstart: ret\n .org $9000\n nop\n",
        "a.rom",
    )
    .unwrap();
    assert_eq!(rom.len(), 0x8000);
    assert_eq!(rom[..5], [b'A', b'B', 0x10, 0x40, 0]);
    assert!(link("msx", " .org $4008\nstart: ret\n", "b.rom").is_err());
    assert!(
        link(
            "msx",
            " .org $4010\nstart: ret\n .org $C000\n nop\n",
            "c.rom"
        )
        .is_err()
    );
}
