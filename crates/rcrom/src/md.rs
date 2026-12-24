//! Mega Drive / Genesis ROMs.
//!
//! `[H]` The header is 256 bytes at `$100`: console name (16, starts with `SEGA`), copyright (16), domestic title (48), overseas
//! title (48), serial (14), checksum (2, big endian) at `$18E`, device support (16), ROM start and end (4 + 4), RAM start and end
//! (4 + 4), SRAM information at `$1B0`, region at `$1F0`. The checksum is the sum modulo 65536 of the big-endian words from
//! `$200` to the ROM end given in the header (the whole file when the header's end is outside it).
//!
//! `[H]` A Super Magic Drive `.smd` file has a 512-byte header (byte 8 `$AA`, byte 9 `$BB`, byte 1 `$03`) followed by 16 KiB blocks
//! in which the first 8 KiB holds the odd bytes and the second the even bytes of the 16 KiB of ROM.
use crate::{Info, text};

pub const HEADER: usize = 0x100;
pub const CHECKSUM_AT: usize = 0x18E;
pub const ROM_END_AT: usize = 0x1A4;
const BLOCK: usize = 16 * 1024;

/// A plain ROM carries `SEGA` at `$100`.
#[must_use]
pub fn has_header(b: &[u8]) -> bool {
    b.len() >= 0x200 && &b[HEADER..HEADER + 4] == b"SEGA"
        || b.len() >= 0x200 && &b[HEADER + 1..HEADER + 5] == b"SEGA"
}

/// An interleaved `.smd`: 512 bytes of header and whole 16 KiB blocks.
#[must_use]
pub fn is_smd(b: &[u8]) -> bool {
    b.len() > 512 && (b.len() - 512).is_multiple_of(BLOCK) && b[8] == 0xAA && b[9] == 0xBB
}

/// The ROM of an `.smd` file, de-interleaved.
///
/// # Errors
/// The file is not a whole number of blocks after its 512-byte header.
pub fn deinterleave(b: &[u8]) -> Result<Vec<u8>, String> {
    if b.len() < 512 || !(b.len() - 512).is_multiple_of(BLOCK) {
        return Err("an .smd file is a 512-byte header and whole 16 KiB blocks".to_string());
    }
    let mut out = Vec::with_capacity(b.len() - 512);
    for block in b[512..].chunks(BLOCK) {
        let (odd, even) = block.split_at(BLOCK / 2);
        for i in 0..BLOCK / 2 {
            out.push(even[i]);
            out.push(odd[i]);
        }
    }
    Ok(out)
}

/// A plain ROM as an `.smd` file (header: block count, `$03`, then `$AA $BB` at 8-9).
#[must_use]
pub fn interleave(rom: &[u8]) -> Vec<u8> {
    let blocks = rom.len().div_ceil(BLOCK);
    let mut out = vec![0u8; 512];
    out[0] = (blocks & 0xFF) as u8;
    out[1] = 3;
    out[8] = 0xAA;
    out[9] = 0xBB;
    for n in 0..blocks {
        let mut block = vec![0u8; BLOCK];
        let src = &rom[n * BLOCK..rom.len().min((n + 1) * BLOCK)];
        block[..src.len()].copy_from_slice(src);
        let mut odd = Vec::with_capacity(BLOCK / 2);
        let mut even = Vec::with_capacity(BLOCK / 2);
        for pair in block.chunks(2) {
            even.push(pair[0]);
            odd.push(pair[1]);
        }
        out.extend(odd);
        out.extend(even);
    }
    out
}

