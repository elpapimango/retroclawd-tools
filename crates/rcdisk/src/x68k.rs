//! Sharp X68000 floppies: `.xdf` (the 1232 sectors of 1024 bytes one after another) and `.dim` (the same behind a 256-byte header)
//! with Human68k's FAT12 file system.
//!
//! The layout was read from 24 disks (2026-12-24): 23 have one reserved sector, two FATs of two sectors, 192 root
//! entries, one sector a cluster and media byte `$FE`, with little-endian FATs and directories as on MS-DOS. The boot sector gives
//! these numbers in one of two ways: Sharp's, big endian from offset `$12` (bytes a sector, sectors a cluster, FATs, reserved
//! sectors, root entries, sectors, media, sectors a FAT), or the PC's, little endian from offset 11. The 24th has a game's own
//! format without a file system. A name has up to 18 characters: ten more in bytes 12 to 21 of its entry. Names written here
//! are 8.3.

use crate::Disk;
use crate::st::{Layout, StDisk, le16};
use x68k::disk::{Floppy, XDF_SIZE};

/// The numbers of every disk that was looked at.
const STANDARD: Layout = Layout {
    sector: 1024,
    spc: 1,
    reserved: 1,
    fats: 2,
    root_entries: 192,
    total: 1232,
    spf: 2,
    media: 0xFE,
};

fn parse_layout(b: &[u8]) -> Result<Layout, String> {
    let be16 = |at: usize| usize::from(u16::from_be_bytes([b[at], b[at + 1]]));
    let layout = if be16(0x12) == STANDARD.sector {
        Layout {
            sector: STANDARD.sector,
            spc: b[0x14].into(),
            fats: b[0x15].into(),
            reserved: be16(0x16),
            root_entries: be16(0x18),
            total: be16(0x1A),
            media: b[0x1C],
            spf: b[0x1D].into(),
        }
    } else {
        Layout {
            sector: le16(b, 11),
            spc: b[13].into(),
            reserved: le16(b, 14),
            fats: b[16].into(),
            root_entries: le16(b, 17),
            total: le16(b, 19),
            media: b[21],
            spf: le16(b, 22),
        }
    };
    if layout.sector == STANDARD.sector && layout.plausible(b.len()) {
        Ok(layout)
    } else {
        Err("no Human68k file system on this disk (a game's own format?)".to_string())
    }
}

/// The sectors of an `.xdf` or a `.dim`.
fn sectors(format: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let floppy = if format == "dim" {
        Floppy::from_dim(bytes)
    } else {
        Floppy::from_xdf(bytes)
    };
    floppy.map(|f| f.to_xdf()).map_err(|e| e.to_string())
}

/// Opens an `.xdf` or a `.dim`. A changed `.dim` is written back as one, without the comment its header may have had.
pub fn open(format: &str, bytes: &[u8]) -> Result<Box<dyn Disk>, String> {
    let bytes = sectors(format, bytes)?;
    let layout = parse_layout(&bytes)?;
    let format = if format == "dim" { "dim" } else { "xdf" };
    Ok(Box::new(StDisk::human68k(bytes, layout, format)))
}

/// The sectors of a disk behind a `.dim` header.
pub(crate) fn packed(xdf: &[u8]) -> Vec<u8> {
    Floppy::from_xdf(xdf)
        .expect("a disk that was opened or created")
        .to_dim()
}

/// `.dim` to `.xdf` or back, sector for sector, whatever is on the disk.
pub fn repack(from: &str, to: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let bytes = sectors(from, bytes)?;
    Ok(if to == "dim" { packed(&bytes) } else { bytes })
}

/// A blank, formatted data disk.
pub fn create() -> Result<Box<dyn Disk>, String> {
    let mut b = vec![0u8; XDF_SIZE];
    // BRA.S over the numbers to a BRA.S to itself: the ROM starts such a sector, and it must not run into zeros
    b[..2].copy_from_slice(&[0x60, 0x1E]);
    b[0x20..0x22].copy_from_slice(&[0x60, 0xFE]);
    let mut put = |at: usize, v: usize| b[at..at + 2].copy_from_slice(&(v as u16).to_be_bytes());
    put(0x12, STANDARD.sector);
    put(0x16, STANDARD.reserved);
    put(0x18, STANDARD.root_entries);
    put(0x1A, STANDARD.total);
    b[0x14] = STANDARD.spc as u8;
    b[0x15] = STANDARD.fats as u8;
    b[0x1C] = STANDARD.media;
    b[0x1D] = STANDARD.spf as u8;
    let mut disk = StDisk::human68k(b, STANDARD, "xdf");
    disk.start_fat();
    Ok(Box::new(disk))
}
