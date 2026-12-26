//! The Atari 2600, 5200, 7800 and Lynx layouts: where the bytes and the vectors end up.
use std::path::PathBuf;

fn build(name: &str, layout: &str, source: &str) -> Result<Vec<u8>, String> {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("rcld-atari-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.asm"), source).unwrap();
    std::fs::write(
        dir.join("rcld.toml"),
        format!("{layout}\n[[input]]\nasm = [\"main.asm\"]\n"),
    )
    .unwrap();
    let ext = name.split('-').next().unwrap();
    let out = dir.join(format!("out.{ext}"));
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_rcld"))
        .arg("build")
        .arg(dir.join("rcld.toml"))
        .arg("-o")
        .arg(&out)
        .output()
        .unwrap();
    let bytes = if result.status.success() {
        Ok(std::fs::read(&out).unwrap())
    } else {
        Err(String::from_utf8_lossy(&result.stderr).into_owned())
    };
    let _ = std::fs::remove_dir_all(dir);
    bytes
}

#[test]
fn a_2600_cartridge_is_the_smallest_that_holds_it_with_a_reset_vector() {
    let layout = "machine = \"atari-2600\"\nentry = \"start\"\n";
    let rom = build("a26-small", layout, ".org $F800\nstart: jmp start\n").unwrap();
    assert_eq!(rom.len(), 2048);
    assert_eq!(&rom[..3], &[0x4C, 0x00, 0xF8]);
    assert_eq!(&rom[2044..2046], &[0x00, 0xF8]);
    let rom = build("a26-large", layout, ".org $F000\nstart: jmp start\n").unwrap();
    assert_eq!(rom.len(), 4096);
    let error = build("a26-low", layout, ".org $2000\nstart: jmp start\n").unwrap_err();
    assert!(error.contains("4096 bytes"), "{error}");
}

#[test]
fn a_5200_cartridge_has_its_start_address_at_the_end() {
    let layout = "machine = \"atari-5200\"\nentry = \"start\"\n";
    let rom = build("a52-a", layout, ".org $4000\nstart: jmp start\n").unwrap();
    assert_eq!(rom.len(), 0x8000);
    assert_eq!(&rom[0x7FFD..], &[0xFF, 0x00, 0x40]);
}

#[test]
fn a_7800_cartridge_has_a_header_and_a_reset_vector() {
    let layout = "machine = \"atari-7800\"\nentry = \"start\"\n\n[options]\nregion = \"pal\"\n";
    let rom = build("a78-a", layout, ".org $C000\nstart: jmp start\n").unwrap();
    assert_eq!(rom.len(), 128 + 0x4000);
    assert!(rcrom::atari::is_a78(&rom));
    assert_eq!(rom[57], 1);
    assert_eq!(&rom[128 + 0x3FFC..128 + 0x3FFE], &[0x00, 0xC0]);
}

#[test]
fn a_lynx_program_has_the_bs93_header() {
    let layout = "machine = \"atari-lynx\"\nentry = \"start\"\n";
    let program = build("o-a", layout, ".org $0200\nstart: bra start\n").unwrap();
    assert_eq!(
        program,
        [
            0x80, 0x08, 0x02, 0x00, 0x00, 0x0C, b'B', b'S', b'9', b'3', 0x80, 0xFE
        ]
    );
    let error = build("o-b", layout, ".org $0200\n.byte 0\nstart: bra start\n").unwrap_err();
    assert!(error.contains("first byte"), "{error}");
}
