//! The images: what each machine can have and how it is made.

use crate::basic;
use crate::layout::{self, Layout, Machine};
use crate::place::{self, Piece, Range};
use crate::{Build, Program, entry};
use rc_common::report::{Failure, fail};
use rcdisk::AddOptions;
use rcsnap::spectrum::{self as snap, Format, Spec};
use rctape::spectrum::{Kind, checksum_of, make_header};
use rctape::{Block, Tape};
use std::path::{Path, PathBuf};

struct Ctx<'a> {
    layout: &'a Layout,
    base: &'a Path,
    name: String,
    entry: Option<(u16, String)>,
    regions: Vec<Range>,
    reserves: Vec<Range>,
    notes: Vec<String>,
    fill: u8,
    /// What the inputs gave.
    user: Vec<Piece>,
}

/// What an emitter hands back: the file, and every piece that is in it (inputs and generated ones).
struct Made {
    bytes: Vec<u8>,
    pieces: Vec<Piece>,
}

impl Ctx<'_> {
    fn lowest(&self) -> Option<u16> {
        self.user.iter().map(|p| p.start).min()
    }

    /// The entry address; without one in the layout, the lowest address of the inputs (said in a note).
    fn need_entry(&mut self, what: &str) -> Result<(u16, String), String> {
        if let Some(e) = &self.entry {
            return Ok(e.clone());
        }
        let low = self
            .lowest()
            .ok_or("there is nothing to put in the image")?;
        self.notes.push(format!(
            "no entry in the layout: {what} starts at the lowest address, ${low:04X}"
        ));
        let e = (low, "lowest address".to_string());
        self.entry = Some(e.clone());
        Ok(e)
    }

    fn checked(&self, mut pieces: Vec<Piece>) -> Result<Vec<Piece>, String> {
        place::check(&mut pieces, &self.regions, &self.reserves)?;
        Ok(pieces)
    }

    fn read(&self, p: &str) -> Result<Vec<u8>, String> {
        let path = if Path::new(p).is_absolute() {
            PathBuf::from(p)
        } else {
            self.base.join(p)
        };
        std::fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))
    }

    fn option_name(&self) -> String {
        self.layout
            .options
            .file_name
            .clone()
            .unwrap_or_else(|| self.name.clone())
    }
}

fn no_rom(pieces: &[Piece]) -> Result<(), String> {
    match pieces.iter().find(|p| p.start < 0x4000) {
        Some(p) => Err(format!(
            "{} ({}) is in the ROM (below $4000); a Spectrum program lives at $4000 and up",
            p.name,
            p.range()
        )),
        None => Ok(()),
    }
}

/// The program as one `.prg`: load address and bytes, with the BASIC `SYS` line if wanted.
fn c64_prg(c: &mut Ctx) -> Result<Made, String> {
    cbm_prg(c, 0x0801)
}

/// Where a VIC-20's BASIC program starts: the memory the layout says it has (`options.memory`).
fn vic20_basic_start(c: &Ctx) -> Result<u16, String> {
    match c.layout.options.memory.as_deref() {
        None | Some("unexpanded") => Ok(0x1001),
        Some("3k") => Ok(0x0401),
        Some("8k" | "16k" | "24k" | "32k" | "expanded") => Ok(0x1201),
        Some(other) => Err(format!(
            "memory = \"{other}\": unexpanded ($1001), 3k ($0401) or 8k (any larger expansion, $1201)"
        )),
    }
}

/// A Commodore `.prg` whose BASIC starts at `base`, with the `SYS` line if wanted.
fn cbm_prg(c: &mut Ctx, base: u16) -> Result<Made, String> {
    let mut pieces = c.user.clone();
    let stub = match c.layout.options.basic_stub {
        Some(b) => b,
        None => c.entry.is_some() && c.lowest() != Some(base),
    };
    if stub {
        let (e, _) = c
            .entry
            .clone()
            .ok_or("basic_stub needs an entry (the address SYS jumps to)")?;
        if c.layout.options.basic_stub.is_none() {
            c.notes.push(format!(
                "added the BASIC line 10 SYS {e} at ${base:04X} (basic_stub = false leaves it out)"
            ));
        }
        pieces.push(Piece {
            name: format!("BASIC loader (10 SYS {e})"),
            start: base,
            bytes: basic::cbm_stub(base, e),
        });
    }
    let pieces = c.checked(pieces)?;
    let (start, image) = place::image(&pieces, c.layout.gaps, c.fill, &mut c.notes)?;
    let mut bytes = start.to_le_bytes().to_vec();
    bytes.extend(image);
    Ok(Made { bytes, pieces })
}

