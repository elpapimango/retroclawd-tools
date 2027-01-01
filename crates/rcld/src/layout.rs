//! The layout file (TOML): what goes into the image, where it may live, and what the image is.
//!
//! ```toml
//! machine = "c64"
//! name = "HELLO"
//! entry = "start"
//!
//! [[input]]
//! asm = ["main.asm", "player.asm"]     # assembled together as one program
//!
//! [[input]]
//! bin = "music.bin"
//! at = 0x4000
//!
//! [[region]]
//! name = "ram"
//! start = 0x0801
//! end = 0x9FFF
//!
//! [options]
//! basic_stub = true
//! ```

use serde::Deserialize;
use std::collections::BTreeMap;

/// An address or number written as a TOML integer (`0x8000` works) or as text (`"$8000"`, `"start"`).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Value {
    Int(i64),
    Text(String),
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Machine {
    C64,
    /// The Commodore VIC-20: 6502 code behind a BASIC `SYS` line, written as a `.prg` or on a disk.
    Vic20,
    /// The Commodore PET: 6502 code behind a BASIC `SYS` line at `$0401`, written as a `.prg` or on a disk.
    Pet,
    /// The ColecoVision: Z80 code in a cartridge of up to 32 KiB at `$8000`, written as a `.col`.
    #[serde(rename = "colecovision")]
    ColecoVision,
    /// The MSX: Z80 code in a cartridge of up to 32 KiB at `$4000`, written as a `.rom`.
    Msx,
    /// The Game Boy: SM83 code in a cartridge of 32 KiB, written as a `.gb` with its header and checksums.
    #[serde(rename = "gameboy")]
    GameBoy,
    /// The Game Boy Color: as the Game Boy, written as a `.gbc` with the colour flag.
    #[serde(rename = "gameboy-color")]
    GameBoyColor,
    /// The Commodore 128 in its own mode: 8502 code behind a BASIC 7 `SYS` line, written as a `.prg` or on a disk.
    C128,
    /// The Sinclair ZX81: Z80 code in a `REM` line, written as a `.p` or `.p81` program.
    Zx81,
    Atari,
    Spectrum,
    Cpc,
    /// The Atari ST: one 68000 program, written as a GEMDOS `.PRG`.
    #[serde(rename = "atari-st")]
    AtariSt,
    /// The PC Engine / TurboGrafx-16: banked HuC6280 code, written as a HuCard `.pce`.
    #[serde(rename = "pcengine")]
    PcEngine,
    /// The NES / Famicom: 6502 code in PRG banks, written as an iNES `.nes`.
    Nes,
    /// The Super Nintendo / Super Famicom: 65816 code placed by 24-bit address, written as a `.sfc`.
    Snes,
    /// The Amiga: a relocatable 68000 program, written as a hunk executable or an ADF disk.
    Amiga,
    /// The Sharp X68000: a relocatable 68000 program, written as a Human68k `.X` executable.
    X68000,
    /// The Sega Mega Drive / Genesis: a 68000 program at `$000000`, written as a ROM image.
    Genesis,
    /// The SNK Neo Geo: a 68000 program and region files, written as a cartridge set (a zip).
    NeoGeo,
    /// The Sega Mega-CD: a main and a sub 68000 program on a data disc, written as an `.iso`.
    SegaCd,
    /// Sega 32X: a cartridge for the 68000 and the two SH-2s.
    #[serde(rename = "sega32x")]
    Sega32x,
    /// The PC Engine CD-ROM: HuC6280 code loaded by the System Card's IPL, written as a data track `.iso`.
    #[serde(rename = "pcengine-cd")]
    PcEngineCd,
    /// The Sega Master System: Z80 code from `$0000`, written as a cartridge `.sms` with its `TMR SEGA` header.
    Sms,
    /// The Sega Game Gear: as the Master System, written as a `.gg`.
    #[serde(rename = "gg")]
    GameGear,
    /// The Atari 2600: 6507 code in a 2 or 4 KiB cartridge ending at `$FFFF`, written as `.a26`.
    #[serde(rename = "atari-2600")]
    Atari2600,
    /// The Atari 5200: 6502 code in a 32 KiB cartridge at `$4000`, written as `.a52`.
    #[serde(rename = "atari-5200")]
    Atari5200,
    /// The Atari 7800: 6502 code in a 16, 32 or 48 KiB cartridge ending at `$FFFF`, written as `.a78`.
    #[serde(rename = "atari-7800")]
    Atari7800,
    /// The Atari Lynx: 65SC02 code loaded into RAM, written as a `BS93` program `.o`.
    #[serde(rename = "atari-lynx")]
    Lynx,
    /// No machine: raw images only, and the CPU has to be named.
    Generic,
}

