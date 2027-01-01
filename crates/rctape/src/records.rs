//! Tapes that are a list of records or one program, not a pulse stream or a block list: the Atari 8-bit `.cas`
//! (chunks `FUJI`, `baud`, `data`; the decoded SIO records of the cassette boot file) and the ZX81 `.p` / `.81` /
//! `.p81` (one program saved as the RAM from `0x4009` up to `E_LINE`).
//!
//! `.cas`: <https://a8cas.sourceforge.net/format-cas.html> `[H]`. A `data` chunk holds one cassette record as the
//! computer reads it: `55 55`, a control byte (`FC` full, `FA` short, `FE` end), 128 data bytes and an SIO checksum
//! (the sum of all the bytes before it, the two `55` sync bytes included, with the carry added back in:
//! the emulator's OS boots the scenario cassette that has it so). Records of any other shape are listed as raw data.

use rcsnap::zx81;

/// One line of a listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordRow {
    pub index: usize,
    pub kind: String,
    pub size: usize,
    pub description: String,
    /// `Some(false)` when a checksum is wrong.
    pub checksum_ok: Option<bool>,
}

/// A tape of records or of one program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Records {
    pub format: String,
    pub rows: Vec<RecordRow>,
    /// What `extract` writes: file name and bytes.
    pub files: Vec<(String, Vec<u8>)>,
    /// Structural problems (`validate` fails on any).
    pub problems: Vec<String>,
}

/// The SIO checksum: the byte sum with every carry added back.
pub fn sio_checksum(bytes: &[u8]) -> u8 {
    let mut sum = 0u16;
    for &b in bytes {
        sum += u16::from(b);
        sum = (sum & 0xFF) + (sum >> 8);
    }
    sum as u8
}

/// Reads a `.cas`: every chunk is a row.
pub fn parse_cas(bytes: &[u8], stem: &str) -> Result<Records, String> {
    atari_media::Cas::parse(bytes)?;
    let mut rows = Vec::new();
    let mut problems = Vec::new();
    let mut payload = Vec::new();
    let mut at = 0;
    let mut baud = 600u16;
    while at < bytes.len() {
        // `Cas::parse` has checked that every chunk header and its data are there
        let tag = &bytes[at..at + 4];
        let length = usize::from(u16::from_le_bytes([bytes[at + 4], bytes[at + 5]]));
        let aux = u16::from_le_bytes([bytes[at + 6], bytes[at + 7]]);
        let data = &bytes[at + 8..at + 8 + length];
        let index = rows.len() + 1;
        let mut checksum_ok = None;
        let (kind, description) = match tag {
            b"FUJI" => (
                "FUJI".to_string(),
                String::from_utf8_lossy(data)
                    .trim_end_matches('\0')
                    .to_string(),
            ),
            b"baud" => {
                baud = aux;
                ("baud".to_string(), format!("{aux} baud"))
            }
            _ => {
                let description = match data {
                    [0x55, 0x55, control @ (0xFC | 0xFA | 0xFE), body @ .., sum]
                        if body.len() == 128 =>
                    {
                        let ok = sio_checksum(&data[..data.len() - 1]) == *sum;
                        checksum_ok = Some(ok);
                        if !ok {
                            problems.push(format!("record {index}: the checksum is wrong"));
                        }
                        let used = if *control == 0xFA {
                            usize::from(body[127]).min(127)
                        } else {
                            128
                        };
                        if *control != 0xFE {
                            payload.extend_from_slice(&body[..used]);
                        }
                        let what = match control {
                            0xFC => "full record",
                            0xFA => "short record",
                            _ => "end record",
                        };
                        format!("{what} ({used} bytes), gap {aux} ms, {baud} baud")
                    }
                    _ => format!("raw data, gap {aux} ms, {baud} baud"),
                };
                ("data".to_string(), description)
            }
        };
        rows.push(RecordRow {
            index,
            kind,
            size: length,
            description,
            checksum_ok,
        });
        at += 8 + length;
    }
    let files = if payload.is_empty() {
        Vec::new()
    } else {
        vec![(format!("{stem}.boot"), payload)]
    };
    Ok(Records {
        format: "Atari 8-bit .cas".to_string(),
        rows,
        files,
        problems,
    })
}

/// Reads a ZX81 `.p`, `.81` or `.p81`: one row, the program.
pub fn parse_zx81(bytes: &[u8], is_p81: bool, stem: &str) -> Result<Records, String> {
    let p = zx81::parse(bytes, is_p81)?;
    let mut problems = Vec::new();
    let mut description = format!("{} bytes from $4009", p.data.len());
    match zx81::facts(&p.data) {
        Some(f) => {
            let end = 0x4009usize + p.data.len();
            if usize::from(f.e_line) != end {
                problems.push(format!(
                    "E_LINE is ${:04X} but the data ends at ${end:04X}",
                    f.e_line
                ));
            }
            description = format!(
                "{description}, {} BASIC line(s){}",
                f.lines,
                match (f.first_line, f.last_line) {
                    (Some(a), Some(b)) => format!(" ({a}-{b})"),
                    _ => String::new(),
                }
            );
        }
        None => problems.push("shorter than the system variables up to E_LINE".to_string()),
    }
    let name = p.name.clone().unwrap_or_else(|| stem.to_string());
    let file_name = rc_common::host_file_name(&format!(
        "{}.p",
        name.trim().to_ascii_lowercase().replace(' ', "_")
    ));
    Ok(Records {
        format: if is_p81 { "ZX81 .p81" } else { "ZX81 .p" }.to_string(),
        rows: vec![RecordRow {
            index: 1,
            kind: "program".to_string(),
            size: p.data.len(),
            description: match &p.name {
                Some(n) => format!("\"{n}\", {description}"),
                None => description,
            },
            checksum_ok: None,
        }],
        files: vec![(file_name, p.data)],
        problems,
    })
}