fn extra_files(c: &Ctx, disk: &mut dyn rcdisk::Disk) -> Result<(), String> {
    for f in &c.layout.file {
        let data = c.read(&f.path)?;
        let opts = AddOptions {
            name: f.name.clone(),
            kind: f.kind.clone(),
            user: f.user.unwrap_or(0),
            ..AddOptions::default()
        };
        disk.add(&f.path, &data, &opts)?;
    }
    Ok(())
}

fn cbm_disk(c: &mut Ctx, format: &str, base: u16) -> Result<Made, String> {
    let prg = cbm_prg(c, base)?;
    let title = c
        .layout
        .options
        .disk_name
        .clone()
        .unwrap_or_else(|| c.name.clone());
    let id = c
        .layout
        .options
        .disk_id
        .clone()
        .unwrap_or_else(|| "01".to_string());
    let mut disk = rcdisk::create(format, Some(&title), Some(&id))?;
    let opts = AddOptions {
        name: Some(c.option_name()),
        kind: Some("prg".to_string()),
        ..AddOptions::default()
    };
    disk.add(&c.option_name(), &prg.bytes, &opts)?;
    extra_files(c, disk.as_mut())?;
    Ok(Made {
        bytes: disk.to_bytes(),
        pieces: prg.pieces,
    })
}

/// The ZX81 program file: Z80 code in the `REM` of line 1 (which puts its first byte at `$4082`, 16514), line 2
/// `RAND USR <entry>`, the collapsed display file and the variables, behind the system variables from `$4009`. That is
/// what the ROM's `SAVE` writes; `LOAD` runs the program from line 1. `.p81` puts the program's name in front.
fn zx81_program(c: &mut Ctx, p81: bool) -> Result<Made, String> {
    const REM_AT: u16 = 0x4082;
    const PROGRAM: u16 = 0x407D;
    let pieces = c.checked(c.user.clone())?;
    let (start, code) = place::image(&pieces, c.layout.gaps, c.fill, &mut c.notes)?;
    if start != REM_AT {
        return Err(format!(
            "ZX81 machine code lives in the REM of line 1, which starts at ${REM_AT:04X} (16514): start the program there (`.org 16514`); the lowest address is ${start:04X}"
        ));
    }
    if REM_AT as usize + code.len() > 0x7C00 {
        return Err(format!(
            "the code is {} bytes: it must end below $7C00 to leave the display file and the stack room in 16K",
            code.len()
        ));
    }
    let (entry, _) = c.need_entry("the program")?;
    if !(REM_AT..REM_AT + code.len() as u16).contains(&entry) {
        return Err(format!(
            "entry ${entry:04X} is outside the code (${REM_AT:04X}-${:04X})",
            REM_AT as usize + code.len() - 1
        ));
    }
    if code.contains(&0x76) {
        c.notes.push(
            "the code contains the byte $76 (the ZX81's NEWLINE): the program runs, but LIST and the line editor stop at that byte of line 1"
                .to_string(),
        );
    }
    let line = |number: u16, body: &[u8]| {
        let mut v = number.to_be_bytes().to_vec();
        v.extend_from_slice(&(body.len() as u16 + 1).to_le_bytes());
        v.extend_from_slice(body);
        v.push(0x76);
        v
    };
    let mut rem = vec![0xEA]; // REM
    rem.extend_from_slice(&code);
    let mut run = vec![0xF9, 0xD4]; // RAND USR
    run.extend(basic::zx81_number(entry));
    let mut program = line(1, &rem);
    program.extend(line(2, &run));
    let d_file = PROGRAM + program.len() as u16;
    let vars = d_file + 25;
    let e_line = vars + 1;
    let margin = match c.layout.options.region.as_deref() {
        None | Some("pal") => 55,
        Some("ntsc") => 31,
        Some(other) => return Err(format!("region = \"{other}\": pal or ntsc")),
    };
    // the system variables from VERSN ($4009) to the program ($407D), at their offsets from $4009
    let mut sys = vec![0u8; usize::from(PROGRAM - 0x4009)];
    let mut word = |at: usize, v: u16| sys[at..at + 2].copy_from_slice(&v.to_le_bytes());
    word(3, d_file); // D_FILE
    word(5, d_file + 1); // DF_CC
    word(7, vars); // VARS
    word(11, e_line); // E_LINE
    word(13, e_line); // CH_ADD
    word(17, e_line + 2); // STKBOT
    word(19, e_line + 2); // STKEND
    word(22, 0x405D); // MEM
    word(28, 0xFFFF); // LAST_K
    word(32, PROGRAM); // NXTLIN: the first line runs first
    word(39, 0x0C8D); // T_ADDR
    word(48, 0x1821); // S_POSN: column 33, line 24
    sys[25] = 2; // DF_SZ
    sys[31] = margin; // MARGIN
    sys[50] = 0x40; // CDFLAG
    let mut data = sys;
    data.extend_from_slice(&program);
    data.extend(std::iter::repeat_n(0x76, 25)); // the collapsed display file
    data.push(0x80); // the end of the variables
    debug_assert_eq!(0x4009 + data.len(), usize::from(e_line));
    let bytes = if p81 {
        let name: String = c
            .option_name()
            .chars()
            .filter_map(|ch| {
                let ch = ch.to_ascii_uppercase();
                rcsnap::zx81::encode_char(ch).map(|_| ch)
            })
            .take(127)
            .collect();
        let name = if name.is_empty() {
            "PROGRAM".to_string()
        } else {
            name
        };
        rcsnap::zx81::write_p81(&name, &data)?
    } else {
        data
    };
    let mut shown = pieces;
    shown.push(Piece {
        name: "system variables".to_string(),
        start: 0x4009,
        bytes: bytes_of(0x407D - 0x4009),
    });
    shown.push(Piece {
        name: "BASIC line 1 header (REM)".to_string(),
        start: PROGRAM,
        bytes: bytes_of(5),
    });
    shown.push(Piece {
        name: "RAND USR line, display file, variables".to_string(),
        start: REM_AT + code.len() as u16,
        bytes: bytes_of(1 + line(2, &run).len() + 25 + 1),
    });
    shown.sort_by_key(|p| p.start);
    Ok(Made {
        bytes,
        pieces: shown,
    })
}