impl Machine {
    pub fn name(self) -> &'static str {
        match self {
            Machine::C64 => "c64",
            Machine::Vic20 => "vic20",
            Machine::Pet => "pet",
            Machine::ColecoVision => "colecovision",
            Machine::Msx => "msx",
            Machine::GameBoy => "gameboy",
            Machine::GameBoyColor => "gameboy-color",
            Machine::C128 => "c128",
            Machine::Zx81 => "zx81",
            Machine::Atari => "atari",
            Machine::Spectrum => "spectrum",
            Machine::Cpc => "cpc",
            Machine::AtariSt => "atari-st",
            Machine::PcEngine => "pcengine",
            Machine::Nes => "nes",
            Machine::Snes => "snes",
            Machine::Amiga => "amiga",
            Machine::X68000 => "x68000",
            Machine::Genesis => "genesis",
            Machine::NeoGeo => "neogeo",
            Machine::SegaCd => "segacd",
            Machine::Sega32x => "sega32x",
            Machine::PcEngineCd => "pcengine-cd",
            Machine::Sms => "sms",
            Machine::GameGear => "gg",
            Machine::Atari2600 => "atari-2600",
            Machine::Atari5200 => "atari-5200",
            Machine::Atari7800 => "atari-7800",
            Machine::Lynx => "atari-lynx",
            Machine::Generic => "generic",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Gaps {
    /// A hole between two pieces of a one-piece image is an error.
    #[default]
    Error,
    /// The hole is filled with the `fill` byte (and said in a note).
    Fill,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Input {
    /// Assembler sources, assembled together in this order as one program.
    pub asm: Option<OneOrMany>,
    /// Assembler sources, each assembled to its own object and linked (separate compilation).
    pub src: Option<OneOrMany>,
    /// Objects (`.rco`) to link.
    pub obj: Option<OneOrMany>,
    /// Libraries (`.rca`): members are linked in when something needs a name they define.
    pub lib: Option<OneOrMany>,
    /// A raw binary, placed at `at`.
    pub bin: Option<String>,
    pub at: Option<Value>,
    /// PC Engine `bin`: the 8 KB ROM bank the binary starts in (default 0).
    pub bank: Option<u16>,
    /// A `.prg`: its first two bytes are the load address.
    pub prg: Option<String>,
    /// A symbol file whose names the sources can use (`NAME = $1234` or VICE `al C:1234 .NAME`).
    pub symbols: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    pub fn list(&self) -> Vec<String> {
        match self {
            OneOrMany::One(s) => vec![s.clone()],
            OneOrMany::Many(v) => v.clone(),
        }
    }
}

/// Where pieces may be. With any region defined, every piece has to lie wholly inside one.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Region {
    pub name: String,
    pub start: Value,
    pub end: Value,
}

/// Where the segments (sections) called `name` go when objects are linked.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SegmentRule {
    pub name: String,
    /// The region they must lie in (they start at its first free address).
    pub region: Option<String>,
    /// Or an address to start at.
    pub start: Option<Value>,
    pub align: Option<u32>,
}

/// A range nothing may occupy (the system's own use of memory).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reserve {
    pub start: Value,
    pub end: Value,
    pub why: Option<String>,
}

