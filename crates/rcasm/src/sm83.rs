//! The SM83, the Game Boy's processor.
//!
//! Like the Z80 back end, the encoding table is built once by *enumerating the disassembler*
//! (`sm83::disassemble`), so every instruction the debugger shows assembles and the two cannot drift apart. Keys are
//! lower case, as the disassembler writes them. RGBDS's square brackets and `hli`/`hld` are read too.

use crate::cpu::{Encoded, Eval, Site};
use crate::text::split_top;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    /// An immediate byte.
    N,
    /// A 16-bit value, low byte first.
    Nn,
    /// An address in the last page, written whole (`$ff40`) or as its low byte.
    High,
    /// A signed byte added to the stack pointer.
    S,
    /// A relative jump target, given as an absolute address.
    E,
}

impl Slot {
    fn key(self) -> &'static str {
        match self {
            Slot::N => "n",
            Slot::Nn => "nn",
            Slot::High => "high",
            Slot::S => "s",
            Slot::E => "e",
        }
    }
}

struct Template {
    /// The opcode, with the prefix if it has one; the slot's bytes follow.
    bytes: Vec<u8>,
    slot: Option<Slot>,
}

/// The operand bytes the table is made with, and how each slot shows them at [`SCAN_ADDR`].
const FILL: [u8; 2] = [0x11, 0x22];
const SCAN_ADDR: u16 = 0x8000;
const SHOWN: [(&str, Slot); 6] = [
    ("$2211", Slot::Nn),
    ("$ff11", Slot::High),
    ("$8013", Slot::E),
    ("$11", Slot::N),
    ("+17", Slot::S),
    (",17", Slot::S),
];

fn table() -> &'static HashMap<String, Template> {
    static TABLE: OnceLock<HashMap<String, Template>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let plain = (0..=255u8).filter(|op| *op != 0xCB).map(|op| vec![op]);
        let prefixed = (0..=255u8).map(|op| vec![0xCB, op]);
        let mut table = HashMap::new();
        for opcode in plain.chain(prefixed) {
            let (text, len) =
                sm83::disassemble::disassemble_at(&[&opcode[..], &FILL].concat(), SCAN_ADDR);
            if text.starts_with('.') {
                continue; // no instruction
            }
            let found = SHOWN.iter().find(|(shown, _)| text.contains(shown));
            let (key, slot) = match found {
                Some((shown, slot)) => {
                    let sign = &shown[..usize::from(*slot == Slot::S)];
                    let shape = format!("{sign}{}", slot.key());
                    (text.replace(shown, &shape), Some(*slot))
                }
                None => (text, None),
            };
            let mut bytes = opcode;
            if slot.is_none() {
                bytes.resize(len, 0); // `stop` has a second byte, which nothing reads
            }
            table.entry(key).or_insert(Template { bytes, slot });
        }
        table
    })
}

pub fn is_mnemonic(word: &str) -> bool {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    let set = SET.get_or_init(|| {
        table()
            .keys()
            .filter_map(|k| k.split_whitespace().next())
            .chain(["ldi", "ldd"])
            .collect()
    });
    set.contains(word.to_ascii_lowercase().as_str())
}

/// One way an operand can be read: its text in the table key and the value it carries, if any.
type Alt = (String, Option<i64>);

fn is_register(word: &str) -> bool {
    matches!(
        word,
        "a" | "b"
            | "c"
            | "d"
            | "e"
            | "h"
            | "l"
            | "af"
            | "bc"
            | "de"
            | "hl"
            | "sp"
            | "nz"
            | "z"
            | "nc"
    )
}

/// The inside of `( )` or `[ ]` when the pair holds the whole operand.
fn inside(part: &str) -> Option<&str> {
    let (open, close) = match part.chars().next()? {
        '(' => ('(', ')'),
        '[' => ('[', ']'),
        _ => return None,
    };
    let mut depth = 0;
    for (i, c) in part.char_indices() {
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return (i + 1 == part.len()).then(|| part[1..i].trim());
            }
        }
    }
    None
}

