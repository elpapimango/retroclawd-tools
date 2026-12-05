//! The PC Engine CD-ROM target: HuC6280 code on a data track (`.iso`, 2048-byte records) that the System Card boots.
//!
//! What the System Card needs (observed 2026-12-05 by booting generated discs in retroclawd with all five System Card ROMs, 1.0 to 3.0 US,
//! and by changing single bytes; a disc with any one byte of the first two records changed fails):
//!
//! * record 0 is the licence notice, 1237 bytes of Shift-JIS text, then zeros;
//! * record 1 is the IPL information: bytes 0-2 the first record of the program (big endian), 3 its record count, 4-5 the load address and
//!   6-7 the execute address (little endian), 8-12 the banks for MPR2-MPR6 counted from `$80`, 13 the opening mode, `$20-$69` 74 bytes of
//!   licence text ("PC Engine CD-ROM SYSTEM", the copyright line); the rest is free;
//! * the program follows from record 2; the BIOS loads it to RAM at the load address and jumps to the execute address.
//!
//! The notice and the licence text are the BIOS's own: they are the last 1311 bytes of every System Card ROM, and the BIOS compares them with
//! what the disc holds. They are not copied into this tool: the layout names a System Card ROM (`options.system_card`) and they are read from
//! it. The program lives in RAM `$4000-$DFFF` (MPR2-MPR6 map banks `$80-$84`), at most 40 KB.

use crate::Build;
use crate::layout::{self, Layout};
use rcasm::{Cpu, SymbolStyle};
use std::fmt::Write;
use std::path::{Path, PathBuf};

const RECORD: usize = 2048;
const NOTICE_LEN: usize = 1237;
const TEXT_LEN: usize = 74;
const TAIL_LEN: usize = NOTICE_LEN + TEXT_LEN;
const RAM_START: u32 = 0x4000;
const RAM_END: u32 = 0xE000;

fn resolve(base: &Path, p: &str) -> PathBuf {
    if Path::new(p).is_absolute() {
        PathBuf::from(p)
    } else {
        base.join(p)
    }
}

/// The licence notice and the IPL text from a System Card ROM.
///
/// # Errors
/// The file is too short or does not end with the text the System Cards end with.
pub fn card_tail(rom: &[u8]) -> Result<(&[u8], &[u8]), String> {
    if rom.len() < TAIL_LEN {
        return Err("the file is too short to be a System Card".to_string());
    }
    let tail = &rom[rom.len() - TAIL_LEN..];
    let (notice, text) = tail.split_at(NOTICE_LEN);
    if !text.starts_with(b"PC Engine CD-ROM SYSTEM") || notice[..2] != [0x82, 0xB1] {
        return Err(
            "the file does not end with the System Card's licence notice and \"PC Engine CD-ROM SYSTEM\" text (is it a System Card ROM?)"
                .to_string(),
        );
    }
    Ok((notice, text))
}