/// An extra file for a disk image.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtraFile {
    pub path: String,
    pub name: Option<String>,
    /// Commodore: `prg`, `seq` or `usr`.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// CP/M: user area.
    pub user: Option<u8>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    /// C64 `.prg` / disk: put a `10 SYS <entry>` BASIC line at 0x0801 so `RUN` starts the program.
    pub basic_stub: Option<bool>,
    /// C64 disk title and two-character ID.
    pub disk_name: Option<String>,
    pub disk_id: Option<String>,
    /// C64 `.crt`: write the cold/warm start vectors and the CBM80 signature at 0x8000 (default true).
    pub cart_header: Option<bool>,
    /// Spectrum tape: put a BASIC loader in front of the code (default true).
    pub loader: Option<bool>,
    /// Spectrum tape: a 6912 byte `.scr` file shown while the code loads.
    pub screen: Option<String>,
    /// Spectrum snapshot: stack pointer (default 0, the top of memory), border, interrupt mode, interrupts.
    pub sp: Option<Value>,
    pub border: Option<u8>,
    pub im: Option<u8>,
    pub interrupts: Option<bool>,
    /// Spectrum tape: pause after each block in milliseconds (default 1000).
    pub pause: Option<u16>,
    /// Name of the program file on a disk (default: `name`; on a CPC disk `.BIN` is added if there is no extension).
    pub file_name: Option<String>,
    /// PC Engine, NES, SNES: the size of the ROM in bytes (default: the next power of two).
    pub size: Option<Value>,
    /// NES: the mapper number, submapper, mirroring (`horizontal`, `vertical`, `four`), battery, a `.chr` file for the
    /// CHR ROM (or `chr_ram` bytes of CHR RAM), PRG RAM bytes, whether to write NES 2.0, whether the PRG is banked.
    pub mapper: Option<u16>,
    pub submapper: Option<u8>,
    pub mirroring: Option<String>,
    pub battery: Option<bool>,
    pub chr: Option<String>,
    pub chr_ram: Option<Value>,
    pub prg_ram: Option<Value>,
    pub nes2: Option<bool>,
    pub banked: Option<bool>,
    /// Game Boy: `title` (15 characters, default `name`), `cart_type` (the board byte, for RAM with `ram_size`), `version`.
    /// SNES: `lorom`, `hirom` or `exhirom`; FastROM; the title (21 characters); the cartridge type byte; the RAM size
    /// (a power-of-two exponent in KB); the country code; the version; whether to fix the checksum of a header the
    /// sources wrote themselves (default true).
    pub mapping: Option<String>,
    pub fast: Option<bool>,
    pub title: Option<String>,
    pub cart_type: Option<u8>,
    pub ram_size: Option<u8>,
    pub country: Option<u8>,
    pub version: Option<u8>,
    pub fix_checksum: Option<bool>,
    /// VIC-20: the memory the BASIC program starts in (`unexpanded` $1001, `3k` $0401, `8k` or more $1201). Amiga: the
    /// memory the hunks load into (`any`, `chip`, `fast`), whether to write `HUNK_SYMBOL` blocks, the ADF
    /// file system (`ofs` default, `ffs`), whether the disk boots (default true), the startup sequence text (default
    /// the program's name).
    pub memory: Option<String>,
    pub hunk_symbols: Option<bool>,
    pub fs: Option<String>,
    pub bootable: Option<bool>,
    pub startup: Option<String>,
    /// Genesis: header texts (`title` is the domestic and overseas name), `serial`, `copyright`, `region` (`JUE`), `devices`,
    /// `console` (`megadrive` or `genesis`), `stack` (the initial stack pointer).
    pub serial: Option<String>,
    pub copyright: Option<String>,
    pub region: Option<String>,
    pub devices: Option<String>,
    pub console: Option<String>,
    pub stack: Option<Value>,
    /// Neo Geo: the game number and the files of the other regions (`s` fix, `c` interleaved sprites, `m` Z80, `v1`/`v2` samples).
    pub ngh: Option<u32>,
    pub s: Option<String>,
    pub c: Option<String>,
    pub m: Option<String>,
    pub v1: Option<String>,
    pub v2: Option<String>,
    /// Mega-CD: a file with the region security code (the first $584 bytes of the initial program). Neo Geo: the
    /// security code, or a cartridge program file holding it. 32X: Sega's initial program, or a cartridge holding it.
    pub security: Option<String>,
    /// PC Engine CD: a System Card ROM (any version), from which the licence notice and the IPL text the BIOS checks are copied.
    pub system_card: Option<String>,
    /// X68000 floppy: a file with the boot sector's code (without it the disk is a data disk).
    pub ipl: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub machine: Machine,
    /// CPU for `generic`: `6502` or `z80`.
    pub cpu: Option<String>,
    /// The syntax of the 8-bit sources: `native` (default), or vasm's `oldstyle` / `std`.
    pub syntax: Option<String>,
    /// The file to write, relative to the layout file; the extension chooses the kind of image. `rcld -o` overrides.
    pub output: Option<String>,
    /// Name of the program (tape header, disk file, cartridge); default: the output's file name.
    pub name: Option<String>,
    /// Where the program starts: an address or a symbol.
    pub entry: Option<Value>,
    pub fill: Option<u8>,
    /// An ld65 `.cfg` file: its MEMORY areas become regions and its SEGMENTS placement rules.
    pub cfg: Option<String>,
    #[serde(default)]
    pub gaps: Gaps,
    #[serde(default)]
    pub input: Vec<Input>,
    #[serde(default)]
    pub region: Vec<Region>,
    #[serde(default)]
    pub segment: Vec<SegmentRule>,
    #[serde(default)]
    pub reserve: Vec<Reserve>,
    #[serde(default)]
    pub file: Vec<ExtraFile>,
    /// `NAME = value` constants for the assembler.
    #[serde(default)]
    pub define: BTreeMap<String, i64>,
    #[serde(default)]
    pub options: Options,
}

pub fn parse(text: &str) -> Result<Layout, String> {
    toml::from_str(text).map_err(|e| e.to_string())
}

/// A number from a layout value; text is read as a number (`"$C000"`) here, symbols are the caller's job.
pub fn number(v: &Value) -> Result<i64, String> {
    match v {
        Value::Int(i) => Ok(*i),
        Value::Text(t) => rc_common::parse_number(t),
    }
}

pub fn address(v: &Value, what: &str) -> Result<u16, String> {
    let n = number(v).map_err(|e| format!("{what}: {e}"))?;
    u16::try_from(n).map_err(|_| format!("{what}: {n:#X} does not fit in 16 bits"))
}
