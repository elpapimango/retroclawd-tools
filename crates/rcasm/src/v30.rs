//! The NEC V30 and V35, in NEC's syntax: `mov aw,[bw+ix+$12]`, `add byte [$1234],$05`, `mov aw,ds1:[iy]`, `rep movbkw`,
//! `ds1: movbkb`, `br short target`, `br far $1000:$0000`.
//!
//! The encoding table is every instruction as the disassembler (`v30::disassemble`) prints it with its constants replaced by
//! their sizes, so whatever it shows assembles. An operand is brought into the same shape and looked up; where a constant
//! could have several (`1`, a byte, a word), they are tried from the smallest.
//!
//! A label is an address in the 1 MiB the processor sees. A branch goes by the distance; where a word is wanted, the label
//! has to be below 64 KiB, or be cut down by the program (`label & $FFFF`).

use crate::cpu::{Encoded, Eval, Site, is_wide_literal};
use crate::text::split_top;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq)]
enum Slot {
    Byte,
    Word,
    /// The distance to a branch target.
    Short,
    Near,
}

struct Form {
    bytes: Vec<u8>,
    /// In the order of the text, with their places.
    slots: Vec<(Slot, usize)>,
}

struct Table {
    forms: HashMap<String, Form>,
    mnemonics: HashSet<String>,
}

const BASE: u16 = 0x8000;
/// Stands for the constants of an instruction; no register field gives such a number, and no two pairs are the same.
const FILL: [u8; 6] = [0x41, 0x52, 0x43, 0x54, 0x45, 0x56];

const SEGMENTS: [(&str, u8); 4] = [("ds1", 0x26), ("ps", 0x2E), ("ss", 0x36), ("ds0", 0x3E)];
const REPEATS: [(&str, u8); 7] = [
    ("repnc", 0x64),
    ("repc", 0x65),
    ("repne", 0xF2),
    ("repnz", 0xF2),
    ("rep", 0xF3),
    ("repe", 0xF3),
    ("repz", 0xF3),
];

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = Table {
            forms: HashMap::new(),
            mnemonics: HashSet::new(),
        };
        let one = (0..=255u8).map(|op| vec![op]);
        for start in one.chain((0..=255u8).map(|op| vec![0x0F, op])) {
            if prefix_name(start[0]).is_some() {
                continue;
            }
            if has_modrm(&start) {
                for m in 0..=255u8 {
                    t.add(&[&start[..], &[m]].concat());
                }
            } else {
                t.add(&start);
                // the byte behind the packed decimal conversions is a ten
                t.add(&[&start[..], &[10]].concat());
            }
        }
        t
    })
}

/// Whether a ModR/M byte follows.
fn has_modrm(opcode: &[u8]) -> bool {
    match opcode {
        [0x0F, op] => {
            matches!(
                op,
                0x10..=0x1F | 0x28 | 0x2A | 0x2D | 0x31 | 0x33 | 0x39 | 0x3B | 0x94 | 0x95
            )
        }
        [op, ..] => {
            *op < 0x40 && op & 7 < 4
                || matches!(op, 0x62 | 0x66 | 0x67 | 0x69 | 0x6B | 0x80..=0x8F | 0xC0 | 0xC1 | 0xC4..=0xC7)
                || matches!(op, 0xD0..=0xD3 | 0xD8..=0xDF | 0xF6 | 0xF7 | 0xFE | 0xFF)
        }
        [] => false,
    }
}