fn bytes_of(n: usize) -> Vec<u8> {
    vec![0; n]
}

/// An 8K or 16K plain cartridge at 0x8000, with the start vectors and `CBM80` signature the KERNAL looks for.
fn c64_crt(c: &mut Ctx) -> Result<Made, String> {
    let mut pieces = c.user.clone();
    if c.layout.options.cart_header.unwrap_or(true) {
        let (e, _) = c.need_entry("the cartridge")?;
        let mut h = e.to_le_bytes().to_vec(); // cold start
        h.extend_from_slice(&e.to_le_bytes()); // warm start
        h.extend_from_slice(&[0xC3, 0xC2, 0xCD, 0x38, 0x30]); // CBM80
        pieces.push(Piece {
            name: "cartridge header".to_string(),
            start: 0x8000,
            bytes: h,
        });
    }
    let pieces = c.checked(pieces)?;
    if let Some(p) = pieces.iter().find(|p| p.start < 0x8000 || p.end() > 0xC000) {
        return Err(format!(
            "{} ({}) is outside the cartridge ROM ($8000-$BFFF)",
            p.name,
            p.range()
        ));
    }
    let top = pieces.iter().map(Piece::end).max().unwrap_or(0x8000);
    let size = if top <= 0xA000 { 0x2000 } else { 0x4000 };
    let mut rom = vec![c.fill; size];
    for p in &pieces {
        let at = (p.start - 0x8000) as usize;
        rom[at..at + p.bytes.len()].copy_from_slice(&p.bytes);
    }
    let crt = rcsnap::carts::crt_from_raw(&c.name, &rom)?;
    Ok(Made {
        bytes: c64_cartridge::write(&crt),
        pieces,
    })
}

/// A Master System or Game Gear cartridge without a mapper: 32 KiB, or 48 KiB when something is placed behind the
/// header. The header at `$7FF0` names 32 KiB, so its checksum (the one the export BIOS tests) covers `$0000-$7FEF`.
fn sega_cartridge(c: &mut Ctx) -> Result<Made, String> {
    const HEADER: u16 = 0x7FF0;
    let mut pieces = c.user.clone();
    if c.lowest() != Some(0) {
        let (e, _) = c.need_entry("the cartridge")?;
        let [low, high] = e.to_le_bytes();
        pieces.push(Piece {
            name: "jump to the entry".to_string(),
            start: 0,
            bytes: vec![0xC3, low, high],
        });
    }
    let o = &c.layout.options;
    let region: u8 = match (c.layout.machine, o.region.as_deref()) {
        (Machine::Sms, None | Some("export")) => 4,
        (Machine::Sms, Some("japan")) => 3,
        (Machine::GameGear, None | Some("export")) => 6,
        (Machine::GameGear, Some("japan")) => 5,
        (Machine::GameGear, Some("international")) => 7,
        (_, Some(other)) => {
            return Err(format!(
                "region = \"{other}\": japan or export (Game Gear: also international)"
            ));
        }
        _ => 4,
    };
    let mut header = b"TMR SEGA".to_vec();
    header.extend_from_slice(&[0; 7]);
    header.push(region << 4 | 0xC); // $C: 32 KiB
    header[14] = o.version.unwrap_or(0) & 0xF;
    pieces.push(Piece {
        name: "TMR SEGA header".to_string(),
        start: HEADER,
        bytes: header,
    });
    let mut pieces = c.checked(pieces)?;
    if let Some(p) = pieces.iter().find(|p| p.end() > 0xC000) {
        return Err(format!(
            "{} ({}) is outside the cartridge ROM ($0000-$BFFF; mappers are not supported)",
            p.name,
            p.range()
        ));
    }
    let top = pieces.iter().map(Piece::end).max().unwrap_or(0);
    let size = if top <= 0x8000 { 0x8000 } else { 0xC000 };
    let mut bytes = vec![c.fill; size];
    for p in &pieces {
        let at = usize::from(p.start);
        bytes[at..at + p.bytes.len()].copy_from_slice(&p.bytes);
    }
    let sum = bytes[..usize::from(HEADER)]
        .iter()
        .fold(0u16, |s, &b| s.wrapping_add(u16::from(b)));
    bytes[0x7FFA..0x7FFC].copy_from_slice(&sum.to_le_bytes());
    if let Some(p) = pieces.iter_mut().find(|p| p.start == HEADER) {
        p.bytes[10..12].copy_from_slice(&sum.to_le_bytes());
    }
    Ok(Made { bytes, pieces })
}

