//! The Sega 32X target: a cartridge image (`.32x`) with the program of the 68000 and that of the two SH-2s.
//!
//! A source with a `.cpu sh2` line is an SH-2 source: all of them are assembled together. The others are the 68000's,
//! assembled together too. Raw binaries come in with `bin` and `at`. Every piece stands at an absolute address:
//!
//! * `$880000-$8FFFFF`, the 68000's fixed view of the first 512 KB of the cartridge: the program starts at `$880800`;
//! * `$02000000-$023FFFFF`, the SH-2s' view of the cartridge;
//! * `$06000000-$0603FFFF`, the SDRAM: the boot ROM of the master SH-2 copies it from the cartridge, where this tool puts it
//!   behind everything else. The labels `master` and `slave` are where the two processors start, `master_vbr` and
//!   `slave_vbr` their vector tables (default: the start of the SDRAM piece).
//!
//! The first `$800` bytes are written here: the 68000's two power-on vectors, a jump for each exception at `$200` (the BIOS's
//! vectors lead there) to the labels `ext`, `hint`, `vint`, `bus_error` ... as for the Mega Drive (`error`, or a loop,
//! for the ones without a label), the Mega Drive header at `$100` and the 32X header at `$3C0`.
//!
//! `$3F0-$7FF` is Sega's **initial program with the security code**, the same in every cartridge, which the 32X compares. This
//! tool does not contain it: `options.security` names a file with it, 1040 bytes or a cartridge image of your own. Without it
//! the area is zeros and the cartridge does not start.
//!
//! Facts: the 32X Hardware Manual (MAR-32), "Cartridge header" and "Boot ROM"; `$200 + 6 * n` and the reset vector `$3F0` are
//! read from cartridges and seen in the 68000's BIOS.

use crate::Build;
use crate::layout::{self, Layout};
use rcasm::m68k::{M68kOptions, assemble_m68k, symbols_text};
use std::fmt::Write;
use std::path::{Path, PathBuf};

const START: usize = 0x800;
const INITIAL: std::ops::Range<usize> = 0x3F0..START;
const FIXED: u32 = 0x88_0000;
const FIXED_LEN: u32 = 0x8_0000;
const SH2_CART: u32 = 0x0200_0000;
const CART_MAX: usize = 0x40_0000;
const SDRAM: u32 = 0x0600_0000;
const SDRAM_LEN: usize = 0x4_0000;

fn resolve(base: &Path, p: &str) -> PathBuf {
    if Path::new(p).is_absolute() {
        PathBuf::from(p)
    } else {
        base.join(p)
    }
}

fn put_text(image: &mut [u8], at: usize, len: usize, text: &str) {
    for i in 0..len {
        image[at + i] = text
            .as_bytes()
            .get(i)
            .copied()
            .filter(|c| (0x20..0x7F).contains(c))
            .unwrap_or(b' ');
    }
}

fn put_be32(out: &mut [u8], at: usize, v: u32) {
    out[at..at + 4].copy_from_slice(&v.to_be_bytes());
}

/// Whether a source is for the SH-2s: it says `.cpu sh2`.
pub fn is_sh2(path: &Path) -> Result<bool, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).lines().any(|l| {
        let mut words = l.split(';').next().unwrap_or("").split_whitespace();
        words.next().is_some_and(|w| w.eq_ignore_ascii_case(".cpu"))
            && words
                .next()
                .and_then(rcasm::Cpu::parse)
                .is_some_and(|c| c == rcasm::Cpu::Sh2)
    }))
}

/// One source that includes `paths` in order.
pub(crate) fn include_all(paths: &[PathBuf]) -> String {
    paths.iter().fold(String::new(), |mut text, p| {
        let p = p.display().to_string();
        let _ = writeln!(
            text,
            "    .include \"{}\"",
            p.replace('\\', "\\\\").replace('"', "\\\"")
        );
        text
    })
}