impl Table {
    /// Adds the instruction that begins with `start`.
    fn add(&mut self, start: &[u8]) {
        let bytes = [start, &FILL].concat();
        let (text, length) = v30::disassemble::disassemble(&bytes, BASE);
        if text.starts_with('.') || length < start.len() {
            return;
        }
        let after = BASE.wrapping_add(length as u16);
        let constants = &bytes[start.len()..length];
        let mut key = String::new();
        let mut slots = Vec::new();
        let mut rest = text.as_str();
        while let Some(at) = rest.find('$') {
            let digits = &rest[at + 1..];
            let n = digits
                .find(|c: char| !c.is_ascii_hexdigit())
                .unwrap_or(digits.len());
            let value = u16::from_str_radix(&digits[..n], 16).unwrap_or(0);
            let pair = |i: usize| {
                let b = constants.get(i..i + 2)?;
                Some(u16::from_le_bytes([b[0], b[1]]))
            };
            let slot = (0..constants.len()).find_map(|i| {
                let byte = u16::from(constants[i]);
                let slot = if n == 2 && value == byte {
                    Slot::Byte
                } else if n == 4 && pair(i) == Some(value) {
                    Slot::Word
                } else if n == 4 && value == after.wrapping_add(byte) {
                    Slot::Short
                } else if n == 4 && pair(i).is_some_and(|d| value == after.wrapping_add(d)) {
                    Slot::Near
                } else {
                    return None;
                };
                Some((slot, start.len() + i))
            });
            key += &rest[..at];
            match slot {
                Some(s) => {
                    slots.push(s);
                    key += mark(s.0);
                }
                // part of the opcode (`fpo1 $07,...`)
                None => key += &rest[at..at + 1 + n],
            }
            rest = &digits[n..];
        }
        key += rest;
        let mnemonic = key.split(' ').next().unwrap_or_default();
        if !self.mnemonics.contains(mnemonic) {
            self.mnemonics.insert(mnemonic.to_string());
        }
        self.forms.entry(key).or_insert(Form {
            bytes: bytes[..length].to_vec(),
            slots,
        });
    }
}

/// How a constant stands in a key of the table.
fn mark(slot: Slot) -> &'static str {
    match slot {
        Slot::Byte => "#1",
        Slot::Word => "#2",
        Slot::Short => "@1",
        Slot::Near => "@2",
    }
}

fn prefix_name(byte: u8) -> Option<&'static str> {
    if byte == 0xF0 {
        return Some("buslock");
    }
    let named =
        |list: &'static [(&str, u8)]| list.iter().find(|(_, b)| *b == byte).map(|(n, _)| *n);
    named(&SEGMENTS).or_else(|| named(&REPEATS))
}

/// The byte of a prefix that stands in front of an instruction (`rep`, `buslock`, `ds1:`).
fn prefix(word: &str) -> Option<u8> {
    if word == "buslock" {
        return Some(0xF0);
    }
    if let Some(segment) = word.strip_suffix(':') {
        return self::segment(segment);
    }
    REPEATS.iter().find(|(n, _)| *n == word).map(|(_, b)| *b)
}

