//! The V30 and V35 disassembler: a linear sweep that writes source `rcasm --cpu v30` assembles back to the same bytes.
//!
//! The instruction text is the CPU crate's (`v30::disassemble`), with branch targets as addresses in the 1 MiB the processor
//! sees; those inside the image get a label. Every instruction is assembled again before it is trusted, and one the assembler
//! would not write back identically is a `.byte`.

use crate::Disassembly;
use rcasm::{Cpu, DiskFiles, Options};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;

pub struct V30Options {
    /// The address of the first byte.
    pub org: u32,
    /// Add `; ADDR: BYTES` to every line.
    pub comments: bool,
}

const MEMORY: i64 = 0x10_0000;
/// The longest instruction, with all three kinds of prefix.
const LONGEST: usize = 10;

/// Whether an instruction goes to a target by its distance.
fn is_relative(bytes: &[u8]) -> bool {
    let bytes = bytes.strip_prefix(&[0xF0]).unwrap_or(bytes);
    matches!(
        bytes,
        [0x70..=0x7F | 0xE0..=0xE3 | 0xE8 | 0xE9 | 0xEB, ..] | [0x0F, 0x9C, ..]
    )
}

fn reassembles(text: &str, addr: u32, bytes: &[u8]) -> bool {
    let opts = Options {
        cpu: Some(Cpu::V30),
        ..Options::default()
    };
    let source = format!(".org ${addr:05X}\n        {text}\n");
    rcasm::assemble("check", &source, &opts, &DiskFiles)
        .is_ok_and(|a| a.segments.iter().flat_map(|s| &s.bytes).eq(bytes))
}

struct Row {
    addr: u32,
    len: usize,
    /// `None`: data.
    text: Option<String>,
    /// Where it branches to; the text ends before it.
    target: Option<u32>,
}

/// The instruction at `addr`: its text without the target of a branch, the target, and its length.
fn instruction(window: &[u8], addr: u32) -> Option<(String, Option<u32>, usize)> {
    let (mut text, len) = v30::disassemble::disassemble(window, addr as u16);
    if text.starts_with('.') {
        return None;
    }
    if !is_relative(&window[..len]) {
        return Some((text, None, len));
    }
    let at = text.rfind('$')?;
    let offset = u16::from_str_radix(&text[at + 1..], 16).ok()?;
    let next = addr.wrapping_add(len as u32);
    let distance = offset.wrapping_sub(next as u16) as i16;
    let target = i64::from(next) + i64::from(distance);
    text.truncate(at);
    (0..MEMORY)
        .contains(&target)
        .then_some((text, Some(target as u32), len))
}

pub fn disassemble(image: &[u8], o: &V30Options) -> Result<Disassembly, String> {
    let end = i64::from(o.org) + image.len() as i64;
    if end > MEMORY {
        return Err(format!(
            "{} bytes at ${:05X} run past $FFFFF",
            image.len(),
            o.org
        ));
    }
    let mut rows: Vec<Row> = Vec::new();
    // whether an instruction is written back identically; a branch depends on the distance only
    let mut known: HashMap<&[u8], bool> = HashMap::new();
    let mut i = 0;
    while i < image.len() {
        let addr = o.org + i as u32;
        let window = &image[i..image.len().min(i + LONGEST)];
        let row = instruction(window, addr).filter(|(text, target, len)| {
            *known.entry(&image[i..i + len]).or_insert_with(|| {
                let target = target.map(|t| format!("${t:05X}")).unwrap_or_default();
                reassembles(&format!("{text}{target}"), addr, &window[..*len])
            })
        });
        let row = match row {
            Some((text, target, len)) => Row {
                addr,
                len,
                text: Some(text),
                target,
            },
            None => Row {
                addr,
                len: 1,
                text: None,
                target: None,
            },
        };
        i += row.len;
        rows.push(row);
    }
    // a label sits only where a line starts
    let starts: BTreeSet<u32> = rows.iter().map(|r| r.addr).collect();
    let labels: BTreeSet<u32> = rows
        .iter()
        .filter_map(|r| r.target)
        .filter(|t| starts.contains(t))
        .collect();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "; rcdis: {} bytes at ${:05X}-${:05X}, linear",
        image.len(),
        o.org,
        end.saturating_sub(1)
    );
    let _ = writeln!(out, ".cpu v30");
    let _ = writeln!(out, "        .org ${:05X}", o.org);
    let (mut instructions, mut data_bytes) = (0, 0);
    for row in &rows {
        if labels.contains(&row.addr) {
            let _ = writeln!(out, "L_{:05X}:", row.addr);
        }
        let at = (row.addr - o.org) as usize;
        let bytes = &image[at..at + row.len];
        match &row.text {
            Some(text) => {
                let _ = write!(out, "        {text}");
                if let Some(t) = row.target {
                    let name = if labels.contains(&t) { "L_" } else { "$" };
                    let _ = write!(out, "{name}{t:05X}");
                }
                instructions += 1;
            }
            None => {
                let _ = write!(out, "        .byte ${:02X}", bytes[0]);
                data_bytes += 1;
            }
        }
        if o.comments {
            let bytes: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
            let _ = write!(out, "  ; {:05X}: {}", row.addr, bytes.join(" "));
        }
        out.push('\n');
    }
    Ok(Disassembly {
        source: out,
        instructions,
        data_bytes,
        labels: labels.len(),
    })
}
