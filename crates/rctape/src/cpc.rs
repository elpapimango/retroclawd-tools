//! Amstrad CPC `.cdt` tapes. A `.cdt` is a TZX file (the `ZXTape!` blocks are read and written as they are, so a
//! file written back is byte for byte what was read); what differs is the data of its turbo-speed blocks, which hold
//! the CPC firmware's records. Layout recalled from the public CPC documentation `[H]` (the CPC Wiki's tape page);
//! the record CRCs are not checked here.
//!
//! * a header record: sync byte `2C`, 64 header bytes, a CRC; the header starts with the file name (16 bytes,
//!   NUL padded) and holds the block number (`+16`), the last-block flag (`+17`), the file type (`+18`: 0 BASIC,
//!   1 protected BASIC, 2 binary, 3 protected binary, 4 screen, 5 ASCII), the length of this block's data (`+19`),
//!   its load address (`+21`), the first-block flag (`+23`), the file's logical length (`+24`) and the entry
//!   address (`+26`);
//! * a data record: sync byte `16`, then 256-byte chunks each followed by a CRC.
//!
//! What [`records`] writes was read off the CPC 464 firmware's own `SAVE` `[O]` (2026-12-24, its cassette output
//! recorded in the emulator with the original ROM): both records are 256-byte chunks filled up with zeros, a CRC (CCITT,
//! start `FFFF`, inverted, high byte first) after each, and four `FF` bytes at the end; a file is cut into blocks of
//! 2048 bytes; names are upper case; a BASIC program loads at `0170` with entry 0.

use crate::tzx::Block;

const HEADER_SYNC: u8 = 0x2C;
const DATA_SYNC: u8 = 0x16;
const CHUNK: usize = 256;
/// The most data bytes under one header.
const BLOCK_DATA: usize = 2048;
/// Characters in a file name.
pub const NAME_LEN: usize = 16;
/// Where a BASIC program loads.
pub const BASIC_START: u16 = 0x0170;

/// Pulse lengths of the firmware's `SAVE` at its normal speed (`SPEED WRITE 0`), in T-states: both halves of a bit.
const ONE_PULSE: u16 = 2458;
const ZERO_PULSE: u16 = 1290;
/// The leader is 2048 one bits; a zero bit ends it.
const LEADER_PULSES: u16 = 4096;

/// A file for a CPC tape.
pub struct File<'a> {
    pub name: &'a str,
    /// The file type byte of the header: 0 BASIC, 2 binary (an AMSDOS header uses the same numbers).
    pub kind: u8,
    pub load: u16,
    pub entry: u16,
    pub data: &'a [u8],
}

/// The record CRC of one chunk.
fn crc(chunk: &[u8]) -> [u8; 2] {
    let sum = chunk.iter().fold(0xFFFFu16, |sum, &byte| {
        (0..8).fold(sum ^ (u16::from(byte) << 8), |s, _| {
            if s & 0x8000 != 0 {
                (s << 1) ^ 0x1021
            } else {
                s << 1
            }
        })
    });
    (!sum).to_be_bytes()
}

/// A record as it is on the tape: the sync byte, `data` in chunks with their CRCs, the trailer.
fn record(sync: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![sync];
    for part in data.chunks(CHUNK) {
        let mut chunk = [0u8; CHUNK];
        chunk[..part.len()].copy_from_slice(part);
        out.extend_from_slice(&chunk);
        out.extend_from_slice(&crc(&chunk));
    }
    out.extend_from_slice(&[0xFF; 4]);
    out
}

/// The turbo-speed block (`0x11`) that plays `data` as the firmware would.
fn tape_block(data: &[u8], pause_ms: u16) -> Block {
    let mut body = Vec::with_capacity(18 + data.len());
    for word in [
        ONE_PULSE,
        ZERO_PULSE,
        ZERO_PULSE,
        ZERO_PULSE,
        ONE_PULSE,
        LEADER_PULSES,
    ] {
        body.extend_from_slice(&word.to_le_bytes());
    }
    body.push(8);
    body.extend_from_slice(&pause_ms.to_le_bytes());
    body.extend_from_slice(&(data.len() as u32).to_le_bytes()[..3]);
    body.extend_from_slice(data);
    Block { id: 0x11, body }
}

