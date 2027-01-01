//! Game Boy and Game Boy Color cartridges: the header at `$0100-$014F`.
//!
//! `[H]` Pan Docs, "The Cartridge Header": four bytes of code, the logo the boot ROM compares (`$0104`), the title (`$0134`), the
//! colour flag (`$0143`), the board (`$0147`), the ROM and RAM size codes, the version (`$014C`), the checksum of the header, which
//! the boot ROM tests (`$014D`), and the sum of the whole ROM, high byte first, which nothing tests (`$014E`).
use crate::Info;

/// The bitmap the boot ROM wants to see before it starts a cartridge.
pub const LOGO: [u8; 48] = [
    0xCE, 0xED, 0x66, 0x66, 0xCC, 0x0D, 0x00, 0x0B, 0x03, 0x73, 0x00, 0x83, 0x00, 0x0C, 0x00, 0x0D,
    0x00, 0x08, 0x11, 0x1F, 0x88, 0x89, 0x00, 0x0E, 0xDC, 0xCC, 0x6E, 0xE6, 0xDD, 0xDD, 0xD9, 0x99,
    0xBB, 0xBB, 0x67, 0x63, 0x6E, 0x0E, 0xEC, 0xCC, 0xDD, 0xDC, 0x99, 0x9F, 0xBB, 0xB9, 0x33, 0x3E,
];
const LOGO_AT: usize = 0x104;
const TITLE: usize = 0x134;
const COLOR: usize = 0x143;
const BOARD: usize = 0x147;
const ROM_SIZE: usize = 0x148;
const RAM_SIZE: usize = 0x149;
const MAKER: usize = 0x14B;
const VERSION: usize = 0x14C;
const HEADER_SUM: usize = 0x14D;
const ROM_SUM: usize = 0x14E;
pub const HEADER_END: usize = 0x150;
const KIB: usize = 1024;

/// Whether the logo is where a cartridge has it.
#[must_use]
pub fn has_logo(rom: &[u8]) -> bool {
    rom.get(LOGO_AT..).is_some_and(|r| r.starts_with(&LOGO))
}

/// What a new header says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Header {
    /// Where the program starts.
    pub entry: u16,
    /// Up to 15 characters.
    pub title: String,
    /// Uses the Game Boy Color, and runs on the older one too.
    pub color: bool,
    pub board: u8,
    pub ram_size: u8,
    pub version: u8,
}

/// The bytes of `$0100-$014F` for a ROM of 32 KiB, its checksums still zero (see [`fix`]).
#[must_use]
pub fn header(h: &Header) -> [u8; 0x50] {
    let mut out = [0u8; 0x50];
    let mut put = |at: usize, bytes: &[u8]| out[at - 0x100..][..bytes.len()].copy_from_slice(bytes);
    let [low, high] = h.entry.to_le_bytes();
    put(0x100, &[0x00, 0xC3, low, high]); // nop, jp entry
    put(LOGO_AT, &LOGO);
    let title: Vec<u8> = h
        .title
        .bytes()
        .map(|b| b.to_ascii_uppercase())
        .filter(|b| (0x20..0x60).contains(b))
        .take(15)
        .collect();
    put(TITLE, &title);
    put(COLOR, &[if h.color { 0x80 } else { 0 }]);
    put(BOARD, &[h.board]);
    put(RAM_SIZE, &[h.ram_size]);
    put(VERSION, &[h.version]);
    out
}

fn checksums(rom: &[u8]) -> (u8, u16) {
    let header = rom[TITLE..HEADER_SUM]
        .iter()
        .fold(0u8, |s, b| s.wrapping_sub(*b).wrapping_sub(1));
    let sum = |bytes: &[u8]| {
        bytes
            .iter()
            .fold(0u16, |s, b| s.wrapping_add(u16::from(*b)))
    };
    // the sum covers the header's checksum as it should be
    let whole = sum(&rom[..HEADER_SUM])
        .wrapping_add(u16::from(header))
        .wrapping_add(sum(&rom[HEADER_END..]));
    (header, whole)
}

fn stored(rom: &[u8]) -> (u8, u16) {
    (
        rom[HEADER_SUM],
        u16::from_be_bytes([rom[ROM_SUM], rom[ROM_SUM + 1]]),
    )
}

/// The header checksum and the ROM's sum.
pub type Sums = (u8, u16);

/// Writes both checksums; returns the old and the new ones.
///
/// # Errors
/// The file is too short for a header.
pub fn fix(rom: &mut [u8]) -> Result<(Sums, Sums), String> {
    if rom.len() < HEADER_END {
        return Err("too short for a Game Boy header".to_string());
    }
    let old = stored(rom);
    let new = checksums(rom);
    rom[HEADER_SUM] = new.0;
    rom[ROM_SUM..ROM_SUM + 2].copy_from_slice(&new.1.to_be_bytes());
    Ok((old, new))
}

fn board(code: u8) -> &'static str {
    match code {
        0x00 => "ROM only",
        0x01 => "MBC1",
        0x02 => "MBC1, RAM",
        0x03 => "MBC1, RAM, battery",
        0x05 => "MBC2",
        0x06 => "MBC2, battery",
        0x08 => "ROM, RAM",
        0x09 => "ROM, RAM, battery",
        0x0B => "MMM01",
        0x0C => "MMM01, RAM",
        0x0D => "MMM01, RAM, battery",
        0x0F => "MBC3, clock, battery",
        0x10 => "MBC3, clock, RAM, battery",
        0x11 => "MBC3",
        0x12 => "MBC3, RAM",
        0x13 => "MBC3, RAM, battery",
        0x19 => "MBC5",
        0x1A => "MBC5, RAM",
        0x1B => "MBC5, RAM, battery",
        0x1C => "MBC5, rumble",
        0x1D => "MBC5, rumble, RAM",
        0x1E => "MBC5, rumble, RAM, battery",
        0x20 => "MBC6",
        0x22 => "MBC7, tilt sensor, rumble, RAM, battery",
        0xFC => "Pocket Camera",
        0xFD => "Bandai TAMA5",
        0xFE => "HuC3",
        0xFF => "HuC1, RAM, battery",
        _ => "unknown",
    }
}