/// The ColecoVision's 36 bytes at `$8000`: start without the title screen, no tables, the entry, then the RST and interrupt vectors, which return.
fn coleco_header(entry: u16) -> Vec<u8> {
    let mut h = vec![0x55, 0xAA, 0, 0, 0, 0, 0, 0, 0, 0];
    h.extend_from_slice(&entry.to_le_bytes());
    for _ in 0..7 {
        h.extend_from_slice(&[0xC9, 0, 0]); // RET
    }
    h.extend_from_slice(&[0xED, 0x45, 0]); // RETN: the picture's interrupt
    h
}

/// The MSX's 16 bytes at `$4000`: `AB` and where the program starts.
fn msx_header(entry: u16) -> Vec<u8> {
    let mut h = b"AB".to_vec();
    h.extend_from_slice(&entry.to_le_bytes());
    h.resize(16, 0);
    h
}

/// A cartridge of 16 or 32 KiB from `base`. A program with nothing at `base` gets the header, one that starts there brings its own.
fn z80_cartridge(c: &mut Ctx, base: u16, header: fn(u16) -> Vec<u8>) -> Result<Made, String> {
    let mut pieces = c.user.clone();
    if c.lowest() != Some(base) {
        let (e, _) = c.need_entry("the cartridge")?;
        pieces.push(Piece {
            name: "cartridge header".to_string(),
            start: base,
            bytes: header(e),
        });
    }
    let pieces = c.checked(pieces)?;
    let top = pieces.iter().map(Piece::end).max().unwrap_or(0);
    let size = if top <= u32::from(base) + 0x4000 {
        0x4000
    } else {
        0x8000
    };
    let bytes = rom_image(c, &pieces, u32::from(base), size)?;
    Ok(Made { bytes, pieces })
}

/// A Game Boy cartridge of 32 KiB. A program with nothing in `$0100-$014F` gets the header and its checksums; one that puts something
/// there brings its own, which is left as it is.
fn game_boy_cartridge(c: &mut Ctx) -> Result<Made, String> {
    const HEADER: u16 = 0x100;
    let own = c
        .user
        .iter()
        .any(|p| u32::from(p.start) < rcrom::gb::HEADER_END as u32 && p.end() > HEADER.into());
    let mut pieces = c.user.clone();
    if !own {
        let (entry, _) = c.need_entry("the cartridge")?;
        let o = &c.layout.options;
        let header = rcrom::gb::header(&rcrom::gb::Header {
            entry,
            title: o.title.clone().unwrap_or_else(|| c.name.clone()),
            color: c.layout.machine == Machine::GameBoyColor,
            board: o.cart_type.unwrap_or(0),
            ram_size: o.ram_size.unwrap_or(0),
            version: o.version.unwrap_or(0),
        });
        pieces.push(Piece {
            name: "cartridge header".to_string(),
            start: HEADER,
            bytes: header.to_vec(),
        });
    }
    let pieces = c.checked(pieces)?;
    let mut bytes = rom_image(c, &pieces, 0, 0x8000)?;
    if own {
        c.notes.push(
            "the program brings its own header: `rcrom info` checks it, `rcrom fix` writes its checksums"
                .to_string(),
        );
    } else {
        rcrom::gb::fix(&mut bytes)?;
    }
    Ok(Made { bytes, pieces })
}

fn bin(c: &mut Ctx) -> Result<Made, String> {
    let pieces = c.checked(c.user.clone())?;
    let (start, bytes) = place::image(&pieces, c.layout.gaps, c.fill, &mut c.notes)?;
    c.notes
        .push(format!("the .bin starts at address ${start:04X}"));
    Ok(Made { bytes, pieces })
}

