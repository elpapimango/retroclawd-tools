//! The SH-2 disassembler: a linear sweep that writes source `rcasm --cpu sh2` assembles back to the same bytes.
//!
//! The instruction text is the CPU crate's (`sh2::disassemble`). Every instruction is 16 bits, and the code of a compiler
//! or an assembler keeps its constants behind the routine that uses them: a word or a long that a `mov.w` or a `mov.l`
//! before it loads (`mov.l label,rn`) is written as `.word` or `.long`. Every instruction is assembled again before it is
//! trusted, and one the assembler would not write back identically is a `.word`. What a branch or a load goes to inside
//! the image gets a label.

use crate::Disassembly;
use rcasm::{Cpu, DiskFiles, Options};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;

pub struct Sh2Options {
    /// The address of the first byte.
    pub org: u32,
    /// Add `; ADDR: BYTES` to every line.
    pub comments: bool,
}

/// How an opcode uses the address in its text.
#[derive(Clone, Copy, PartialEq)]
enum Use {
    /// A branch, or `mova`: only a label.
    Label,
    /// A constant of so many bytes.
    Constant(u32),
}

fn use_of(op: u16) -> Option<Use> {
    match op >> 12 {
        0x9 => Some(Use::Constant(2)),
        0xD => Some(Use::Constant(4)),
        0xA | 0xB => Some(Use::Label),
        0x8 if matches!(op >> 8, 0x89 | 0x8B | 0x8D | 0x8F) => Some(Use::Label),
        0xC if op >> 8 == 0xC7 => Some(Use::Label),
        _ => None,
    }
}

/// The address in the text (`bra $06000400`, `mov.l @($06000400),r1`), with where it stands there.
fn address_in(text: &str) -> Option<(usize, usize, u32)> {
    let at = text.find('$')?;
    let digits = text[at + 1..]
        .find(|c: char| !c.is_ascii_hexdigit())
        .unwrap_or(text.len() - at - 1);
    let value = u32::from_str_radix(&text[at + 1..at + 1 + digits], 16).ok()?;
    Some((at, at + 1 + digits, value))
}

fn reassembles(text: &str, addr: u32, bytes: &[u8]) -> bool {
    let opts = Options {
        cpu: Some(Cpu::Sh2),
        ..Options::default()
    };
    rcasm::assemble(
        "check",
        &format!(".org ${addr:08X}\n        {text}\n"),
        &opts,
        &DiskFiles,
    )
    .is_ok_and(|a| {
        a.segments
            .iter()
            .flat_map(|s| s.bytes.iter().copied())
            .eq(bytes.iter().copied())
    })
}

enum Item {
    Code(String, Option<u32>),
    Data,
}

pub fn disassemble(image: &[u8], o: &Sh2Options) -> Result<Disassembly, String> {
    let end = u64::from(o.org) + image.len() as u64;
    if o.org & 1 != 0 || end > 0x8000_0000 {
        return Err(format!(
            "{} bytes at ${:08X}: an SH-2 program starts at an even address and ends below $80000000",
            image.len(),
            o.org
        ));
    }
    let in_image = |a: u32| (u64::from(o.org)..end).contains(&u64::from(a));
    let mut rows: Vec<(u32, usize, Item)> = Vec::new();
    let mut constants: BTreeMap<u32, u32> = BTreeMap::new();
    let mut targets: BTreeSet<u32> = BTreeSet::new();
    // whether an opcode without an address is written back identically, whatever its place
    let mut known: HashMap<u16, bool> = HashMap::new();
    let mut i = 0;
    while i < image.len() {
        let addr = o.org + i as u32;
        let left = image.len() - i;
        let constant = constants.get(&addr).copied();
        // a constant never swallows another one that starts inside it
        let size = match constant {
            Some(4) if left >= 4 && !constants.contains_key(&(addr + 2)) => 4,
            _ => left.min(2),
        };
        if constant.is_some() || size < 2 {
            rows.push((addr, size, Item::Data));
            i += size;
            continue;
        }
        let bytes = &image[i..i + 2];
        let op = u16::from_be_bytes([bytes[0], bytes[1]]);
        let (text, _) = sh2::disassemble::disassemble(bytes, addr);
        let used = use_of(op);
        let good = if text.starts_with('.') {
            false
        } else if used.is_some() {
            reassembles(&text, addr, bytes)
        } else {
            *known
                .entry(op)
                .or_insert_with(|| reassembles(&text, addr, bytes))
        };
        if !good {
            rows.push((addr, 2, Item::Data));
            i += 2;
            continue;
        }
        let target = used
            .and_then(|_| address_in(&text))
            .map(|t| t.2)
            .filter(|t| in_image(*t));
        if let (Some(t), Some(u)) = (target, used) {
            targets.insert(t);
            if let Use::Constant(n) = u {
                let e = constants.entry(t).or_insert(n);
                *e = (*e).max(n);
            }
        }
        rows.push((addr, 2, Item::Code(text, target)));
        i += 2;
    }
    // a label sits only where an item starts
    let starts: BTreeSet<u32> = rows.iter().map(|r| r.0).collect();
    let labels: BTreeSet<u32> = targets.intersection(&starts).copied().collect();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "; rcdis: {} bytes at ${:08X}-${:08X}, linear",
        image.len(),
        o.org,
        end.saturating_sub(1)
    );
    let _ = writeln!(out, ".cpu sh2");
    let _ = writeln!(out, "        .org ${:08X}", o.org);
    let (mut instructions, mut data_bytes) = (0, 0);
    for (addr, len, item) in &rows {
        if labels.contains(addr) {
            let _ = writeln!(out, "L_{addr:08X}:");
        }
        let at = (addr - o.org) as usize;
        let bytes = &image[at..at + len];
        match item {
            Item::Code(text, target) => {
                let shown = match (target.filter(|t| labels.contains(t)), address_in(text)) {
                    (Some(t), Some((from, to, _))) => {
                        format!("{}L_{t:08X}{}", &text[..from], &text[to..])
                    }
                    _ => text.clone(),
                };
                let _ = write!(out, "        {shown}");
                instructions += 1;
            }
            Item::Data => {
                let value = bytes.iter().fold(0u32, |v, b| v << 8 | u32::from(*b));
                let _ = match len {
                    4 => write!(out, "        .long ${value:08X}"),
                    2 => write!(out, "        .word ${value:04X}"),
                    _ => write!(out, "        .byte ${value:02X}"),
                };
                data_bytes += len;
            }
        }
        if o.comments {
            let bytes: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
            let _ = write!(out, "  ; {addr:08X}: {}", bytes.join(" "));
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
