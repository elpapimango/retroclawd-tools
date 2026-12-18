//! Amiga `.adz`: an `.adf` packed with gzip (the form disk collections ship, about a third of the size). The packing is
//! deterministic (no file name, time stamp zero), so the same disk always gives the same bytes. A disk is any 880 KB
//! (double density) or 1760 KB (high density) dump: packing does not look inside, so a game disk with its own boot block
//! packs too.

use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::io::{Read, Write};

/// The sizes of an unpacked disk: 80 cylinders, 2 sides, 11 or 22 sectors of 512 bytes.
pub const DISK_SIZES: [usize; 2] = [901_120, 1_802_240];

/// Whether the bytes start with the gzip signature.
pub fn is_gzip(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x1F, 0x8B])
}

/// The disk inside an `.adz`. Never reads past the largest disk, so a hostile file cannot grow without end.
pub fn unpack(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let limit = DISK_SIZES[1] as u64;
    let mut out = Vec::new();
    GzDecoder::new(bytes)
        .take(limit + 1)
        .read_to_end(&mut out)
        .map_err(|e| format!("the .adz does not unpack: {e}"))?;
    if !DISK_SIZES.contains(&out.len()) {
        return Err(format!(
            "the .adz unpacks to {} bytes{}, not a disk of {} or {} bytes",
            out.len().min(DISK_SIZES[1]),
            if out.len() as u64 > limit {
                " or more"
            } else {
                ""
            },
            DISK_SIZES[0],
            DISK_SIZES[1]
        ));
    }
    Ok(out)
}

/// The bytes of an `.adf`, unpacked first if they are an `.adz`.
pub fn unpack_if_packed(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if is_gzip(bytes) {
        unpack(bytes)
    } else {
        Ok(bytes.to_vec())
    }
}

/// An `.adf` as an `.adz`.
pub fn pack(adf: &[u8]) -> Result<Vec<u8>, String> {
    if !DISK_SIZES.contains(&adf.len()) {
        return Err(format!(
            "a disk image of {} bytes is not an .adf (it is {} or {} bytes)",
            adf.len(),
            DISK_SIZES[0],
            DISK_SIZES[1]
        ));
    }
    let mut enc = GzEncoder::new(Vec::new(), Compression::best());
    enc.write_all(adf).map_err(|e| e.to_string())?;
    enc.finish().map_err(|e| e.to_string())
}