#[must_use]
pub fn info(rom: &[u8]) -> Info {
    let mut i = Info {
        kind: "Game Boy ROM",
        ..Info::default()
    };
    i.field("size", format!("{} bytes", rom.len()));
    if rom.len() < HEADER_END {
        i.notes.push("too short for a header".to_string());
        return i;
    }
    let color = rom[COLOR];
    // a colour cartridge's title is shorter: its last byte is the flag
    let title = &rom[TITLE..if color & 0x80 != 0 { COLOR } else { COLOR + 1 }];
    let end = title.iter().position(|b| *b == 0).unwrap_or(title.len());
    i.field("title", crate::text(&title[..end]));
    i.field(
        "console",
        match color & 0xC0 {
            0x80 => "Game Boy and Game Boy Color",
            0xC0 => "Game Boy Color only",
            _ => "Game Boy",
        },
    );
    if rom[0x146] == 0x03 && rom[MAKER] == 0x33 {
        i.field("super game boy", "yes");
    }
    i.field(
        "cartridge",
        format!("${:02X} ({})", rom[BOARD], board(rom[BOARD])),
    );
    let coded = match rom[ROM_SIZE] {
        code @ 0..=8 => Some((32 * KIB) << code),
        _ => None,
    };
    i.field(
        "ROM size",
        coded.map_or_else(
            || format!("unknown code ${:02X}", rom[ROM_SIZE]),
            |s| format!("{} KiB", s / KIB),
        ),
    );
    if coded.is_some_and(|s| s != rom.len()) {
        i.notes
            .push("the file is not as long as the header says".to_string());
    }
    i.field(
        "RAM size",
        match rom[RAM_SIZE] {
            0 => "none".to_string(),
            1 => "2 KiB".to_string(),
            2 => "8 KiB".to_string(),
            3 => "32 KiB".to_string(),
            4 => "128 KiB".to_string(),
            5 => "64 KiB".to_string(),
            code => format!("unknown code ${code:02X}"),
        },
    );
    i.field("version", rom[VERSION].to_string());
    let maker = if rom[MAKER] == 0x33 {
        crate::text(&rom[0x144..0x146])
    } else {
        format!("${:02X}", rom[MAKER])
    };
    i.field("licensee", maker);
    let (have, want) = (stored(rom), checksums(rom));
    let verdict = |same: bool, want: String| {
        if same {
            "(right)".to_string()
        } else {
            format!("(the data gives {want})")
        }
    };
    i.field(
        "header checksum",
        format!(
            "${:02X} {}",
            have.0,
            verdict(have.0 == want.0, format!("${:02X}", want.0))
        ),
    );
    i.field(
        "ROM checksum",
        format!(
            "${:04X} {}",
            have.1,
            verdict(have.1 == want.1, format!("${:04X}", want.1))
        ),
    );
    if !has_logo(rom) {
        i.notes
            .push("the logo is missing or wrong: the console's boot ROM refuses it".to_string());
    }
    if have.0 != want.0 {
        i.notes
            .push("the console's boot ROM refuses a wrong header checksum".to_string());
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom() -> Vec<u8> {
        let mut r = vec![0u8; 32 * KIB];
        r[0x100..HEADER_END].copy_from_slice(&header(&Header {
            entry: 0x150,
            title: "rccheck".to_string(),
            color: true,
            ..Header::default()
        }));
        r
    }

    /// Made by hand: 25 bytes each take 1 and their value away: 0 - 25 - (the title's 520 + $80).
    #[test]
    fn both_checksums() {
        let mut r = rom();
        r[0x7FFF] = 5;
        let (old, new) = fix(&mut r).unwrap();
        assert_eq!(old, (0, 0));
        let title: u32 = "RCCHECK".bytes().map(u32::from).sum();
        assert_eq!(u32::from(new.0), (0x10000 - 25 - title - 0x80) & 0xFF);
        let all: u32 = r
            .iter()
            .enumerate()
            .filter(|(at, _)| !(ROM_SUM..ROM_SUM + 2).contains(at))
            .map(|(_, b)| u32::from(*b))
            .sum();
        assert_eq!(u32::from(new.1), all & 0xFFFF);
        assert_eq!(fix(&mut r).unwrap().0, new);
    }

    #[test]
    fn info_reads_the_header_and_says_what_is_wrong() {
        let field = |r: &[u8], k: &str| {
            let i = info(r);
            i.fields.into_iter().find(|(n, _)| n == k).unwrap().1
        };
        let mut r = rom();
        assert!(field(&r, "header checksum").contains("the data gives"));
        fix(&mut r).unwrap();
        assert!(info(&r).notes.is_empty(), "{:?}", info(&r).notes);
        assert_eq!(field(&r, "title"), "RCCHECK");
        assert_eq!(field(&r, "console"), "Game Boy and Game Boy Color");
        assert_eq!(field(&r, "cartridge"), "$00 (ROM only)");
        assert_eq!(field(&r, "ROM size"), "32 KiB");
        r[LOGO_AT] = 0;
        assert_eq!(info(&r).notes.len(), 1);
        assert!(fix(&mut [0; 0x14F]).is_err());
    }
}