/// A cartridge ROM that ends at `$FFFF` or `top`: the pieces placed in `[start, start + size)`.
fn rom_image(c: &Ctx, pieces: &[Piece], start: u32, size: usize) -> Result<Vec<u8>, String> {
    let end = start + size as u32;
    if let Some(p) = pieces
        .iter()
        .find(|p| u32::from(p.start) < start || u32::from(p.start) + p.bytes.len() as u32 > end)
    {
        return Err(format!(
            "{} ({}) is outside the cartridge ROM (${start:04X}-${:04X})",
            p.name,
            p.range(),
            end - 1
        ));
    }
    let mut rom = vec![c.fill; size];
    for p in pieces {
        let at = (u32::from(p.start) - start) as usize;
        rom[at..at + p.bytes.len()].copy_from_slice(&p.bytes);
    }
    Ok(rom)
}

/// Adds the entry as the reset (and interrupt) vector when the source did not place one.
fn with_vector(c: &mut Ctx, at: u16, name: &str) -> Result<Vec<Piece>, String> {
    let mut pieces = c.user.clone();
    let taken = pieces.iter().any(|p| {
        u32::from(p.start) <= u32::from(at)
            && u32::from(at) < u32::from(p.start) + p.bytes.len() as u32
    });
    if !taken {
        let (e, _) = c.need_entry(name)?;
        pieces.push(Piece {
            name: name.to_string(),
            start: at,
            bytes: e.to_le_bytes().to_vec(),
        });
    }
    c.checked(pieces)
}

/// The size of a cartridge ending at `$FFFF`: the smallest of `sizes` that holds everything, or `options.size`.
fn top_size(c: &Ctx, pieces: &[Piece], sizes: &[usize]) -> Result<usize, String> {
    let largest = *sizes.last().unwrap_or(&0);
    let lowest = pieces
        .iter()
        .map(|p| usize::from(p.start))
        .min()
        .unwrap_or(0xFFFF);
    let need = 0x1_0000 - lowest;
    if let Some(value) = &c.layout.options.size {
        let size =
            usize::try_from(layout::number(value).map_err(|e| format!("options.size: {e}"))?)
                .map_err(|_| "options.size is too large".to_string())?;
        return if sizes.contains(&size) {
            Ok(size)
        } else {
            Err(format!("options.size = {size}: one of {sizes:?}"))
        };
    }
    sizes.iter().copied().find(|&s| s >= need).ok_or_else(|| {
        format!(
            "the program starts at ${lowest:04X}: a cartridge holds {largest} bytes up to $FFFF"
        )
    })
}

fn atari_2600(c: &mut Ctx) -> Result<Made, String> {
    let pieces = with_vector(c, 0xFFFC, "reset vector")?;
    let size = top_size(c, &pieces, &[0x800, 0x1000])?;
    let bytes = rom_image(c, &pieces, 0x1_0000 - size as u32, size)?;
    Ok(Made { bytes, pieces })
}

/// The last bytes of a 5200 cartridge are read by the BIOS: the title at `$BFE8`, the year at `$BFFC` (a second byte
/// of `$FF` starts the program without the BIOS's title screen) and the start address at `$BFFE`.
fn atari_5200(c: &mut Ctx) -> Result<Made, String> {
    let mut pieces = with_vector(c, 0xBFFE, "start address")?;
    if !pieces.iter().any(|p| p.start <= 0xBFFD && p.end() > 0xBFFD) {
        pieces.push(Piece {
            name: "no title screen".to_string(),
            start: 0xBFFD,
            bytes: vec![0xFF],
        });
    }
    let pieces = c.checked(pieces)?;
    let bytes = rom_image(c, &pieces, 0x4000, 0x8000)?;
    Ok(Made { bytes, pieces })
}

fn atari_7800(c: &mut Ctx) -> Result<Made, String> {
    let pieces = with_vector(c, 0xFFFC, "reset vector")?;
    let size = top_size(c, &pieces, &[0x4000, 0x8000, 0xC000])?;
    let rom = rom_image(c, &pieces, 0x1_0000 - size as u32, size)?;
    let pal = match c.layout.options.region.as_deref() {
        None | Some("ntsc") => false,
        Some("pal") => true,
        Some(other) => return Err(format!("region = \"{other}\": ntsc or pal")),
    };
    let mut bytes = rcrom::atari::a78_header(&c.name, size, pal).to_vec();
    bytes.extend(rom);
    Ok(Made { bytes, pieces })
}

