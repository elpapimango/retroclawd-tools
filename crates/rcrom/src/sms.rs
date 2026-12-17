//! Sega Master System and Game Gear cartridges: the `TMR SEGA` header.
//!
//! `[H]` SMS Power, Development/ROMHeader and Development/BIOSes. The 16-byte header sits at `$7FF0` (the BIOSes also look at
//! `$3FF0` and `$1FF0`): the text `TMR SEGA`, two reserved bytes, the checksum (little endian), the product code (two bytes
//! of BCD for the last four digits, the high nibble of the next byte for the rest), the version in that byte's low nibble,
//! then the region (high nibble) and the ROM size code (low nibble). The checksum is the 16-bit sum of the bytes before
//! `$7FF0` (or of the smaller size the code names) and, from 64 KiB on, of `$8000` to the size the code names. Only the
//! export Master System BIOS checks it.
use crate::Info;

pub const MAGIC: &[u8; 8] = b"TMR SEGA";
const PLACES: [usize; 3] = [0x7FF0, 0x3FF0, 0x1FF0];
const KIB: usize = 1024;

/// Where the header is.
#[must_use]
pub fn header_at(rom: &[u8]) -> Option<usize> {
    PLACES
        .into_iter()
        .find(|&at| rom.get(at..at + 16).is_some_and(|h| h.starts_with(MAGIC)))
}

/// The ROM size a size code names.
#[must_use]
pub fn coded_size(code: u8) -> Option<usize> {
    let kib = match code {
        0xA => 8,
        0xB => 16,
        0xC => 32,
        0xD => 48,
        0xE => 64,
        0xF => 128,
        0x0 => 256,
        0x1 => 512,
        0x2 => 1024,
        _ => return None,
    };
    Some(kib * KIB)
}

/// The checksum the header's size code calls for, or why it cannot be computed.
///
/// # Errors
/// No header, an unknown size code, or a file shorter than the code says.
pub fn checksum(rom: &[u8]) -> Result<u16, String> {
    let at = header_at(rom).ok_or("no TMR SEGA header")?;
    let code = rom[at + 15] & 0xF;
    let size = coded_size(code).ok_or_else(|| format!("unknown size code ${code:X}"))?;
    if rom.len() < size {
        return Err(format!(
            "size code ${code:X} names {} KiB, the file has {} bytes",
            size / KIB,
            rom.len()
        ));
    }
    let sum = |bytes: &[u8]| {
        bytes
            .iter()
            .fold(0u16, |s, &b| s.wrapping_add(u16::from(b)))
    };
    // up to 48 KiB the sum stops in front of where the header of that size would be
    Ok(if size <= 48 * KIB {
        sum(&rom[..size - 16])
    } else {
        sum(&rom[..0x7FF0]).wrapping_add(sum(&rom[0x8000..size]))
    })
}

fn region(code: u8) -> &'static str {
    match code {
        3 => "Master System, Japan",
        4 => "Master System, export",
        5 => "Game Gear, Japan",
        6 => "Game Gear, export",
        7 => "Game Gear, international",
        _ => "unknown",
    }
}

#[must_use]
pub fn info(rom: &[u8]) -> Info {
    let mut i = Info {
        kind: "Sega Master System / Game Gear ROM",
        ..Info::default()
    };
    i.field("size", format!("{} bytes", rom.len()));
    let Some(at) = header_at(rom) else {
        i.notes.push(
            "no TMR SEGA header: export Master System and later Game Gear BIOSes refuse it"
                .to_string(),
        );
        return i;
    };
    let h = &rom[at..at + 16];
    i.field("header", format!("${at:04X}"));
    let digits = u32::from(h[14] >> 4) * 10_000
        + u32::from(h[13] >> 4) * 1000
        + u32::from(h[13] & 0xF) * 100
        + u32::from(h[12] >> 4) * 10
        + u32::from(h[12] & 0xF);
    i.field("product code", digits.to_string());
    i.field("version", (h[14] & 0xF).to_string());
    i.field("region", region(h[15] >> 4));
    let stored = u16::from_le_bytes([h[10], h[11]]);
    match checksum(rom) {
        Ok(real) if real == stored => i.field("checksum", format!("${stored:04X} (right)")),
        Ok(real) => i.field(
            "checksum",
            format!("${stored:04X} (the data gives ${real:04X})"),
        ),
        Err(why) => i.field("checksum", format!("${stored:04X} (not checked: {why})")),
    }
    i
}

/// Writes the right checksum into the header; returns the old and new values.
///
/// # Errors
/// As [`checksum`].
pub fn fix(rom: &mut [u8]) -> Result<(u16, u16), String> {
    let new = checksum(rom)?;
    let at = header_at(rom).ok_or("no TMR SEGA header")?;
    let old = u16::from_le_bytes([rom[at + 10], rom[at + 11]]);
    rom[at + 10..at + 12].copy_from_slice(&new.to_le_bytes());
    Ok((old, new))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom(size: usize, code: u8) -> Vec<u8> {
        let mut r = vec![0u8; size];
        r[0] = 1;
        let at = 0x7FF0.min(size - 16);
        r[at..at + 8].copy_from_slice(MAGIC);
        r[at + 12..at + 16].copy_from_slice(&[0x26, 0x70, 0x21, 0x40 | code]);
        r
    }

    #[test]
    fn the_checksum_covers_the_data_but_not_the_header() {
        let mut r = rom(32 * KIB, 0xC);
        r[0x7FEF] = 2;
        assert_eq!(checksum(&r), Ok(3));
        r[0x7FFE] = 0xFF;
        assert_eq!(checksum(&r), Ok(3));
    }

    #[test]
    fn a_large_rom_adds_the_banks_behind_the_header() {
        let mut r = rom(128 * KIB, 0xF);
        r[0x8000] = 4;
        r[128 * KIB - 1] = 8;
        assert_eq!(checksum(&r), Ok(13));
    }

    #[test]
    fn fix_writes_it_and_info_reads_the_fields() {
        let mut r = rom(32 * KIB, 0xC);
        assert_eq!(fix(&mut r), Ok((0, 1)));
        let i = info(&r);
        let field = |k: &str| {
            i.fields
                .iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(field("product code"), Some("27026"));
        assert_eq!(field("version"), Some("1"));
        assert_eq!(field("region"), Some("Master System, export"));
        assert_eq!(field("checksum"), Some("$0001 (right)"));
    }

    #[test]
    fn a_short_file_and_a_missing_header_are_refused() {
        assert!(checksum(&rom(32 * KIB, 0x0)).is_err());
        assert!(checksum(&vec![0; 32 * KIB]).is_err());
    }
}