fn long(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// The checksum of `rom`: words from `$200` to the header's ROM end (or the end of the file).
#[must_use]
pub fn checksum(rom: &[u8]) -> u16 {
    // a file too short for a header declares no end
    let declared = if rom.len() < ROM_END_AT + 4 {
        0
    } else {
        long(rom, ROM_END_AT) as usize
    };
    let end = if declared >= 0x200 && declared < rom.len() {
        declared + 1
    } else {
        rom.len()
    };
    let mut sum: u16 = 0;
    let mut i = 0x200;
    while i + 1 < end {
        sum = sum.wrapping_add(u16::from_be_bytes([rom[i], rom[i + 1]]));
        i += 2;
    }
    if i < end {
        // an odd last byte counts as the high byte of a word
        sum = sum.wrapping_add(u16::from(rom[i]) << 8);
    }
    sum
}

/// The region letters of the header (`J`, `U`, `E`, or the hexadecimal digit of the newer scheme).
fn region(b: &[u8]) -> String {
    let r = text(&b[0x1F0..0x1F3]);
    if r.is_empty() {
        "(none)".to_string()
    } else {
        r
    }
}

/// # Errors
/// The image is too short to hold a header.
pub fn info(rom: &[u8], interleaved: bool) -> Result<Info, String> {
    if rom.len() < 0x200 {
        return Err("shorter than 512 bytes: no header".to_string());
    }
    let mut i = Info {
        kind: "Mega Drive ROM",
        ..Info::default()
    };
    if interleaved {
        i.notes
            .push("an interleaved .smd file, shown de-interleaved".to_string());
    }
    i.field("console", text(&rom[0x100..0x110]));
    i.field("copyright", text(&rom[0x110..0x120]));
    i.field("domestic title", text(&rom[0x120..0x150]));
    i.field("overseas title", text(&rom[0x150..0x180]));
    i.field("serial", text(&rom[0x180..0x18E]));
    i.field("devices", text(&rom[0x190..0x1A0]));
    i.field("region", region(rom));
    i.field("size", format!("{} bytes", rom.len()));
    let end = long(rom, ROM_END_AT);
    i.field(
        "ROM range",
        format!("${:06X}-${:06X}", long(rom, 0x1A0), end),
    );
    i.field(
        "RAM range",
        format!("${:06X}-${:06X}", long(rom, 0x1A8), long(rom, 0x1AC)),
    );
    if &rom[0x1B0..0x1B2] == b"RA" {
        i.field(
            "SRAM",
            format!(
                "${:06X}-${:06X} (type ${:02X})",
                long(rom, 0x1B4),
                long(rom, 0x1B8),
                rom[0x1B2]
            ),
        );
    }
    // the 32X's second header: version, source, destination, length, starts, vector tables
    if rom.get(0x3C0..0x3D0) == Some(b"MARS CHECK MODE ") && rom.len() >= 0x3F0 {
        let at = |i: usize| long(rom, 0x3D0 + 4 * i);
        i.field(
            "32X SH-2 program",
            format!(
                "${:X} bytes at ${:06X}, copied to ${:08X}",
                at(3),
                at(1),
                at(2).wrapping_add(0x0600_0000)
            ),
        );
        i.field(
            "32X SH-2 starts",
            format!("master ${:08X}, slave ${:08X}", at(4), at(5)),
        );
    }
    let stored = u16::from_be_bytes([rom[CHECKSUM_AT], rom[CHECKSUM_AT + 1]]);
    let actual = checksum(rom);
    i.field(
        "checksum",
        format!(
            "${stored:04X} (computed ${actual:04X}: {})",
            if stored == actual { "ok" } else { "differs" }
        ),
    );
    if end as usize + 1 != rom.len() && end as usize + 1 < rom.len() {
        i.notes.push(format!(
            "the header's ROM end ends {} bytes before the file does",
            rom.len() - end as usize - 1
        ));
    } else if end as usize >= rom.len() {
        i.notes
            .push("the header's ROM end is beyond the end of the file".to_string());
    }
    if !rom.len().is_power_of_two() {
        i.notes.push(
            "the size is not a power of two (a real cartridge's is, an emulator does not mind)"
                .to_string(),
        );
    }
    Ok(i)
}

/// What `fix` did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fixed {
    pub old_checksum: u16,
    pub new_checksum: u16,
    pub rom_end_set: bool,
}

/// Writes the checksum into the header; with `rom_end` also sets the header's ROM end to the last byte of the file.
///
/// # Errors
/// The image has no header.
pub fn fix(rom: &mut [u8], rom_end: bool) -> Result<Fixed, String> {
    if rom.len() < 0x200 {
        return Err("shorter than 512 bytes: no header".to_string());
    }
    if rom_end {
        let last = (rom.len() - 1) as u32;
        rom[ROM_END_AT..ROM_END_AT + 4].copy_from_slice(&last.to_be_bytes());
    }
    let old = u16::from_be_bytes([rom[CHECKSUM_AT], rom[CHECKSUM_AT + 1]]);
    let new = checksum(rom);
    rom[CHECKSUM_AT..CHECKSUM_AT + 2].copy_from_slice(&new.to_be_bytes());
    Ok(Fixed {
        old_checksum: old,
        new_checksum: new,
        rom_end_set: rom_end,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checksum_of_a_file_too_short_for_a_header_is_that_of_no_words() {
        for len in [0, 1, ROM_END_AT, ROM_END_AT + 3, 0x200] {
            assert_eq!(checksum(&vec![0xFF; len]), 0, "{len} bytes");
        }
        assert_eq!(checksum(&vec![0xFF; 0x203]), 0xFFFFu16.wrapping_add(0xFF00));
    }
}
