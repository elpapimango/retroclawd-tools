//! MSX `.cas` tapes: files as a name block and the blocks of their data.
//!
//! `[H]` MSX Technical Data Book, cassette interface. A name block is ten type bytes and six characters. `BSAVE` (`$D0`): one block of
//! first, last and start address and the bytes. `CSAVE` (`$D3`): one block, the tokenised program and seven zeros. `SAVE` (`$EA`): blocks of 256
//! characters, the text ended by `$1A`. On the host a binary file has the disk's header (`$FE` and the three addresses), a
//! tokenised program its `$FF`, as MSX disks and other tools have them. The image pads a block to eight bytes, so a program's
//! length comes from its own line links.

use crate::records::{RecordRow, Records};

const BINARY: u8 = 0xD0;
const BASIC: u8 = 0xD3;
const ASCII: u8 = 0xEA;
/// The first byte of a binary file on a disk.
const DISK_BINARY: u8 = 0xFE;
/// The first byte of a tokenised program on a disk.
const DISK_BASIC: u8 = 0xFF;
const TEXT_BLOCK: usize = 256;
const TEXT_END: u8 = 0x1A;
pub const NAME_LEN: usize = 6;
/// Where BASIC programs start; their line links are addresses.
const BASIC_START: usize = 0x8001;

/// What to put on a tape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content<'a> {
    Binary {
        load: u16,
        entry: u16,
        data: &'a [u8],
    },
    /// Tokenised, without the disk's `$FF`.
    Basic(&'a [u8]),
    /// Its lines may end as the host's do.
    Ascii(&'a [u8]),
}

fn word(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]))
}

/// The length of a tokenised program up to the zero link behind its last line.
fn basic_length(data: &[u8]) -> Option<usize> {
    let mut at = 0;
    loop {
        match usize::from(word(data, at)?) {
            0 => return Some(at + 2),
            // a line has a link, a number and a zero at least
            link if link >= BASIC_START + at + 5 => at = link - BASIC_START,
            _ => return None,
        }
    }
}

/// A host file by its first byte: `$FE` and `$FF` are the disk's headers.
pub fn from_disk_file(data: &[u8]) -> Result<Option<Content<'_>>, String> {
    Ok(match data.first() {
        Some(&DISK_BINARY) => {
            let field = |at| word(data, at).ok_or("the binary file's header is cut off");
            let (load, last, entry) = (field(1)?, field(3)?, field(5)?);
            let length = usize::from(last)
                .checked_sub(usize::from(load))
                .ok_or("the binary file ends before it starts")?
                + 1;
            let data = data[7..]
                .get(..length)
                .ok_or("the binary file is shorter than its header says")?;
            Some(Content::Binary { load, entry, data })
        }
        Some(&DISK_BASIC) => Some(Content::Basic(&data[1..])),
        _ => None,
    })
}

/// The blocks of one file as a `.cas` image, which can stand behind another.
pub fn write(name: &str, content: &Content) -> Result<Vec<u8>, String> {
    if name.is_empty() || name.len() > NAME_LEN || !name.bytes().all(|b| (0x20..0x7F).contains(&b))
    {
        return Err(format!(
            "\"{name}\": an MSX tape name has 1 to {NAME_LEN} ASCII characters"
        ));
    }
    let header = |kind: u8| [&[kind; 10][..], format!("{name:<6}").as_bytes()].concat();
    let mut blocks;
    match content {
        Content::Binary { load, entry, data } => {
            let last = usize::from(*load) + data.len();
            if data.is_empty() || last > 0x1_0000 {
                return Err(format!(
                    "{} bytes at ${load:04X} are not a binary file",
                    data.len()
                ));
            }
            let mut block = Vec::new();
            for address in [*load, (last - 1) as u16, *entry] {
                block.extend(address.to_le_bytes());
            }
            block.extend_from_slice(data);
            blocks = vec![header(BINARY), block];
        }
        Content::Basic(data) => {
            let length = basic_length(data).ok_or(
                "not a tokenised MSX BASIC program (its lines do not link up from $8001); a listing goes on the tape with --type ascii",
            )?;
            blocks = vec![header(BASIC), [&data[..length], &[0; 7]].concat()];
        }
        Content::Ascii(data) => {
            let mut text = Vec::new();
            for b in data.iter().take_while(|b| **b != TEXT_END) {
                if *b == b'\n' && text.last() != Some(&b'\r') {
                    text.push(b'\r');
                }
                text.push(*b);
            }
            text.push(TEXT_END);
            text.resize(text.len().next_multiple_of(TEXT_BLOCK), TEXT_END);
            blocks = vec![header(ASCII)];
            blocks.extend(text.chunks(TEXT_BLOCK).map(<[u8]>::to_vec));
        }
    }
    let blocks: Vec<&[u8]> = blocks.iter().map(Vec::as_slice).collect();
    Ok(msx_cas::image(&blocks))
}