fn segment(name: &str) -> Option<u8> {
    SEGMENTS.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

/// Whether `word` with a colon behind it is a segment prefix and not a label.
pub fn is_segment(word: &str) -> bool {
    segment(&word.to_ascii_lowercase()).is_some()
}

pub fn is_mnemonic(word: &str) -> bool {
    let word = word.to_ascii_lowercase();
    prefix(&word).is_some() || table().mnemonics.contains(&word)
}

fn is_keyword(text: &str) -> bool {
    matches!(
        text,
        "aw" | "bw"
            | "cw"
            | "dw"
            | "sp"
            | "bp"
            | "ix"
            | "iy"
            | "al"
            | "ah"
            | "bl"
            | "bh"
            | "cl"
            | "ch"
            | "dl"
            | "dh"
            | "psw"
            | "cy"
            | "dir"
            | "r"
    ) || segment(text).is_some()
}

/// One way to read an operand: its part of the key, and the values of its constants.
#[derive(Clone, Default)]
struct Reading {
    key: String,
    values: Vec<i64>,
}

fn reading(key: impl Into<String>, values: &[i64]) -> Reading {
    Reading {
        key: key.into(),
        values: values.to_vec(),
    }
}

/// `[bw+ix+displacement]`: the registers in the order the table has them, and what is left as one expression.
fn memory(inside: &str, ev: &Eval, force_wide: bool) -> Result<Vec<Reading>, String> {
    let mut depth = 0;
    let mut starts = vec![0];
    for (i, c) in inside.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            '+' | '-' if depth == 0 => starts.push(i),
            _ => {}
        }
    }
    starts.push(inside.len());
    let (mut base, mut index) = (None, None);
    let mut rest = String::new();
    for w in starts.windows(2) {
        let term = &inside[w[0]..w[1]];
        let name = term.trim_start_matches('+').trim().to_ascii_lowercase();
        let place = match name.as_str() {
            "bw" | "bp" => &mut base,
            "ix" | "iy" => &mut index,
            _ => {
                rest += term;
                continue;
            }
        };
        if place.replace(name).is_some() {
            return Err(format!("[{inside}]: two registers that cannot be added"));
        }
    }
    let registers: Vec<String> = base.into_iter().chain(index).collect();
    let registers = registers.join("+");
    let rest = rest.trim().trim_start_matches('+').trim();
    if rest.is_empty() {
        if registers.is_empty() {
            return Err("an empty address".to_string());
        }
        // `[bp]` alone has no encoding without a displacement
        return Ok(vec![
            reading(format!("[{registers}]"), &[]),
            reading(format!("[{registers}+#1]"), &[0]),
        ]);
    }
    let v = ev.value(rest)?;
    if !(-0x8000..=0xFFFF).contains(&v) {
        return Err(format!("the offset {v} does not fit in 16 bits"));
    }
    if registers.is_empty() {
        return Ok(vec![reading("[#2]", &[v])]);
    }
    let mut readings = Vec::new();
    if (-128..=127).contains(&v) && !force_wide && !ev.unresolved.get() && !is_wide_literal(rest) {
        readings.push(reading(format!("[{registers}+#1]"), &[v]));
    }
    readings.push(reading(format!("[{registers}+#2]"), &[v]));
    Ok(readings)
}

/// Every way to read an operand, and the segment prefix it needs.
fn operand(text: &str, ev: &Eval, force_wide: bool) -> Result<(Vec<Reading>, Option<u8>), String> {
    let t = text.trim();
    let lower = t.to_ascii_lowercase();
    if is_keyword(&lower) {
        return Ok((vec![reading(lower, &[])], None));
    }
    for word in ["byte", "word", "short", "far"] {
        if let Some(rest) = lower.strip_prefix(word)
            && rest.starts_with([' ', '\t', '['])
        {
            let (mut readings, segment) = operand(&t[word.len()..], ev, force_wide)?;
            for r in &mut readings {
                r.key.insert_str(0, &format!("{word} "));
            }
            return Ok((readings, segment));
        }
    }
    if let Some((before, after)) = t.split_once(':') {
        if let Some(byte) = segment(&before.trim().to_ascii_lowercase()) {
            let (readings, inner) = operand(after, ev, force_wide)?;
            if inner.is_some() || !after.trim().starts_with('[') {
                return Err(format!("bad operand \"{t}\""));
            }
            return Ok((readings, Some(byte)));
        }
        let values = [ev.value(before)?, ev.value(after)?];
        return Ok((vec![reading("#2:#2", &values)], None));
    }
    if let Some(inside) = t.strip_prefix('[') {
        let inside = inside
            .strip_suffix(']')
            .ok_or_else(|| format!("bad operand \"{t}\": ] expected"))?;
        return Ok((memory(inside, ev, force_wide)?, None));
    }
    let v = ev.value(t)?;
    let mut readings = Vec::new();
    // `$01` asks for the encoding with a constant, `1` takes the one that has it in the opcode
    if !t.starts_with('$') {
        readings.push(reading(v.to_string(), &[]));
    }
    readings.push(reading(format!("${v:02x}"), &[]));
    for slot in [Slot::Byte, Slot::Word, Slot::Short, Slot::Near] {
        readings.push(reading(mark(slot), &[v]));
    }
    Ok((readings, None))
}