fn joined<D: ToString>(diags: &[D]) -> String {
    diags
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The initial program in a file: itself, or `$3F0-$7FF` of a 32X cartridge.
fn initial_program(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.len() == INITIAL.len() {
        return Some(bytes);
    }
    let cart = bytes.get(0x3C0..0x3D0)? == b"MARS CHECK MODE ";
    cart.then(|| bytes.get(INITIAL)).flatten()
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
    if !matches!(ext.as_str(), "32x" | "bin") {
        return Err(format!(
            "{}: a 32X cartridge is written as .32x or .bin",
            output.display()
        ));
    }
    if !layout.region.is_empty() || !layout.reserve.is_empty() {
        return Err(
            "regions and reserves are not used for the 32X: the sources place their code with .org"
                .to_string(),
        );
    }
    let o = &layout.options;
    let defines: Vec<(String, i64)> = layout
        .define
        .iter()
        .map(|(k, v)| (k.clone(), *v))
        .chain(cli_defines.iter().cloned())
        .collect();

    let mut pieces: Vec<(String, u32, Vec<u8>)> = Vec::new();
    let (mut main, mut sh2): (Vec<PathBuf>, Vec<PathBuf>) = (Vec::new(), Vec::new());
    for (n, input) in layout.input.iter().enumerate() {
        match (&input.asm, &input.bin) {
            (Some(list), None) => {
                for path in list.list().iter().map(|s| resolve(base, s)) {
                    if is_sh2(&path)? {
                        sh2.push(path);
                    } else {
                        main.push(path);
                    }
                }
            }
            (None, Some(bin)) => {
                let at = input
                    .at
                    .as_ref()
                    .ok_or_else(|| format!("input {}: bin \"{bin}\" needs \"at\"", n + 1))?;
                let at = layout::number(at).map_err(|e| format!("input {} at: {e}", n + 1))?;
                let at = u32::try_from(at)
                    .map_err(|_| format!("input {} at: {at:#X} is not an address", n + 1))?;
                let path = resolve(base, bin);
                let bytes = std::fs::read(&path)
                    .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
                pieces.push((bin.clone(), at, bytes));
            }
            _ => {
                return Err(format!(
                    "input {}: the 32X target takes asm and bin inputs",
                    n + 1
                ));
            }
        }
    }
    if main.is_empty() || sh2.is_empty() {
        return Err(format!(
            "no program for the {}: the 32X needs a 68000 source (`.org $880800`) and an SH-2 source (`.cpu sh2`)",
            if main.is_empty() { "68000" } else { "SH-2s" }
        ));
    }

    let asm = assemble_m68k(
        "layout",
        &include_all(&main),
        &M68kOptions {
            include_dirs: vec![base.to_path_buf()],
            defines: defines.clone(),
            ..M68kOptions::default()
        },
        &rcasm::DiskFiles,
    )
    .map_err(|e| joined(&e))?;
    pieces.push(("68000 program".to_string(), asm.origin, asm.image()));
    let mut symbols = symbols_text(&asm, false);
    let main_label = |name: &str| {
        asm.symbols
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
            .map(|s| s.value as u32)
    };

    let opts = rcasm::Options {
        cpu: Some(rcasm::Cpu::Sh2),
        defines,
        include_dirs: vec![base.to_path_buf()],
        ..rcasm::Options::default()
    };
    let sub = rcasm::assemble("layout", &include_all(&sh2), &opts, &rcasm::DiskFiles)
        .map_err(|e| joined(&e))?;
    for s in &sub.segments {
        pieces.push(("SH-2 program".to_string(), s.start, s.bytes.clone()));
    }
    symbols.push_str(&rcasm::symbols_text(&sub, false, rcasm::SymbolStyle::Rc));
    let sub_label = |name: &str| {
        sub.symbols
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
            .map(|s| s.value as u32)
    };
    let need = |name: &str| {
        sub_label(name).ok_or_else(|| {
            format!("no label `{name}` in the SH-2 sources: that processor starts there")
        })
    };
    let (master, slave) = (need("master")?, need("slave")?);

    // where the pieces go: the cartridge, or the SDRAM block copied from it
    let fill = layout.fill.unwrap_or(0xFF);
    let mut rom: Vec<u8> = vec![0; START];
    let mut covered = vec![true; START];
    let mut sdram: Vec<u8> = Vec::new();
    let mut sdram_covered: Vec<bool> = Vec::new();
    let sdram_start = pieces
        .iter()
        .filter(|p| (SDRAM..SDRAM + SDRAM_LEN as u32).contains(&p.1))
        .map(|p| p.1 & !3)
        .min()
        .unwrap_or(SDRAM);
    let mut map = String::new();
    for (name, at, bytes) in &pieces {
        let end = *at as usize + bytes.len();
        let (to, seen, offset, pad) = if (FIXED..FIXED + FIXED_LEN).contains(at)
            && end <= (FIXED + FIXED_LEN) as usize
        {
            (&mut rom, &mut covered, (at - FIXED) as usize, fill)
        } else if (SH2_CART..SH2_CART + CART_MAX as u32).contains(at)
            && end <= SH2_CART as usize + CART_MAX
        {
            (&mut rom, &mut covered, (at - SH2_CART) as usize, fill)
        } else if (SDRAM..SDRAM + SDRAM_LEN as u32).contains(at)
            && end <= SDRAM as usize + SDRAM_LEN
        {
            (
                &mut sdram,
                &mut sdram_covered,
                (at - sdram_start) as usize,
                0,
            )
        } else {
            return Err(format!(
                "{name} at ${at:06X}-${:06X}: the 68000's code stands at $880800-$8FFFFF, the SH-2s' in the SDRAM at \
                     $06000000-$0603FFFF or in the cartridge at $02000000-$023FFFFF",
                end.saturating_sub(1)
            ));
        };
        let last = offset + bytes.len();
        if to.len() < last {
            to.resize(last, pad);
            seen.resize(last, false);
        }
        if let Some(i) = (offset..last).find(|&i| seen[i]) {
            return Err(if offset < START && !std::ptr::eq(to, &sdram) {
                format!(
                    "{name} at ${at:06X}: the first $800 bytes of the cartridge are the vectors, the headers and Sega's initial \
                     program; start the 68000's program at $880800"
                )
            } else {
                format!(
                    "{name} overlaps earlier data at ${:06X}",
                    at + (i - offset) as u32
                )
            });
        }
        to[offset..last].copy_from_slice(bytes);
        seen[offset..last].fill(true);
        let _ = writeln!(map, "${at:08X}-${:08X}  {name}", end.saturating_sub(1));
    }
    if !covered.get(START).copied().unwrap_or(false) {
        return Err("nothing at $880800, where the 68000's program starts".to_string());
    }
    let mut source = 0;
    if !sdram.is_empty() {
        // the boot ROM copies longs
        sdram.resize(sdram.len().next_multiple_of(4), 0);
        rom.resize(rom.len().next_multiple_of(16), fill);
        source = rom.len();
        rom.extend(&sdram);
        let _ = writeln!(
            map,
            "SDRAM ${sdram_start:08X}: ${:X} bytes, copied from ${source:06X} in the cartridge",
            sdram.len()
        );
    }
    if rom.len() > CART_MAX {
        return Err(format!(
            "the program takes ${:X} bytes: a 32X cartridge is at most 4 MB",
            rom.len()
        ));
    }
    let used = rom.len();
    let size = match &o.size {
        Some(v) => {
            let n = layout::number(v).map_err(|e| format!("options.size: {e}"))?;
            usize::try_from(n).map_err(|_| format!("options.size: {n} is not a size"))?
        }
        None => used.next_power_of_two().max(0x2_0000),
    };
    if size < used || !size.is_multiple_of(2) {
        return Err(format!(
            "options.size {size}: an even size of at least the {used} bytes the program needs"
        ));
    }
    rom.resize(size, fill);

    // the 68000's vectors: the first two are used once, the others only lead to the jumps when the 32X is off
    let mut notes = Vec::new();
    let stack = match &o.stack {
        Some(v) => layout::number(v).map_err(|e| format!("options.stack: {e}"))? as u32,
        None => 0x0100_0000,
    };
    put_be32(&mut rom, 0, stack);
    put_be32(&mut rom, 4, INITIAL.start as u32);
    const NAMES: [(usize, &str); 13] = [
        (2, "bus_error"),
        (3, "address_error"),
        (4, "illegal"),
        (5, "div_zero"),
        (6, "chk"),
        (7, "trapv"),
        (8, "privilege"),
        (9, "trace"),
        (10, "line_a"),
        (11, "line_f"),
        (26, "ext"),
        (28, "hint"),
        (30, "vint"),
    ];
    for n in 2..64 {
        let at = 0x200 + 6 * n;
        put_be32(&mut rom, 4 * n, FIXED + at as u32);
        let own = NAMES
            .iter()
            .find(|(i, _)| *i == n)
            .and_then(|(_, name)| main_label(name));
        // without a label the jump goes to itself
        let to = own
            .or_else(|| main_label("error"))
            .unwrap_or(FIXED + at as u32);
        rom[at..at + 2].copy_from_slice(&[0x4E, 0xF9]);
        put_be32(&mut rom, at + 2, to);
    }
    put_text(&mut rom, 0x100, 16, "SEGA 32X");
    put_text(
        &mut rom,
        0x110,
        16,
        o.copyright.as_deref().unwrap_or("(C)RCLD 2026.DEC"),
    );
    let title = o
        .title
        .clone()
        .or_else(|| layout.name.clone())
        .unwrap_or_else(|| "RETROCLAWD".to_string());
    put_text(&mut rom, 0x120, 48, &title);
    put_text(&mut rom, 0x150, 48, &title);
    let serial = o.serial.as_deref().unwrap_or("GM 00000000-00");
    put_text(&mut rom, 0x180, 14, serial);
    put_text(&mut rom, 0x190, 16, o.devices.as_deref().unwrap_or("J"));
    put_be32(&mut rom, 0x1A0, 0);
    put_be32(&mut rom, 0x1A4, (size - 1) as u32);
    put_be32(&mut rom, 0x1A8, 0x00FF_0000);
    put_be32(&mut rom, 0x1AC, 0x00FF_FFFF);
    put_text(&mut rom, 0x1B0, 0x40, "");
    put_text(&mut rom, 0x1F0, 16, o.region.as_deref().unwrap_or("JUE"));
    put_text(&mut rom, 0x3C0, 16, "MARS CHECK MODE");
    for (i, v) in [
        0,
        source as u32,
        sdram_start - SDRAM,
        sdram.len() as u32,
        master,
        slave,
        sub_label("master_vbr").unwrap_or(sdram_start),
        sub_label("slave_vbr").unwrap_or(sdram_start),
    ]
    .into_iter()
    .enumerate()
    {
        put_be32(&mut rom, 0x3D0 + 4 * i, v);
    }
    if let Some(sec) = &o.security {
        let path = resolve(base, sec);
        let bytes =
            std::fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        rom[INITIAL].copy_from_slice(initial_program(&bytes).ok_or_else(|| {
            format!(
                "{}: the initial program is 1040 ($410) bytes, or a 32X cartridge image with \"MARS CHECK MODE\" at $3C0",
                path.display()
            )
        })?);
    } else {
        notes.push(
            "no options.security: Sega's initial program at $3F0-$7FF is zeros, so the cartridge does not start"
                .to_string(),
        );
    }
    let sum = rom[0x200..].chunks(2).fold(0u16, |sum, w| {
        sum.wrapping_add(u16::from_be_bytes([w[0], *w.get(1).unwrap_or(&0)]))
    });
    rom[0x18E..0x190].copy_from_slice(&sum.to_be_bytes());
    let _ = writeln!(map, "{} KB", size / 1024);
    Ok(Build {
        bytes: rom,
        notes,
        map,
        symbols_text: symbols,
    })
}