/// A `BS93` program: loaded to its lowest address and started there.
fn lynx_program(c: &mut Ctx) -> Result<Made, String> {
    let pieces = c.checked(c.user.clone())?;
    let (start, image) = place::image(&pieces, c.layout.gaps, c.fill, &mut c.notes)?;
    let (entry, _) = c.need_entry("the program")?;
    if entry != start {
        return Err(format!(
            "a BS93 program starts at its first byte: the entry is ${entry:04X}, the lowest address ${start:04X}"
        ));
    }
    let length = u16::try_from(image.len() + 10).map_err(|_| "the program is over 64 KiB")?;
    let mut bytes = vec![0x80, 0x08];
    bytes.extend(start.to_be_bytes());
    bytes.extend(length.to_be_bytes());
    bytes.extend_from_slice(b"BS93");
    bytes.extend(image);
    Ok(Made { bytes, pieces })
}

fn atari_car(c: &mut Ctx) -> Result<Made, String> {
    let pieces = c.checked(c.user.clone())?;
    if let Some(piece) = pieces.iter().find(|p| p.start < 0x8000 || p.end() > 0xc000) {
        return Err(format!(
            "{} ({}) is outside the cartridge ROM ($8000-$BFFF)",
            piece.name,
            piece.range()
        ));
    }
    let lowest = c
        .lowest()
        .ok_or("there is nothing to put in the cartridge")?;
    let base = if lowest >= 0xa000 { 0xa000 } else { 0x8000 };
    let mut rom = vec![c.fill; usize::from(0xc000 - base)];
    for piece in &pieces {
        let offset = usize::from(piece.start - base);
        rom[offset..offset + piece.bytes.len()].copy_from_slice(&piece.bytes);
    }
    let bytes = atari_media::Cartridge::parse_raw(&rom, None)?.to_car();
    Ok(Made { bytes, pieces })
}

fn atari_xex(c: &mut Ctx) -> Result<Made, String> {
    let mut pieces = c.user.clone();
    if let Some((entry, _)) = c.entry {
        pieces.push(Piece {
            name: "RUNAD".into(),
            start: 0x02e0,
            bytes: entry.to_le_bytes().to_vec(),
        });
    }
    let pieces = c.checked(pieces)?;
    let segments = pieces
        .iter()
        .map(|p| atari_media::Segment {
            start: p.start,
            bytes: p.bytes.clone(),
        })
        .collect();
    let bytes = crate::xex::create(segments)?;
    Ok(Made { bytes, pieces })
}

fn spectrum_snapshot(c: &mut Ctx, format: Format) -> Result<Made, String> {
    let pieces = c.checked(c.user.clone())?;
    no_rom(&pieces)?;
    let (e, _) = c.need_entry("the snapshot")?;
    let o = &c.layout.options;
    let mut spec = Spec::blank48(e);
    for p in &pieces {
        spec.poke(p.start, &p.bytes)?;
    }
    if let Some(sp) = &o.sp {
        spec.cpu.sp = layout::address(sp, "options.sp")?;
    }
    if let Some(b) = o.border {
        if b > 7 {
            return Err("options.border takes 0-7".to_string());
        }
        spec.border = b;
    }
    if let Some(im) = o.im {
        if im > 2 {
            return Err("options.im takes 0-2".to_string());
        }
        spec.cpu.im = im;
    }
    let ei = o.interrupts.unwrap_or(false);
    spec.cpu.iff1 = ei;
    spec.cpu.iff2 = ei;
    let stack = spec.cpu.sp.wrapping_sub(2);
    if format == Format::Sna
        && pieces
            .iter()
            .any(|p| (p.start as u32) < stack as u32 + 2 && p.end() > stack as u32)
    {
        c.notes.push(format!("the program covers ${stack:04X}-${:04X}, where a .sna stores the start address on the stack; move SP (options.sp)", stack.wrapping_add(1)));
    }
    c.notes.extend(
        snap::losses(&spec, format)?
            .into_iter()
            .filter(|n| !n.contains("48K .sna keeps the PC")),
    );
    Ok(Made {
        bytes: snap::write(&spec, format)?,
        pieces,
    })
}