pub fn encode(mnemonic: &str, operands: &str, site: &Site) -> Result<Encoded, String> {
    let mn = mnemonic.to_ascii_lowercase();
    if let Some(byte) = prefix(&mn) {
        let text = operands.trim();
        let (word, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        let mut encoded = Encoded {
            bytes: vec![],
            unresolved: false,
        };
        if !word.is_empty() {
            let next = Site {
                addr: site.addr + 1,
                ..*site
            };
            encoded = encode(word, rest, &next)?;
        }
        encoded.bytes.insert(0, byte);
        return Ok(encoded);
    }
    if !table().mnemonics.contains(&mn) {
        return Err(format!("unknown V30 instruction \"{mnemonic}\""));
    }
    let ev = Eval::new(site);
    let mut forms = vec![reading(mn.clone(), &[])];
    let mut prefix = None;
    for (n, part) in split_top(operands).into_iter().enumerate() {
        let (readings, segment) = operand(part, &ev, site.force_wide)?;
        prefix = prefix.or(segment);
        let separator = if n == 0 { ' ' } else { ',' };
        forms = forms
            .iter()
            .flat_map(|f| {
                readings.iter().map(move |r| Reading {
                    key: format!("{}{separator}{}", f.key, r.key),
                    values: [&f.values[..], &r.values].concat(),
                })
            })
            .collect();
    }
    let known = !ev.unresolved.get();
    let mut problem = None;
    for f in &forms {
        let Some(form) = table().forms.get(&f.key) else {
            continue;
        };
        match fill(
            form,
            &f.values,
            site.addr + u32::from(prefix.is_some()),
            known,
        ) {
            Ok(mut bytes) => {
                if let Some(p) = prefix {
                    bytes.insert(0, p);
                }
                return Ok(Encoded {
                    bytes,
                    unresolved: !known,
                });
            }
            Err(e) => problem = problem.or(Some(e)),
        }
    }
    Err(match problem {
        Some(e) => format!("{mnemonic} {operands}: {e}"),
        None if operands.contains('[')
            && !operands.contains("byte")
            && !operands.contains("word") =>
        {
            format!(
                "{mnemonic} {operands}: no such instruction form (or say the size: byte [...] or word [...])"
            )
        }
        None => format!("{mnemonic} {operands}: no such instruction form"),
    })
}

/// The bytes of a form with its constants put in.
fn fill(form: &Form, values: &[i64], addr: u32, known: bool) -> Result<Vec<u8>, String> {
    let mut bytes = form.bytes.clone();
    let after = i64::from(addr) + bytes.len() as i64;
    for (&(slot, at), &value) in form.slots.iter().zip(values) {
        // in the first pass a target that is not known yet is in reach
        let distance = if known { value - after } else { 0 };
        let (v, range) = match slot {
            Slot::Byte => (value, -0x80..=0xFF),
            Slot::Word => (value, -0x8000..=0xFFFF),
            Slot::Short => (distance, -0x80..=0x7F),
            Slot::Near => (distance, -0x8000..=0x7FFF),
        };
        if !range.contains(&v) {
            return Err(match slot {
                Slot::Byte => format!("{v} does not fit in a byte"),
                Slot::Word => format!("{v} does not fit in a word"),
                _ => format!(
                    "the target is {v} bytes away, outside {}..{}",
                    range.start(),
                    range.end()
                ),
            });
        }
        let v = (v as u16).to_le_bytes();
        let size = if matches!(slot, Slot::Byte | Slot::Short) {
            1
        } else {
            2
        };
        bytes[at..at + size].copy_from_slice(&v[..size]);
    }
    Ok(bytes)
}
