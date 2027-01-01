//! The Game Boy cartridge targets.
use std::path::Path;

fn link(machine: &str, asm: &str, output: &str) -> Result<rcld::Build, String> {
    let dir = std::env::temp_dir().join(format!("rcld-{}-{output}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("main.asm"), asm).map_err(|e| e.to_string())?;
    let toml = format!(
        "machine = \"{machine}\"\nname = \"My game\"\nentry = \"start\"\n[[input]]\nasm = \"main.asm\"\n"
    );
    let build = rcld::build(&rcld::layout::parse(&toml)?, &dir, Path::new(output), &[]);
    let _ = std::fs::remove_dir_all(&dir);
    build
}

#[test]
fn a_cartridge_gets_a_header_the_boot_rom_accepts() {
    let source = " .org $0040\n reti\n .org $0150\nstart: jr start\n .org $7FFF\n .byte 1\n";
    for (machine, output, color) in [("gameboy", "a.gb", 0), ("gameboy-color", "a.gbc", 0x80)] {
        let rom = link(machine, source, output).unwrap().bytes;
        assert_eq!(rom.len(), 0x8000);
        assert_eq!((rom[0x40], rom[0x150], rom[0x7FFF]), (0xD9, 0x18, 1));
        assert_eq!(rom[0x100..0x104], [0x00, 0xC3, 0x50, 0x01]);
        assert_eq!(&rom[0x134..0x13C], b"MY GAME\0");
        assert_eq!(rom[0x143], color);
        let info = rcrom::gb::info(&rom);
        assert!(info.notes.is_empty(), "{:?}", info.notes);
    }
}

#[test]
fn a_program_with_its_own_header_keeps_it_and_one_that_is_too_long_is_refused() {
    let own = link("gameboy", " .org $0100\nstart: jp start\n", "b.gb").unwrap();
    assert_eq!(own.bytes[0x100..0x105], [0xC3, 0x00, 0x01, 0, 0]);
    assert!(own.notes.iter().any(|n| n.contains("own header")));
    assert!(
        link(
            "gameboy",
            " .org $0150\nstart: ret\n .org $8000\n nop\n",
            "c.gb"
        )
        .is_err()
    );
    assert!(link("gameboy", " .org $0150\nstart: ret\n", "d.gbc").is_err());
}
