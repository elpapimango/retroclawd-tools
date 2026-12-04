use rcrom::{md, pce};

fn md_rom(len: usize) -> Vec<u8> {
    let mut r = vec![0u8; len];
    for (i, b) in r.iter_mut().enumerate().skip(0x200) {
        *b = (i * 7 + 3) as u8;
    }
    r[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
    r[0x120..0x130].copy_from_slice(b"TEST CART       ");
    r[0x1A0..0x1A4].copy_from_slice(&0u32.to_be_bytes());
    r[0x1A4..0x1A8].copy_from_slice(&((len - 1) as u32).to_be_bytes());
    r
}

#[test]
fn checksum_is_the_word_sum_from_0x200() {
    let rom = md_rom(0x8000);
    let mut sum = 0u16;
    for w in rom[0x200..].chunks(2) {
        sum = sum.wrapping_add(u16::from_be_bytes([w[0], w[1]]));
    }
    assert_eq!(md::checksum(&rom), sum);
}

#[test]
fn fix_writes_the_checksum_and_info_reports_ok() {
    let mut rom = md_rom(0x8000);
    let f = md::fix(&mut rom, false).unwrap();
    assert_eq!(f.old_checksum, 0);
    let i = md::info(&rom, false).unwrap();
    assert!(
        i.fields
            .iter()
            .any(|(k, v)| k == "checksum" && v.ends_with("ok)"))
    );
    assert!(
        i.fields
            .iter()
            .any(|(k, v)| k == "domestic title" && v == "TEST CART")
    );
}

#[test]
fn fix_can_set_the_rom_end() {
    let mut rom = md_rom(0x8000);
    rom[0x1A4..0x1A8].copy_from_slice(&0x3FFFu32.to_be_bytes());
    md::fix(&mut rom, true).unwrap();
    assert_eq!(&rom[0x1A4..0x1A8], &0x7FFFu32.to_be_bytes());
}

#[test]
fn smd_round_trip() {
    let rom = md_rom(0x8000);
    let smd = md::interleave(&rom);
    assert!(md::is_smd(&smd));
    assert_eq!(smd.len(), 512 + 0x8000);
    assert_eq!(md::deinterleave(&smd).unwrap(), rom);
    assert_eq!(rcrom::detect(&smd, "smd"), Some("md-smd"));
    assert_eq!(rcrom::detect(&rom, "bin"), Some("md"));
}

#[test]
fn smd_odd_bytes_come_first_in_each_block() {
    let mut rom = vec![0u8; 0x4000];
    rom[0] = 0xAA; // even byte
    rom[1] = 0xBB; // odd byte
    let smd = md::interleave(&rom);
    assert_eq!(smd[512], 0xBB);
    assert_eq!(smd[512 + 0x2000], 0xAA);
}

#[test]
fn pce_copier_header_detected_and_stripped() {
    let mut rom = vec![0u8; 0x20000];
    rom[0x1FFE] = 0x00;
    rom[0x1FFF] = 0xE0; // reset vector $E000
    let mut file = vec![0xFFu8; 512];
    file.extend(&rom);
    assert!(pce::has_copier_header(&file));
    assert_eq!(pce::strip(&file), &rom[..]);
    assert!(!pce::has_copier_header(&rom));
    assert_eq!(pce::reset_vector(&rom), Some(0xE000));
    let i = pce::info(&file);
    assert!(i.fields.iter().any(|(k, _)| k == "copier header"));
}
