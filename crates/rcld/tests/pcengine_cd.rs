//! The PC Engine CD target: a data track the System Card boots. The unit tests use a made-up "System Card" (a file that ends with
//! the notice and text the real ones end with, in form only); `boots_in_the_emulator` runs the real thing when told where it is:
//!
//! ```text
//! RETROCLAWD_BIN=.../rcd RC_SYSCARD=.../syscard3.pce cargo test -p rcld --test pcengine_cd
//! ```

use rcld::layout;
use rcld::pcengine_cd::card_tail;
use std::path::{Path, PathBuf};

const NOTICE_LEN: usize = 1237;
const TEXT: &[u8] =
    b"PC Engine CD-ROM SYSTEM\0Copyright (test card text, padding to 74 bytes)......";

fn fake_card() -> Vec<u8> {
    let mut rom = vec![0xFFu8; 0x4000];
    let mut notice = vec![0x41u8; NOTICE_LEN];
    notice[0] = 0x82;
    notice[1] = 0xB1;
    let mut text = TEXT.to_vec();
    text.resize(74, 0);
    rom.extend(notice);
    rom.extend(text);
    rom
}

struct Project(PathBuf);

impl Project {
    fn new(tag: &str) -> Project {
        let dir = std::env::temp_dir().join(format!("rcld-pcecd-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Project(dir)
    }
    fn file(&self, name: &str, bytes: impl AsRef<[u8]>) -> &Project {
        std::fs::write(self.0.join(name), bytes).unwrap();
        self
    }
    fn path(&self) -> &Path {
        &self.0
    }
    fn build(&self, layout_text: &str) -> Result<rcld::Build, String> {
        let layout = layout::parse(layout_text)?;
        rcld::build(&layout, &self.0, &self.0.join("out.iso"), &[])
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const LAYOUT: &str = r#"
machine = "pcengine-cd"
entry = "start"
[options]
system_card = "card.pce"
[[input]]
asm = ["main.asm"]
"#;

const MAIN: &str = "    .org $4000\nstart:\n    sei\nloop:\n    bra loop\n";

#[test]
fn the_disc_carries_the_cards_text_and_the_ipl_fields() {
    let p = Project::new("fields");
    p.file("card.pce", fake_card()).file("main.asm", MAIN);
    let b = p.build(LAYOUT).unwrap();
    assert_eq!(b.bytes.len(), 3 * 2048);
    let card = fake_card();
    let (notice, text) = card_tail(&card).unwrap();
    assert_eq!(&b.bytes[..NOTICE_LEN], notice);
    assert!(b.bytes[NOTICE_LEN..2048].iter().all(|&x| x == 0));
    let ipl = &b.bytes[2048..4096];
    assert_eq!(&ipl[0..4], &[0, 0, 2, 1], "first record 2, one record");
    assert_eq!(
        &ipl[4..8],
        &[0x00, 0x40, 0x00, 0x40],
        "load and execute $4000, little endian"
    );
    assert_eq!(&ipl[8..13], &[0, 1, 2, 3, 4], "banks $80-$84");
    assert_eq!(&ipl[0x20..0x20 + 74], text);
    assert_eq!(b.bytes[4096], 0x78, "SEI is the first program byte");
}

#[test]
fn the_entry_label_sets_the_execute_address() {
    let p = Project::new("entry");
    p.file("card.pce", fake_card()).file(
        "main.asm",
        "    .org $4000\n    nop\nstart:\n    sei\n    bra start\n",
    );
    let b = p.build(LAYOUT).unwrap();
    assert_eq!(&b.bytes[2048 + 6..2048 + 8], &[0x01, 0x40]);
}

#[test]
fn a_program_of_several_records_is_counted() {
    let p = Project::new("records");
    p.file("card.pce", fake_card()).file(
        "main.asm",
        "    .org $4000\nstart:\n    sei\n    bra start\n    .ds 5000\n",
    );
    let b = p.build(LAYOUT).unwrap();
    assert_eq!(b.bytes[2048 + 3], 3);
    assert_eq!(b.bytes.len(), 5 * 2048);
}

#[test]
fn without_a_system_card_the_error_says_why() {
    let p = Project::new("nocard");
    p.file("main.asm", MAIN);
    let e = p
        .build(&LAYOUT.replace("system_card = \"card.pce\"", ""))
        .unwrap_err();
    assert!(e.contains("system_card"), "{e}");
}

#[test]
fn a_file_that_is_not_a_system_card_is_refused() {
    let p = Project::new("notcard");
    p.file("card.pce", vec![0u8; 0x8000]).file("main.asm", MAIN);
    let e = p.build(LAYOUT).unwrap_err();
    assert!(e.contains("System Card"), "{e}");
}

#[test]
fn code_outside_ram_is_refused() {
    let p = Project::new("range");
    p.file("card.pce", fake_card())
        .file("main.asm", "    .org $E000\nstart:\n    sei\n");
    let e = p.build(LAYOUT).unwrap_err();
    assert!(e.contains("$4000-$DFFF"), "{e}");
}

#[test]
fn only_iso_output_is_made() {
    let p = Project::new("ext");
    p.file("card.pce", fake_card()).file("main.asm", MAIN);
    let layout = layout::parse(LAYOUT).unwrap();
    let e = rcld::build(&layout, p.path(), &p.path().join("out.bin"), &[]).unwrap_err();
    assert!(e.contains(".iso"), "{e}");
}

#[test]
fn boots_in_the_emulator() {
    let (Some(bin), Some(card)) = (
        std::env::var_os("RETROCLAWD_BIN"),
        std::env::var_os("RC_SYSCARD"),
    ) else {
        return;
    };
    let p = Project::new("emu");
    p.file("card.pce", std::fs::read(&card).unwrap())
        .file("main.asm", MAIN);
    let b = p.build(LAYOUT).unwrap();
    std::fs::write(p.path().join("out.iso"), &b.bytes).unwrap();
    let out = std::process::Command::new(bin)
        .args(["pcengine-cd", "--headless", "--rom-syscard"])
        .arg(&card)
        .arg("--disc")
        .arg(p.path().join("out.iso"))
        .args([
            "--frames",
            "520",
            "--at",
            "400:key_down=Joy1Run",
            "--at",
            "410:key_up=Joy1Run",
        ])
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    let pc = text
        .lines()
        .find_map(|l| {
            l.trim()
                .strip_prefix("PC")
                .map(|r| r.trim().trim_start_matches('=').trim().to_string())
        })
        .unwrap_or_else(|| panic!("no PC in the output: {text}"));
    let pc = u32::from_str_radix(pc.trim_start_matches("0x"), 16).unwrap();
    assert!(
        (0x4000..0x4004).contains(&pc),
        "the program did not run: PC = {pc:#X}"
    );
}