/// A file being put together from its blocks.
struct File {
    kind: u8,
    name: String,
    data: Vec<u8>,
    blocks: usize,
}

/// A host file name that cannot leave its folder, whatever the tape says.
fn host_name(name: &str, extension: &str, taken: &[(String, Vec<u8>)]) -> String {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| match c.to_ascii_lowercase() {
            c if c.is_ascii_alphanumeric() || c == '-' => c,
            _ => '_',
        })
        .collect();
    let stem = if clean.is_empty() { "unnamed" } else { &clean };
    (1..)
        .map(|n| match n {
            1 => format!("{stem}.{extension}"),
            n => format!("{stem}-{n}.{extension}"),
        })
        .find(|n| taken.iter().all(|(t, _)| t != n))
        .unwrap_or_default()
}

fn finish(file: File, out: &mut Records) {
    if file.blocks == 0 {
        out.problems
            .push(format!("\"{}\" has no data behind its name", file.name));
        return;
    }
    let (extension, bytes) = match file.kind {
        BINARY => {
            let disk = [&[DISK_BINARY], &file.data[..]].concat();
            match from_disk_file(&disk) {
                Ok(Some(Content::Binary { data, .. })) => {
                    let length = 7 + data.len();
                    ("bin", disk[..length].to_vec())
                }
                Ok(_) => return,
                Err(e) => {
                    out.problems.push(format!("\"{}\": {e}", file.name));
                    return;
                }
            }
        }
        BASIC => {
            let length = basic_length(&file.data).unwrap_or_else(|| {
                out.problems
                    .push(format!("\"{}\": the lines do not link up", file.name));
                file.data.len()
            });
            (
                "bas",
                [&[DISK_BASIC], &file.data[..length.min(file.data.len())]].concat(),
            )
        }
        _ => {
            let end = file.data.iter().position(|b| *b == TEXT_END);
            if end.is_none() {
                out.problems
                    .push(format!("\"{}\": the text has no end mark", file.name));
            }
            ("txt", file.data[..end.unwrap_or(file.data.len())].to_vec())
        }
    };
    let name = host_name(&file.name, extension, &out.files);
    out.files.push((name, bytes));
}

/// Reads an MSX `.cas`: every block is a row.
pub fn parse(bytes: &[u8], stem: &str) -> Result<Records, String> {
    let mut out = Records {
        format: "MSX .cas".to_string(),
        rows: Vec::new(),
        files: Vec::new(),
        problems: Vec::new(),
    };
    let mut open: Option<File> = None;
    for block in msx_cas::blocks(bytes)? {
        let index = out.rows.len() + 1;
        let (kind, description);
        if msx_cas::is_name(block) {
            if let Some(f) = open.take() {
                finish(f, &mut out);
            }
            let name: String = block[10..16]
                .iter()
                .map(|b| crate::tzx::printable(*b))
                .collect();
            let name = name.trim_end().to_string();
            let what = match block[0] {
                BINARY => "binary (BLOAD)",
                BASIC => "BASIC (CLOAD)",
                _ => "text (LOAD)",
            };
            (kind, description) = ("name", format!("\"{name}\", {what}"));
            open = Some(File {
                kind: block[0],
                name,
                data: Vec::new(),
                blocks: 0,
            });
        } else {
            kind = "data";
            description = match &open {
                Some(f) if f.kind == BINARY && f.blocks == 0 && block.len() >= 6 => {
                    let field = |at| word(block, at).unwrap_or(0);
                    format!(
                        "${:04X}-${:04X}, start ${:04X}",
                        field(0),
                        field(2),
                        field(4)
                    )
                }
                Some(f) if f.kind != ASCII && f.blocks > 0 => {
                    "behind the file's only block: a program's own loader reads it".to_string()
                }
                None => "without a name: a program's own loader reads it".to_string(),
                _ => String::new(),
            };
            match &mut open {
                Some(f) if f.kind == ASCII || f.blocks == 0 => {
                    f.data.extend_from_slice(block);
                    f.blocks += 1;
                }
                _ => {
                    let name = host_name(&format!("{stem}-block{index}"), "dat", &out.files);
                    out.files.push((name, block.to_vec()));
                }
            }
        }
        out.rows.push(RecordRow {
            index,
            kind: kind.to_string(),
            size: block.len(),
            description,
            checksum_ok: None,
        });
    }
    if let Some(f) = open {
        finish(f, &mut out);
    }
    Ok(out)
}