fn alternatives(part: &str, ev: &Eval) -> Result<Vec<Alt>, String> {
    let lower = part.to_ascii_lowercase();
    let fixed = |text: &str| Ok(vec![(text.to_string(), None)]);
    if is_register(&lower) {
        return fixed(&lower);
    }
    if let Some(inner) = inside(part) {
        let name: String = inner
            .to_ascii_lowercase()
            .split_whitespace()
            .collect::<String>();
        match name.as_str() {
            "hl" | "bc" | "de" | "hl+" | "hl-" => return fixed(&format!("({name})")),
            "hli" => return fixed("(hl+)"),
            "hld" => return fixed("(hl-)"),
            "c" => return fixed("($ff00+c)"),
            _ => {}
        }
        if let Some((base, last)) = inner.rsplit_once('+')
            && last.trim().eq_ignore_ascii_case("c")
        {
            let v = ev.value(base)?;
            if v != 0xFF00 && !ev.unresolved.get() {
                return Err(format!("\"{part}\": only $FF00 can be added to C"));
            }
            return fixed("($ff00+c)");
        }
        let v = Some(ev.value(inner)?);
        return Ok(vec![("(nn)".to_string(), v), ("(high)".to_string(), v)]);
    }
    if let Some(rest) = lower.strip_prefix("sp")
        && rest.trim_start().starts_with(['+', '-'])
    {
        return Ok(vec![("sp+s".to_string(), Some(ev.value(&part[2..])?))]);
    }
    let v = ev.value(part)?;
    let mut all: Vec<Alt> = ["n", "nn", "s", "e"]
        .map(|k| (k.to_string(), Some(v)))
        .to_vec();
    // the bit of BIT, RES and SET, and RST's address
    all.extend([(format!("{v}"), None), (format!("${v:02x}"), None)]);
    Ok(all)
}

pub fn encode(mnemonic: &str, operand: &str, site: &Site) -> Result<Encoded, String> {
    let mut mn = mnemonic.to_ascii_lowercase();
    let ev = Eval::new(site);
    let mut parts: Vec<String> = split_top(operand).iter().map(|p| p.to_string()).collect();
    // `ldi a,(hl)` is `ld a,(hl+)`
    if let Some(step) = match mn.as_str() {
        "ldi" => Some("(hl+)"),
        "ldd" => Some("(hl-)"),
        _ => None,
    } {
        let Some(hl) = parts
            .iter_mut()
            .find(|p| inside(p).is_some_and(|i| i.eq_ignore_ascii_case("hl")))
        else {
            return Err(format!("{mnemonic} needs (hl)"));
        };
        *hl = step.to_string();
        mn = "ld".to_string();
    }
    let mut keys: Vec<Vec<Alt>> = vec![Vec::new()];
    for part in &parts {
        let alts = alternatives(part, &ev)?;
        keys = keys
            .iter()
            .flat_map(|k| {
                alts.iter()
                    .map(|a| [&k[..], std::slice::from_ref(a)].concat())
            })
            .collect();
    }
    let accumulator = matches!(
        mn.as_str(),
        "add" | "adc" | "sub" | "sbc" | "and" | "xor" | "or" | "cp"
    );
    for key in &keys {
        let value = key.iter().find_map(|(_, v)| *v);
        let names: Vec<&str> = key.iter().map(|(t, _)| t.as_str()).collect();
        let list = names.join(",");
        let mut spellings = vec![list.clone()];
        if accumulator {
            // the accumulator may be written or left out
            spellings.push(format!("a,{list}"));
            spellings.extend(list.strip_prefix("a,").map(str::to_string));
        }
        if mn == "jp" && list == "(hl)" {
            spellings.push("hl".to_string());
        }
        for s in spellings {
            if let Some(t) = table().get(format!("{mn} {s}").trim_end()) {
                return fill(t, value, site, ev.unresolved.get());
            }
        }
    }
    Err(format!("not an SM83 instruction: {mnemonic} {operand}")
        .trim()
        .to_string())
}

fn fill(
    template: &Template,
    value: Option<i64>,
    site: &Site,
    unresolved: bool,
) -> Result<Encoded, String> {
    let mut bytes = template.bytes.clone();
    if let Some(slot) = template.slot {
        let v = value.ok_or("an operand without a value")?;
        let check = |ok: bool, what: &str| {
            if ok {
                Ok(())
            } else {
                Err(format!("{v} {what}"))
            }
        };
        match slot {
            Slot::N => {
                check((-128..=255).contains(&v), "does not fit in a byte")?;
                bytes.push(v as u8);
            }
            Slot::Nn => {
                check((-32768..=65535).contains(&v), "does not fit in 16 bits")?;
                bytes.extend((v as u16).to_le_bytes());
            }
            Slot::High => {
                let ok = (0..=0xFF).contains(&v) || (0xFF00..=0xFFFF).contains(&v);
                check(ok, "is outside $FF00-$FFFF, all LDH can reach")?;
                bytes.push(v as u8);
            }
            Slot::S => {
                check((-128..=127).contains(&v), "is outside -128..127")?;
                bytes.push(v as u8);
            }
            Slot::E => {
                let offset = if unresolved && !site.strict {
                    0
                } else {
                    v - (i64::from(site.addr) + 2)
                };
                if !(-128..=127).contains(&offset) {
                    return Err(format!(
                        "relative jump target ${v:04X} is out of range from ${:04X} (offset {offset})",
                        site.addr
                    ));
                }
                bytes.push(offset as u8);
            }
        }
    }
    Ok(Encoded { bytes, unresolved })
}