pub fn build(
    layout: &Layout,
    base: &Path,
    output: &Path,
    cli_defines: &[(String, i64)],
) -> Result<Build, String> {
    let ext = output
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "iso" {
        return Err(format!(
            "{}: a PC Engine CD data track is written as .iso (2048-byte records)",
            output.display()
        ));
    }
    if !layout.region.is_empty() || !layout.reserve.is_empty() {
        return Err("regions and reserves are not used by the PC Engine CD target".to_string());
    }
    let card_path = layout.options.system_card.as_ref().ok_or_else(|| {
        "options.system_card: name a System Card ROM; the BIOS only boots a disc that carries its licence text, which is read from it".to_string()
    })?;
    let card_path = resolve(base, card_path);
    let card = std::fs::read(&card_path)
        .map_err(|e| format!("cannot read {}: {e}", card_path.display()))?;
    let (notice, text) = card_tail(&card).map_err(|e| format!("{}: {e}", card_path.display()))?;

    let mut sources = Vec::new();
    // (name, address, bytes)
    let mut pieces: Vec<(String, u32, Vec<u8>)> = Vec::new();
    for (n, input) in layout.input.iter().enumerate() {
        match (&input.asm, &input.bin, &input.prg, &input.symbols) {
            (Some(asm), None, None, None) => {
                if input.bank.is_some() || input.at.is_some() {
                    return Err(format!(
                        "input {}: the program is flat RAM: assembler sources choose their place with .org",
                        n + 1
                    ));
                }
                sources.extend(asm.list());
            }
            (None, Some(bin), None, None) => {
                let at = input.at.as_ref().ok_or_else(|| {
                    format!("input {}: bin \"{bin}\" needs \"at\" (its address)", n + 1)
                })?;
                let start = layout::address(at, &format!("input {} at", n + 1))?;
                let path = resolve(base, bin);
                let bytes = std::fs::read(&path)
                    .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
                pieces.push((bin.clone(), u32::from(start), bytes));
            }
            _ => {
                return Err(format!(
                    "input {}: the PC Engine CD target takes asm and bin inputs",
                    n + 1
                ));
            }
        }
    }
    let mut defines: Vec<(String, i64)> =
        layout.define.iter().map(|(k, v)| (k.clone(), *v)).collect();
    defines.extend(cli_defines.iter().cloned());

    let mut symbols: Vec<(String, i64)> = Vec::new();
    let mut symbols_text = String::new();
    if !sources.is_empty() {
        let mut text = String::new();
        for s in &sources {
            text.push_str(&format!(
                "    .include \"{}\"\n",
                resolve(base, s)
                    .display()
                    .to_string()
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
            ));
        }
        let opts = rcasm::Options {
            cpu: Some(Cpu::Huc6280),
            syntax: crate::syntax_of(layout)?,
            defines,
            include_dirs: vec![base.to_path_buf()],
            ..rcasm::Options::default()
        };
        let asm = rcasm::assemble("layout", &text, &opts, &rcasm::DiskFiles).map_err(|errors| {
            errors
                .iter()
                .map(|d| d.to_string())
                .collect::<Vec<_>>()
                .join("\n")
        })?;
        for s in &asm.segments {
            if s.bank != 0 {
                return Err(format!(
                    "code at ${:04X} is in .bank {}: the program is flat RAM, leave .bank out",
                    s.start, s.bank
                ));
            }
            pieces.push((
                format!("code at ${:04X}", s.start),
                s.start,
                s.bytes.clone(),
            ));
        }
        symbols = asm
            .symbols
            .iter()
            .map(|s| (s.name.clone(), s.value))
            .collect();
        symbols_text = rcasm::symbols_text(&asm, false, SymbolStyle::Rc);
    }
    pieces.retain(|p| !p.2.is_empty());
    if pieces.is_empty() {
        return Err("no program: give [[input]] asm = [\"main.asm\"]".to_string());
    }
    pieces.sort_by_key(|p| p.1);
    for p in &pieces {
        let end = p.1 + p.2.len() as u32;
        if p.1 < RAM_START || end > RAM_END {
            return Err(format!(
                "{} (${:04X}-${:04X}) is outside RAM $4000-$DFFF, where the System Card loads a program (MPR2-MPR6, banks $80-$84)",
                p.0,
                p.1,
                end - 1
            ));
        }
    }
    for pair in pieces.windows(2) {
        let end = pair[0].1 + pair[0].2.len() as u32;
        if pair[1].1 < end {
            return Err(format!(
                "{} (${:04X}-${:04X}) overlaps {} (from ${:04X})",
                pair[0].0,
                pair[0].1,
                end - 1,
                pair[1].0,
                pair[1].1
            ));
        }
    }
    let load = pieces[0].1;
    let last = pieces.last().map_or(load, |p| p.1 + p.2.len() as u32);
    let mut program = vec![layout.fill.unwrap_or(0); (last - load) as usize];
    for p in &pieces {
        let at = (p.1 - load) as usize;
        program[at..at + p.2.len()].copy_from_slice(&p.2);
    }
    let mut notes = Vec::new();
    let holes: usize = pieces
        .windows(2)
        .map(|w| (w[1].1 - (w[0].1 + w[0].2.len() as u32)) as usize)
        .sum();
    if holes > 0 {
        notes.push(format!(
            "{holes} bytes between the pieces are filled with ${:02X}",
            layout.fill.unwrap_or(0)
        ));
    }

    // The execute address: `entry` (a label or an address), else the label `start` or `reset`.
    let find = |names: &[&str]| -> Option<i64> {
        names.iter().find_map(|n| {
            symbols
                .iter()
                .find(|(s, _)| s.eq_ignore_ascii_case(n))
                .map(|(_, v)| *v)
        })
    };
    let entry = match &layout.entry {
        Some(layout::Value::Int(a)) => Some(*a),
        Some(layout::Value::Text(t)) => match find(&[t.as_str()]) {
            Some(v) => Some(v),
            None => Some(rc_common::parse_number(t).map_err(|_| {
                format!("entry \"{t}\" is neither a label of the sources nor an address")
            })?),
        },
        None => find(&["start", "reset"]),
    };
    let execute = match entry {
        Some(e) => e,
        None => {
            notes.push(format!(
                "no `entry`, `start` or `reset`: the program starts at its first byte, ${load:04X}"
            ));
            i64::from(load)
        }
    };
    let execute = u16::try_from(execute)
        .ok()
        .filter(|a| (u32::from(*a)) >= load && u32::from(*a) < last)
        .ok_or_else(|| {
            format!(
                "the entry {execute:#X} is not inside the program (${load:04X}-${:04X})",
                last - 1
            )
        })?;

    let records = program.len().div_ceil(RECORD);
    if records > 20 {
        return Err(format!(
            "the program is {} bytes: RAM $4000-$DFFF holds 40960 (20 records)",
            program.len()
        ));
    }
    let mut image = vec![0u8; (2 + records) * RECORD];
    image[..NOTICE_LEN].copy_from_slice(notice);
    let ipl = &mut image[RECORD..2 * RECORD];
    ipl[0..3].copy_from_slice(&[0, 0, 2]);
    ipl[3] = records as u8;
    ipl[4..6].copy_from_slice(&(load as u16).to_le_bytes());
    ipl[6..8].copy_from_slice(&execute.to_le_bytes());
    ipl[8..13].copy_from_slice(&[0, 1, 2, 3, 4]);
    ipl[13] = 0;
    ipl[0x20..0x20 + TEXT_LEN].copy_from_slice(text);
    image[2 * RECORD..2 * RECORD + program.len()].copy_from_slice(&program);

    let mut map = String::new();
    for p in &pieces {
        let _ = writeln!(
            map,
            "${:04X}-${:04X}  {}",
            p.1,
            p.1 as usize + p.2.len() - 1,
            p.0
        );
    }
    let _ = writeln!(
        map,
        "load ${load:04X}, execute ${execute:04X}, {records} records from record 2; {} bytes in all",
        image.len()
    );
    Ok(Build {
        bytes: image,
        notes,
        map,
        symbols_text,
    })
}
