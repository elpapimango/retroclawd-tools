//! PC Engine / TurboGrafx-16 HuCards.
//!
//! `[H]` A HuCard image is the ROM and nothing else, a multiple of 8 KiB (the 8 KiB banks of the HuC6280's mapper); some
//! dumps carry a 512-byte copier header in front (the size is 512 bytes more than a multiple of 8 KiB). The HuC6280 starts at the
//! reset vector in the last two bytes of the 8 KiB bank mapped at `$E000` (`$FFFE`), a little-endian address in `$E000-$FFFF`.
//! Street Fighter II' Champion Edition is the one 2.5 MiB card with a mapper of its own (the size gives it away).
use crate::Info;

pub const BANK: usize = 8 * 1024;
pub const COPIER_HEADER: usize = 512;

/// Whether the file carries a 512-byte copier header.
#[must_use]
pub fn has_copier_header(b: &[u8]) -> bool {
    b.len() > COPIER_HEADER && b.len() % BANK == COPIER_HEADER
}

/// The ROM without a copier header.
#[must_use]
pub fn strip(b: &[u8]) -> &[u8] {
    if has_copier_header(b) {
        &b[COPIER_HEADER..]
    } else {
        b
    }
}

/// The reset vector of the card, when the card is a whole number of banks. The first bank of the ROM is mapped at `$E000`
/// for every card but the 384 KiB ones, whose first 256 KiB is mirrored; in both cases the vector is in the first bank.
#[must_use]
pub fn reset_vector(rom: &[u8]) -> Option<u16> {
    if rom.len() < BANK || !rom.len().is_multiple_of(BANK) {
        return None;
    }
    Some(u16::from_le_bytes([rom[BANK - 2], rom[BANK - 1]]))
}

#[must_use]
pub fn info(file: &[u8]) -> Info {
    let rom = strip(file);
    let mut i = Info {
        kind: "PC Engine HuCard",
        ..Info::default()
    };
    i.field(
        "size",
        format!("{} bytes ({} banks of 8 KiB)", rom.len(), rom.len() / BANK),
    );
    if has_copier_header(file) {
        i.field("copier header", "512 bytes (`rcrom strip` removes it)");
    }
    if !rom.len().is_multiple_of(BANK) {
        i.notes
            .push("the size is not a multiple of 8 KiB".to_string());
    }
    match reset_vector(rom) {
        Some(v) if v >= 0xE000 => i.field("reset vector", format!("${v:04X}")),
        Some(v) => {
            i.field("reset vector", format!("${v:04X}"));
            i.notes.push("the reset vector is not in $E000-$FFFF: not a HuCard image, or its bytes are in another order".to_string());
        }
        None => {}
    }
    if rom.len() == 0x28_0000 {
        i.notes
            .push("2.5 MiB: Street Fighter II' Champion Edition's mapper".to_string());
    }
    i
}
