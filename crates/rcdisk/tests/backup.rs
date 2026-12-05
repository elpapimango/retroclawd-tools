//! Backup RAM files. The Mega-CD bytes are what the real US BIOS wrote into retroclawd's backup file after its format prompt
//! (Lunar disc, COOL), 2026-12-04; the PC Engine's are the reference's save RAM at frame 1.

use rcdisk::backup::{self, Kind};

/// The 64 bytes at the end of the BIOS-formatted file, as observed.
const OBSERVED_MCD_HEADER: [u8; 64] = [
    0x5f, 0x5f, 0x5f, 0x5f, 0x5f, 0x5f, 0x5f, 0x5f, 0x5f, 0x5f, 0x5f, 0, 0, 0, 0, 0x40, 0, 0x7d, 0,
    0x7d, 0, 0x7d, 0, 0x7d, 0, 0, 0, 0, 0, 0, 0, 0, b'S', b'E', b'G', b'A', b'_', b'C', b'D', b'_',
    b'R', b'O', b'M', 0, 1, 0, 0, 0, b'R', b'A', b'M', b'_', b'C', b'A', b'R', b'T', b'R', b'I',
    b'D', b'G', b'E', b'_', b'_', b'_',
];

#[test]
fn a_new_mega_cd_file_equals_what_the_bios_wrote() {
    let b = backup::new(Kind::MegaCd);
    assert_eq!(b.len(), 8192);
    assert_eq!(&b[8192 - 64..], &OBSERVED_MCD_HEADER[..]);
    assert!(b[..8192 - 64].iter().all(|&x| x == 0));
    let i = backup::info(&b).unwrap();
    assert!(i.formatted);
    assert_eq!(i.kind, Kind::MegaCd);
    assert_eq!(i.free_blocks, Some(0x7D));
}

#[test]
fn a_new_pc_engine_file_is_hubm_with_the_ram_window() {
    let b = backup::new(Kind::PcEngine);
    assert_eq!(&b[..8], b"HUBM\x00\x88\x10\x80");
    let i = backup::info(&b).unwrap();
    assert!(i.formatted);
    assert_eq!(i.free_bytes, Some(0x8800 - 0x8010));
}

#[test]
fn an_all_zero_file_is_unformatted_and_junk_is_refused() {
    let i = backup::info(&vec![0u8; 8192]).unwrap();
    assert!(!i.formatted);
    assert_eq!(i.kind, Kind::MegaCd);
    assert!(backup::info(&[1, 2, 3, 4, 5, 6, 7, 8]).is_err());
}

#[test]
fn saved_data_is_counted_not_parsed() {
    let mut b = backup::new(Kind::PcEngine);
    b[0x10] = 0xAA;
    b[0x11] = 0xBB;
    assert_eq!(backup::info(&b).unwrap().data_bytes, 2);
}