/// `.tap` / `.tzx`: a BASIC loader that loads each block of code and jumps to the entry, then the blocks.
fn spectrum_tape(c: &mut Ctx, tap: bool) -> Result<Made, String> {
    let pieces = c.checked(c.user.clone())?;
    no_rom(&pieces)?;
    let runs = place::runs(&pieces);
    let pause = c.layout.options.pause.unwrap_or(1000);
    let loader = c.layout.options.loader.unwrap_or(true);
    let header_name = if c.name.chars().count() > 10 {
        c.notes.push(format!(
            "the tape name \"{}\" is cut to 10 characters",
            c.name
        ));
        c.name.chars().take(10).collect::<String>()
    } else {
        c.name.clone()
    };
    let framed = |flag: u8, data: &[u8]| {
        let mut v = vec![flag];
        v.extend_from_slice(data);
        v.push(checksum_of(&v));
        v
    };
    let mut tape = Tape::new();
    let mut screen_data = None;
    if let Some(path) = &c.layout.options.screen {
        let data = c.read(path)?;
        if data.len() != 6912 {
            return Err(format!(
                "{path}: a screen is 6912 bytes, this is {}",
                data.len()
            ));
        }
        if let Some(p) = pieces.iter().find(|p| p.start < 0x5B00) {
            return Err(format!(
                "{} ({}) is in the screen memory ($4000-$5AFF); drop options.screen or move it",
                p.name,
                p.range()
            ));
        }
        screen_data = Some(data);
    }
    if loader {
        let (e, _) = c.need_entry("RANDOMIZE USR")?;
        let low = runs
            .first()
            .map(|r| r.start)
            .ok_or("there is nothing to put on the tape")?;
        if low < 0x6000 {
            return Err(format!(
                "the BASIC loader needs the memory below $6000, but code starts at ${low:04X}; \
                 move the code up, or set options.loader = false for a tape of bare code blocks"
            ));
        }
        let program = basic::spectrum_loader(low - 1, screen_data.is_some(), runs.len(), e);
        tape.blocks.push(Block::standard(
            &make_header(
                Kind::Program,
                &header_name,
                program.len() as u16,
                10,
                program.len() as u16,
            ),
            pause,
        ));
        tape.blocks
            .push(Block::standard(&framed(0xFF, &program), pause));
    } else if c.entry.is_some() {
        c.notes.push(
            "loader = false: the entry address is not used by a tape of bare code blocks"
                .to_string(),
        );
    }
    if let Some(data) = screen_data {
        tape.blocks.push(Block::standard(
            &make_header(Kind::Code, &header_name, 6912, 0x4000, 32768),
            pause,
        ));
        tape.blocks
            .push(Block::standard(&framed(0xFF, &data), pause));
    }
    for r in &runs {
        tape.blocks.push(Block::standard(
            &make_header(
                Kind::Code,
                &header_name,
                r.bytes.len() as u16,
                r.start,
                32768,
            ),
            pause,
        ));
        tape.blocks
            .push(Block::standard(&framed(0xFF, &r.bytes), pause));
    }
    let bytes = if tap {
        let (b, notes) = rctape::to_tap(&tape, false)?;
        c.notes.extend(notes);
        b
    } else {
        tape.to_bytes()
    };
    Ok(Made { bytes, pieces })
}

/// A CP/M disk (CPC with AMSDOS, +3 with +3DOS) holding the program as one binary file.
fn cpm_disk(c: &mut Ctx, format: &str, header: &str) -> Result<Made, String> {
    let pieces = c.checked(c.user.clone())?;
    if header == "plus3dos" {
        no_rom(&pieces)?;
    }
    let (load, image) = place::image(&pieces, c.layout.gaps, c.fill, &mut c.notes)?;
    let (e, _) = c.need_entry("the program")?;
    let mut name = c.option_name().to_ascii_uppercase();
    if c.layout.options.file_name.is_none() {
        // a name taken from the program's own must fit 8.3: letters and digits, at most eight of them
        let short: String = name
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .take(8)
            .collect();
        if !short.is_empty() {
            name = short;
        }
    }
    if header == "amsdos" && !name.contains('.') {
        name.push_str(".BIN");
    }
    let mut disk = rcdisk::create(format, None, None)?;
    let opts = AddOptions {
        name: Some(name),
        kind: Some("bin".to_string()),
        header: Some(header.to_string()),
        load: Some(load),
        entry: Some(e),
        ..AddOptions::default()
    };
    disk.add(&c.option_name(), &image, &opts)?;
    extra_files(c, disk.as_mut())?;
    Ok(Made {
        bytes: disk.to_bytes(),
        pieces,
    })
}

fn can_make(machine: Machine) -> &'static str {
    match machine {
        Machine::C64 => ".prg .d64 .d81 .crt .bin",
        Machine::Vic20 => ".prg .d64 .bin",
        Machine::Pet => ".prg .d64 .bin",
        Machine::ColecoVision => ".col .rom .bin",
        Machine::Msx => ".rom .bin",
        Machine::GameBoy => ".gb .bin",
        Machine::GameBoyColor => ".gbc .bin",
        Machine::C128 => ".prg .d64 .d71 .d81 .bin",
        Machine::Zx81 => ".p .p81 .bin",
        Machine::Atari => ".xex .car .bin",
        Machine::Spectrum => ".tap .tzx .sna .z80 .szx .dsk (+3) .bin",
        Machine::Cpc => ".dsk .bin",
        Machine::AtariSt => ".prg",
        Machine::PcEngine => ".pce",
        Machine::Nes => ".nes",
        Machine::Snes => ".sfc",
        Machine::Amiga => ".exe (a hunk executable) .adf",
        Machine::X68000 => ".x",
        Machine::Genesis => ".md .bin .gen",
        Machine::NeoGeo => ".zip",
        Machine::SegaCd => ".iso",
        Machine::Sega32x => ".32x .bin",
        Machine::PcEngineCd => ".iso",
        Machine::Sms => ".sms .bin",
        Machine::GameGear => ".gg .bin",
        Machine::Atari2600 => ".a26 .bin",
        Machine::Atari5200 => ".a52 .bin",
        Machine::Atari7800 => ".a78 .bin",
        Machine::Lynx => ".o .bin",
        Machine::Generic => ".bin",
    }
}

