//! The Hitachi SH-2 (the Sega 32X's processors).
//!
//! The encoding table is every instruction word as the disassembler (`sh2::disassemble`) prints it, so whatever it shows
//! assembles. An operand's expressions are evaluated and written the way the disassembler writes them, and the text is looked
//! up.
//!
//! Syntax: `mov.l @($10,r5),r6`, `mov.b @(r0,r1),r2`, `mov.l @r4+,r0`, `add #-4,r15`, `and #$F0,r0`, `mov.b r0,@($3,gbr)`,
//! `bt/s target`, `mov.l @(literal,pc),r1` with the literal's address, for which `mov.l literal,r1` is short.

use crate::cpu::{Encoded, Eval, Site};
use crate::text::split_top;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// Where the table's instructions stand; aligned, so a target's distance is the same as at any aligned address.
const BASE: u32 = 0x1000_0000;

struct Table {
    words: HashMap<String, u16>,
    mnemonics: HashSet<String>,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = Table {
            words: HashMap::new(),
            mnemonics: HashSet::new(),
        };
        for op in 0..=0xFFFFu16 {
            let (text, _) = sh2::disassemble::disassemble(&op.to_be_bytes(), BASE);
            if text.starts_with('.') {
                continue;
            }
            let mnemonic = text.split(' ').next().unwrap_or_default();
            if !t.mnemonics.contains(mnemonic) {
                t.mnemonics.insert(mnemonic.to_string());
            }
            t.words.entry(text).or_insert(op);
        }
        t
    })
}

pub fn is_mnemonic(word: &str) -> bool {
    table().mnemonics.contains(&word.to_ascii_lowercase())
}

fn is_register(text: &str) -> bool {
    matches!(text, "sr" | "gbr" | "vbr" | "mach" | "macl" | "pr" | "pc")
        || text
            .strip_prefix('r')
            .and_then(|n| n.parse::<u8>().ok().filter(|v| v.to_string() == n))
            .is_some_and(|n| n < 16)
}

/// The distance of a target from the instruction, as the table has it. `long`: counted from the longword PC is in.
fn relative(target: i64, site: &Site, long: bool, known: bool) -> String {
    let from = if long { site.addr & !3 } else { site.addr };
    let distance = if known {
        target as u32
    } else {
        // any place in reach will do in the first pass
        from.wrapping_add(4)
    }
    .wrapping_sub(from);
    format!("${:08x}", BASE.wrapping_add(distance))
}

pub fn encode(mnemonic: &str, operand: &str, site: &Site) -> Result<Encoded, String> {
    let mn = mnemonic.to_ascii_lowercase();
    if !table().mnemonics.contains(&mn) {
        return Err(format!("unknown SH-2 instruction \"{mnemonic}\""));
    }
    if site.addr & 1 != 0 {
        return Err(format!("{mnemonic} at an odd address"));
    }
    let ev = Eval::new(site);
    let hex_immediate = ["tst", "and", "xor", "or"]
        .iter()
        .any(|l| mn == *l || mn.strip_suffix(".b") == Some(l));
    let branch = matches!(mn.as_str(), "bra" | "bsr" | "bt" | "bf" | "bt/s" | "bf/s");
    let long = matches!(mn.as_str(), "mov.l" | "mova");
    let mut parts = Vec::new();
    let operands: Vec<&str> = if operand.trim().is_empty() {
        Vec::new()
    } else {
        split_top(operand)
    };
    // an address in a branch or a PC-relative load, for the messages
    let mut target = None;
    for part in &operands {
        let t = part.trim();
        let lower: String = t
            .to_ascii_lowercase()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let bare = lower.trim_start_matches(['@', '-']).trim_end_matches('+');
        if is_register(bare) {
            parts.push(lower);
        } else if let Some(imm) = t.strip_prefix('#') {
            let v = ev.value(imm)?;
            parts.push(if hex_immediate {
                if !(-128..=255).contains(&v) {
                    return Err(format!("immediate value {v} does not fit in a byte"));
                }
                format!("#${:x}", v & 0xFF)
            } else {
                let range = if mn == "trapa" { 0..=255 } else { -128..=127 };
                if !range.contains(&v) {
                    return Err(format!(
                        "immediate value {v} is outside {}..{} (load it from a literal: mov.l label,rn)",
                        range.start(),
                        range.end()
                    ));
                }
                format!("#{v}")
            });
        } else if let Some(inner) = t
            .strip_prefix('@')
            .and_then(|r| r.trim().strip_prefix('('))
            .and_then(|r| r.strip_suffix(')'))
        {
            let [first, base] = split_top(inner)[..] else {
                return Err(format!("bad operand \"{t}\""));
            };
            let first_lower = first.trim().to_ascii_lowercase();
            let base = base.trim().to_ascii_lowercase();
            if first_lower == "r0" {
                parts.push(format!("@(r0,{base})"));
            } else {
                let v = ev.value(first)?;
                if base == "pc" {
                    target = Some(v);
                    let known = !ev.unresolved.get();
                    parts.push(format!("@({},pc)", relative(v, site, long, known)));
                } else {
                    parts.push(format!("@(${v:x},{base})"));
                }
            }
        } else {
            let v = ev.value(t)?;
            target = Some(v);
            let known = !ev.unresolved.get();
            let to = relative(v, site, long, known);
            parts.push(if branch { to } else { format!("@({to},pc)") });
        }
    }
    let key = if parts.is_empty() {
        mn.clone()
    } else {
        format!("{mn} {}", parts.join(","))
    };
    match table().words.get(&key) {
        Some(op) => Ok(Encoded {
            bytes: op.to_be_bytes().to_vec(),
            unresolved: ev.unresolved.get(),
        }),
        None => Err(match target {
            Some(v) if branch => {
                format!("{mnemonic}: the branch target ${v:X} is odd or out of reach")
            }
            Some(v) => format!(
                "{mnemonic} {operand}: ${v:X} must come after the instruction, aligned to its size and within reach"
            ),
            None => format!(
                "{mnemonic} {operand}: no such instruction form (or a displacement that is too large or not a multiple of the size)"
            ),
        }),
    }
}