/// The header and data records that hold `file`, in tape order.
pub fn records(file: &File, pause_ms: u16) -> Result<Vec<Block>, String> {
    let name = file.name.to_ascii_uppercase();
    if name.is_empty() || name.len() > NAME_LEN || !name.bytes().all(|b| (0x20..0x7F).contains(&b))
    {
        return Err(format!(
            "\"{}\" is not a CPC tape name (1 to {NAME_LEN} plain characters)",
            file.name
        ));
    }
    if file.data.is_empty() {
        return Err("an empty file cannot go on a CPC tape".to_string());
    }
    if usize::from(file.load) + file.data.len() > 0x1_0000 {
        return Err(format!(
            "{} bytes at ${:04X} do not fit in the CPC's 64 KB",
            file.data.len(),
            file.load
        ));
    }
    let total = u16::try_from(file.data.len())
        .map_err(|_| "a CPC tape file holds 65535 bytes at most".to_string())?;
    let parts = file.data.chunks(BLOCK_DATA);
    let last = parts.len() - 1;
    let mut blocks = Vec::new();
    for (i, part) in parts.enumerate() {
        let mut h = [0u8; 64];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[16] = i as u8 + 1;
        h[17] = if i == last { 0xFF } else { 0 };
        h[18] = file.kind;
        h[19..21].copy_from_slice(&(part.len() as u16).to_le_bytes());
        h[21..23].copy_from_slice(&(file.load + (i * BLOCK_DATA) as u16).to_le_bytes());
        h[23] = if i == 0 { 0xFF } else { 0 };
        h[24..26].copy_from_slice(&total.to_le_bytes());
        h[26..28].copy_from_slice(&file.entry.to_le_bytes());
        blocks.push(tape_block(&record(HEADER_SYNC, &h), pause_ms));
        blocks.push(tape_block(&record(DATA_SYNC, part), pause_ms));
    }
    Ok(blocks)
}

/// A header record: the sync byte `2C`, the 64 header bytes and the CRC.
pub fn is_header(data: &[u8]) -> bool {
    data.first() == Some(&HEADER_SYNC) && data.len() >= 1 + 64 + 2
}

/// A data record: the sync byte `16`, and at least one chunk with its CRC.
pub fn is_data(data: &[u8]) -> bool {
    data.first() == Some(&DATA_SYNC) && data.len() > 2
}

fn word(h: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([h[at], h[at + 1]])
}

pub fn describe_header(data: &[u8]) -> String {
    let h = &data[1..65];
    let name: String = h[..16]
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| {
            if (0x20..0x7F).contains(&b) {
                b as char
            } else {
                '?'
            }
        })
        .collect();
    let kind = match h[18] & 0x0F {
        0 => "BASIC",
        1 => "protected BASIC",
        2 => "binary",
        3 => "protected binary",
        4 => "screen",
        5 => "ASCII",
        _ => "other",
    };
    let mut text = format!(
        "CPC header \"{name}\": {kind}, block {}{}, {} bytes at ${:04X}",
        h[16],
        if h[17] != 0 { " (last)" } else { "" },
        word(h, 19),
        word(h, 21)
    );
    if h[23] != 0 {
        text.push_str(&format!(
            ", first block: {} bytes in all, entry ${:04X}",
            word(h, 24),
            word(h, 26)
        ));
    }
    text
}

pub fn describe_data(data: &[u8]) -> String {
    // 256 data bytes and 2 CRC bytes per chunk; the four bytes of trailer some tapes keep are not a chunk
    let chunks = ((data.len() - 1) / (CHUNK + 2)).max(1);
    format!(
        "CPC data record, {chunks} chunk(s), {} bytes with CRCs",
        data.len() - 1
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The records the CPC 464 firmware wrote for `SAVE "bin",b,0,3000,16400`: header bytes and CRCs as recorded.
    #[test]
    fn records_are_the_ones_the_firmware_writes() {
        // the memory it saved: 64 bytes of restarts and jumps, then zeros; only the zero chunks are compared here
        let data = vec![0u8; 3000];
        let file = File {
            name: "bin",
            kind: 2,
            load: 0,
            entry: 0x4010,
            data: &data,
        };
        let blocks = records(&file, 1000).unwrap();
        let payload: Vec<&[u8]> = blocks.iter().map(|b| b.payload().unwrap()).collect();
        assert_eq!(payload.len(), 4);
        let sizes: Vec<usize> = payload.iter().map(|p| p.len()).collect();
        assert_eq!(sizes, [263, 2069, 263, 1037]);
        let first =
            b"\x2CBIN\0\0\0\0\0\0\0\0\0\0\0\0\0\x01\x00\x02\x00\x08\x00\x00\xFF\xB8\x0B\x10\x40\0";
        assert_eq!(&payload[0][..first.len()], first);
        assert_eq!(payload[0][257..], [0xA7, 0x2E, 0xFF, 0xFF, 0xFF, 0xFF]);
        let second =
            b"\x2CBIN\0\0\0\0\0\0\0\0\0\0\0\0\0\x02\xFF\x02\xB8\x03\x00\x08\x00\xB8\x0B\x10\x40\0";
        assert_eq!(&payload[2][..second.len()], second);
        assert_eq!(payload[2][257..], [0xCB, 0x3C, 0xFF, 0xFF, 0xFF, 0xFF]);
        assert_eq!(payload[3][0], 0x16);
        assert_eq!(payload[3][1031..], [0xBE, 0x17, 0xFF, 0xFF, 0xFF, 0xFF]);
    }

    #[test]
    fn a_file_that_does_not_fit_is_refused() {
        let file = |name, load, data| File {
            name,
            kind: 2,
            load,
            entry: load,
            data,
        };
        assert!(records(&file("A", 0xFFFF, &[1]), 0).is_ok());
        assert!(records(&file("A", 0xFFFF, &[1, 2]), 0).is_err());
        assert!(records(&file("A", 0, &[]), 0).is_err());
        assert!(records(&file("", 0, &[1]), 0).is_err());
        assert!(records(&file("SEVENTEEN LETTERS", 0, &[1]), 0).is_err());
    }
}
