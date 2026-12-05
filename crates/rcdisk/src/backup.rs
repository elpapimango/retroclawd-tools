//! Console backup RAM files: the Mega-CD's internal RAM and the PC Engine's backup RAM.
//!
//! Layouts are `[O]`: what the real Mega-CD BIOS (US, Lunar disc, answering COOL to its format prompt) and the PC Engine's reference
//! left in the files retroclawd saves, 2026-12-04. Entries (saved games) are not parsed: no file with an entry has been observed yet,
//! and the byte layout of one is not guessed.
//!
//! Mega-CD (8 KiB, byte for byte as the host saves it): the last 64 bytes are a header, everything before is zero when the RAM is
//! empty:
//!
//! ```text
//! +00  5F x11, 00 00 00 00, 40          sixteen bytes
//! +10  00 7D 00 7D 00 7D 00 7D, 00 x8   the word 007D four times        [H?] free blocks: 125 = 128 blocks of 64 bytes - 3
//! +20  "SEGA_CD_ROM", 00 01 00 00 00
//! +30  "RAM_CARTRIDGE___"
//! ```
//!
//! PC Engine (2 KiB): `HUBM`, the end of the RAM as a little-endian address in the window the System Card maps it to (`$8800`), the first
//! free byte (`$8010`), then zeros.

pub const MCD_SIZE: usize = 8192;
pub const PCE_SIZE: usize = 2048;
const MCD_HEADER: usize = 0x40;
const MCD_NAME: &[u8; 16] = b"RAM_CARTRIDGE___";
const MCD_ID: &[u8; 11] = b"SEGA_CD_ROM";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    MegaCd,
    PcEngine,
}

impl Kind {
    /// # Errors
    /// The name is neither `mcd` nor `pce`.
    pub fn parse(s: &str) -> Result<Kind, String> {
        match s {
            "mcd" | "megacd" | "segacd" => Ok(Kind::MegaCd),
            "pce" | "pcengine" => Ok(Kind::PcEngine),
            _ => Err(format!("unknown backup RAM kind `{s}` (mcd or pce)")),
        }
    }
}

/// An empty, formatted backup RAM.
#[must_use]
pub fn new(kind: Kind) -> Vec<u8> {
    match kind {
        Kind::MegaCd => {
            let mut b = vec![0u8; MCD_SIZE];
            let h = &mut b[MCD_SIZE - MCD_HEADER..];
            h[..11].fill(0x5F);
            h[15] = 0x40;
            for i in 0..4 {
                h[0x10 + 2 * i + 1] = 0x7D;
            }
            h[0x20..0x2B].copy_from_slice(MCD_ID);
            h[0x2C] = 1;
            h[0x30..0x40].copy_from_slice(MCD_NAME);
            b
        }
        Kind::PcEngine => {
            let mut b = vec![0u8; PCE_SIZE];
            b[..8].copy_from_slice(&[b'H', b'U', b'B', b'M', 0x00, 0x88, 0x10, 0x80]);
            b
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub kind: Kind,
    pub size: usize,
    /// The header names this a formatted backup RAM.
    pub formatted: bool,
    /// Bytes outside the header and not zero: the saved games' data (not parsed).
    pub data_bytes: usize,
    /// Mega-CD: the word the header holds four times ([H?] free blocks).
    pub free_blocks: Option<u16>,
    /// PC Engine: bytes between the first free byte and the end of the RAM.
    pub free_bytes: Option<usize>,
}

/// Recognises a file by its content.
///
/// # Errors
/// The file is neither a Mega-CD nor a PC Engine backup RAM (formatted or empty).
pub fn info(b: &[u8]) -> Result<Info, String> {
    if b.len() >= 8 && &b[..4] == b"HUBM" {
        let end = usize::from(u16::from_le_bytes([b[4], b[5]]));
        let free = usize::from(u16::from_le_bytes([b[6], b[7]]));
        let base = 0x8000usize;
        let ok =
            b.len() == PCE_SIZE && end == base + b.len() && (base + 0x10..=end).contains(&free);
        return Ok(Info {
            kind: Kind::PcEngine,
            size: b.len(),
            formatted: ok,
            data_bytes: b[8..].iter().filter(|&&x| x != 0).count(),
            free_bytes: ok.then(|| end - free),
            free_blocks: None,
        });
    }
    if b.len() >= MCD_HEADER && b.len().is_power_of_two() {
        let h = &b[b.len() - MCD_HEADER..];
        if &h[0x30..0x40] == MCD_NAME && &h[0x20..0x2B] == MCD_ID {
            let words: Vec<u16> = (0..4)
                .map(|i| u16::from_be_bytes([h[0x10 + 2 * i], h[0x11 + 2 * i]]))
                .collect();
            let ok = h[..11].iter().all(|&x| x == 0x5F);
            return Ok(Info {
                kind: Kind::MegaCd,
                size: b.len(),
                formatted: ok,
                data_bytes: b[..b.len() - MCD_HEADER]
                    .iter()
                    .filter(|&&x| x != 0)
                    .count(),
                free_blocks: Some(words[0]),
                free_bytes: None,
            });
        }
    }
    if !b.is_empty() && b.iter().all(|&x| x == 0) && (b.len() == MCD_SIZE || b.len() == PCE_SIZE) {
        return Ok(Info {
            kind: if b.len() == MCD_SIZE {
                Kind::MegaCd
            } else {
                Kind::PcEngine
            },
            size: b.len(),
            formatted: false,
            data_bytes: 0,
            free_blocks: None,
            free_bytes: None,
        });
    }
    Err("not a Mega-CD or PC Engine backup RAM file".to_string())
}
