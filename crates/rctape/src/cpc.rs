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

/// A header record: the sync byte `2C`, the 64 header bytes and the CRC.
pub fn is_header(data: &[u8]) -> bool {
    data.first() == Some(&0x2C) && data.len() >= 1 + 64 + 2
}

/// A data record: the sync byte `16`, and at least one chunk with its CRC.
pub fn is_data(data: &[u8]) -> bool {
    data.first() == Some(&0x16) && data.len() > 2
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
    // 256 data bytes and 2 CRC bytes per full chunk
    let body = data.len() - 1;
    let chunks = body.div_ceil(258);
    format!("CPC data record, {chunks} chunk(s), {body} bytes with CRCs")
}