pub fn emit(
    layout: &Layout,
    base: &Path,
    output: &Path,
    program: Program,
) -> Result<Build, Failure> {
    let ext = output
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let name = layout
        .name
        .clone()
        .or_else(|| output.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .ok_or("give the program a name (name = \"...\")")?;
    let entry = entry(layout, &program)?;
    let mut c = Ctx {
        layout,
        base,
        name,
        entry: entry.clone(),
        regions: place::regions(layout)?,
        reserves: place::reserves(layout)?,
        notes: program.notes.clone(),
        fill: layout.fill.unwrap_or(0),
        user: program.pieces.clone(),
    };
    let made = match (layout.machine, ext.as_str()) {
        (_, "bin") => bin(&mut c),
        (Machine::Sms, "sms") | (Machine::GameGear, "gg") => sega_cartridge(&mut c),
        (Machine::Atari, "xex") => atari_xex(&mut c),
        (Machine::Atari, "car") => atari_car(&mut c),
        (Machine::Atari2600, "a26") => atari_2600(&mut c),
        (Machine::Atari5200, "a52") => atari_5200(&mut c),
        (Machine::Atari7800, "a78") => atari_7800(&mut c),
        (Machine::Lynx, "o") => lynx_program(&mut c),
        (Machine::C64, "prg") => c64_prg(&mut c),
        (Machine::C64, "d64") => cbm_disk(&mut c, "d64", 0x0801),
        (Machine::C64, "d81") => cbm_disk(&mut c, "d81", 0x0801),
        (Machine::Vic20, "prg") => {
            let base = vic20_basic_start(&c)?;
            cbm_prg(&mut c, base)
        }
        (Machine::Vic20, "d64") => {
            let base = vic20_basic_start(&c)?;
            cbm_disk(&mut c, "d64", base)
        }
        (Machine::Pet, "prg") => cbm_prg(&mut c, 0x0401),
        (Machine::Pet, "d64") => cbm_disk(&mut c, "d64", 0x0401),
        (Machine::ColecoVision, "col" | "rom") => z80_cartridge(&mut c, 0x8000, coleco_header),
        (Machine::Msx, "rom") => z80_cartridge(&mut c, 0x4000, msx_header),
        (Machine::GameBoy, "gb") | (Machine::GameBoyColor, "gbc") => game_boy_cartridge(&mut c),
        (Machine::C128, "prg") => cbm_prg(&mut c, 0x1C01),
        (Machine::C128, "d64") => cbm_disk(&mut c, "d64", 0x1C01),
        (Machine::C128, "d71") => cbm_disk(&mut c, "d71", 0x1C01),
        (Machine::C128, "d81") => cbm_disk(&mut c, "d81", 0x1C01),
        (Machine::Zx81, "p") => zx81_program(&mut c, false),
        (Machine::Zx81, "p81") => zx81_program(&mut c, true),
        (Machine::C64, "crt") => c64_crt(&mut c),
        (Machine::Spectrum, "tap") => spectrum_tape(&mut c, true),
        (Machine::Spectrum, "tzx") => spectrum_tape(&mut c, false),
        (Machine::Spectrum, "sna") => spectrum_snapshot(&mut c, Format::Sna),
        (Machine::Spectrum, "z80") => spectrum_snapshot(&mut c, Format::Z80),
        (Machine::Spectrum, "szx") => spectrum_snapshot(&mut c, Format::Szx),
        (Machine::Spectrum, "dsk") => cpm_disk(&mut c, "dsk-plus3", "plus3dos"),
        (Machine::Cpc, "dsk") => cpm_disk(&mut c, "dsk", "amsdos"),
        (m, other) => {
            return fail(format!(
                "a {} program cannot be written as \".{other}\"; it can be: {}",
                m.name(),
                can_make(m)
            ));
        }
    }?;
    let title = format!(
        "{} -> {} ({})",
        c.name,
        output.display(),
        layout.machine.name()
    );
    let map = place::map_text(&title, c.entry.clone(), &made.pieces, &c.regions);
    Ok(Build {
        warnings: program.warnings,
        bytes: made.bytes,
        notes: c.notes,
        map,
        symbols_text: program.symbols_text,
    })
}
