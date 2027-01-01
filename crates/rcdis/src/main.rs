use clap::Parser;
use machine::SymbolTable;
use rc_common::{parse_address, write_file};
use rcasm::Cpu;
use rcdis::{Disassembly, Options, disassemble};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "rcdis",
    version,
    about = "Disassembler for the 6502, the Z80, the 68000 family (68000 to 68040) and others that writes source rcasm assembles back",
    long_about = "Disassembler for the 6502 and the Z80. The output is rcasm source: assembling it gives \
        the input bytes back (rcdis checks every instruction).\n\n\
        Without --entry/--follow every byte is decoded in order (linear). With them, jumps, calls and \
        branches are followed from the entry points and everything else stays data."
)]
struct Cli {
    /// The file to disassemble: a raw binary, or a .prg (the load address is read from its header).
    file: PathBuf,

    /// CPU: 6502 (also 6510, 8502), 65sc02, z80, sm83 (Game Boy), huc6280, 65816, spc700, sh2, v30 or 68000 to 68040.
    #[arg(long, short = 'c')]
    cpu: String,

    /// Address of the first byte (needed for raw files; a .prg brings its own).
    #[arg(long)]
    org: Option<String>,

    /// Treat the file as a .prg: the first two bytes are the load address.
    #[arg(long)]
    prg: bool,

    /// Skip this many bytes at the start of the file (after a .prg header).
    #[arg(long, default_value_t = 0)]
    skip: usize,

    /// Use only this many bytes.
    #[arg(long)]
    length: Option<usize>,

    /// Entry point: follow the flow of control from here (repeatable).
    #[arg(long, short = 'e', value_name = "ADDR")]
    entry: Vec<String>,

    /// Follow the flow of control from the first address.
    #[arg(long)]
    follow: bool,

    /// Addresses START-END (inclusive) that are data (repeatable).
    #[arg(long, value_name = "START-END")]
    data: Vec<String>,

    /// Symbol file naming addresses (NAME = $1234, NAME 1234, VICE labels); repeatable.
    #[arg(long, short = 's', value_name = "FILE")]
    symbols: Vec<PathBuf>,

    /// Add `; ADDR: BYTES` to every line.
    #[arg(long)]
    addresses: bool,

    /// 65816: the accumulator is 16 bits wide at the start (`REP`/`SEP` are followed).
    #[arg(long)]
    m16: bool,

    /// 65816: the index registers are 16 bits wide at the start.
    #[arg(long)]
    x16: bool,

    /// Write the source here instead of the terminal.
    #[arg(long, short = 'o')]
    output: Option<PathBuf>,

    /// Overwrite the output file if it exists.
    #[arg(long)]
    force: bool,
}

fn fail(message: impl std::fmt::Display) -> ExitCode {
    rc_common::err(&format!("rcdis: {message}\n"));
    ExitCode::from(1)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Some(model) = rcdis::m68k::parse_model(&cli.cpu) {
        return run_68000(&cli, model);
    }
    if matches!(
        cli.cpu.trim().to_ascii_lowercase().as_str(),
        "65816" | "65c816" | "w65c816" | "wdc65816" | "snes"
    ) {
        return run_65816(&cli);
    }
    if Cpu::parse(&cli.cpu) == Some(Cpu::Sh2) {
        return run_sweep(&cli, "SH-2", |body, org, comments| {
            rcdis::sh2::disassemble(body, &rcdis::sh2::Sh2Options { org, comments })
        });
    }
    if Cpu::parse(&cli.cpu) == Some(Cpu::V30) {
        return run_sweep(&cli, "V30", |body, org, comments| {
            rcdis::v30::disassemble(body, &rcdis::v30::V30Options { org, comments })
        });
    }
    let Some(cpu) = Cpu::parse(&cli.cpu) else {
        return fail(format!(
            "unknown CPU \"{}\" (6502, 65sc02, z80, huc6280, 65816, spc700, sh2, v30, sm83, 68000, 68008, 68010, 68020, 68030 or 68040)",
            cli.cpu
        ));
    };
    let raw = match std::fs::read(&cli.file) {
        Ok(b) => b,
        Err(e) => return fail(format!("cannot read {}: {e}", cli.file.display())),
    };
    let is_prg = cli.prg
        || cli
            .file
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("prg"));
    let (header_org, body) = if is_prg {
        if raw.len() < 2 {
            return fail(format!("{} is too short for a .prg", cli.file.display()));
        }
        (Some(u16::from_le_bytes([raw[0], raw[1]])), &raw[2..])
    } else {
        (None, &raw[..])
    };
    let org = match (&cli.org, header_org) {
        (Some(o), _) => match parse_address(o) {
            Ok(a) => a,
            Err(e) => return fail(format!("--org: {e}")),
        },
        (None, Some(a)) => a,
        (None, None) => return fail("a raw file needs --org <address>"),
    };
    if cli.skip > body.len() {
        return fail(format!("--skip {} is past the end of the file", cli.skip));
    }
    let body = &body[cli.skip..];
    let body = &body[..cli.length.map_or(body.len(), |l| l.min(body.len()))];
    let org = match u16::try_from(org as usize + cli.skip) {
        Ok(a) => a,
        Err(_) => return fail("the start address passes $FFFF"),
    };

    let mut opts = Options::new(cpu, org);
    for e in &cli.entry {
        match parse_address(e) {
            Ok(a) => opts.entries.push(a),
            Err(m) => return fail(format!("--entry: {m}")),
        }
    }
    if cli.follow && opts.entries.is_empty() {
        opts.entries.push(org);
    }
    for d in &cli.data {
        let Some((s, e)) = d.split_once('-') else {
            return fail(format!("--data {d}: expected START-END"));
        };
        match (parse_address(s), parse_address(e)) {
            (Ok(s), Ok(e)) if s <= e => opts.data.push((s, e)),
            (Ok(_), Ok(_)) => return fail(format!("--data {d}: START is after END")),
            (Err(m), _) | (_, Err(m)) => return fail(format!("--data {d}: {m}")),
        }
    }
    for path in &cli.symbols {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => return fail(format!("cannot read {}: {e}", path.display())),
        };
        match SymbolTable::parse(&text) {
            Ok(t) => opts.symbols.merge(&t),
            Err(e) => return fail(format!("{}: {e}", path.display())),
        }
    }
    opts.comments = cli.addresses;

    let result = match disassemble(body, &opts) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    match &cli.output {
        Some(path) => {
            if let Err(e) = write_file(path, result.source.as_bytes(), cli.force) {
                return fail(e);
            }
        }
        None => rc_common::out(&result.source),
    }
    rc_common::err(&format!(
        "rcdis: {} instructions, {} data bytes, {} labels",
        result.instructions, result.data_bytes, result.labels
    ));
    ExitCode::SUCCESS
}

/// `--cpu 68000`: a linear sweep. A file that starts with `$601A` is a GEMDOS executable: its text segment is
/// disassembled (at `--org`, default 0, which is where a relocatable program counts its addresses from); any other file
/// is raw bytes and needs `--org`.
fn run_68000(cli: &Cli, model: m68k::Model) -> ExitCode {
    use rcdis::m68k::{M68kDisOptions, disassemble_m68k};
    let raw = match std::fs::read(&cli.file) {
        Ok(b) => b,
        Err(e) => return fail(format!("cannot read {}: {e}", cli.file.display())),
    };
    let gemdos = raw.starts_with(&[0x60, 0x1A]);
    let (body, default_org): (Vec<u8>, Option<u32>) = if gemdos {
        match rc_common::prg::parse(&raw) {
            Ok(p) => (p.text, Some(0)),
            Err(e) => return fail(format!("{}: {e}", cli.file.display())),
        }
    } else {
        (raw, None)
    };
    let org = match (&cli.org, default_org) {
        (Some(o), _) => match rc_common::parse_number(o).map(u32::try_from) {
            Ok(Ok(a)) => a,
            Ok(Err(_)) => return fail("--org: out of range"),
            Err(e) => return fail(format!("--org: {e}")),
        },
        (None, Some(a)) => a,
        (None, None) => return fail("a raw file needs --org <address>"),
    };
    if cli.skip > body.len() {
        return fail(format!("--skip {} is past the end of the file", cli.skip));
    }
    let body = &body[cli.skip..];
    let body = &body[..cli.length.map_or(body.len(), |l| l.min(body.len()))];
    let Some(org) = (org as u64)
        .checked_add(cli.skip as u64)
        .and_then(|a| u32::try_from(a).ok())
    else {
        return fail("the start address passes the address space");
    };
    if !cli.entry.is_empty() || cli.follow || !cli.data.is_empty() || !cli.symbols.is_empty() {
        return fail(
            "--entry, --follow, --data and --symbols are for the 8-bit CPUs; the 68000 is a linear sweep",
        );
    }
    let result = match disassemble_m68k(
        body,
        &M68kDisOptions {
            model,
            org,
            comments: cli.addresses,
        },
    ) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    match &cli.output {
        Some(path) => {
            if let Err(e) = write_file(path, result.source.as_bytes(), cli.force) {
                return fail(e);
            }
        }
        None => rc_common::out(&result.source),
    }
    rc_common::err(&format!(
        "rcdis: {} instructions, {} data bytes, {} labels",
        result.instructions, result.data_bytes, result.labels
    ));
    ExitCode::SUCCESS
}

/// `--cpu 65816`: a linear sweep over a raw file or an `.sfc`/`.smc` ROM, with 24-bit addresses.
fn run_65816(cli: &Cli) -> ExitCode {
    let raw = match std::fs::read(&cli.file) {
        Ok(b) => b,
        Err(e) => return fail(format!("cannot read {}: {e}", cli.file.display())),
    };
    let Some(org) = &cli.org else {
        return fail("a 65816 file needs --org <address> (the 24-bit address of its first byte)");
    };
    let org = match rc_common::parse_number(org) {
        Ok(a) if (0..=0xFF_FFFF).contains(&a) => a as u32,
        Ok(a) => return fail(format!("--org {a:#X} is outside 0..16777215")),
        Err(e) => return fail(format!("--org: {e}")),
    };
    if cli.skip > raw.len() {
        return fail(format!("--skip {} is past the end of the file", cli.skip));
    }
    let body = &raw[cli.skip..];
    let body = &body[..cli.length.map_or(body.len(), |l| l.min(body.len()))];
    if !cli.entry.is_empty() || cli.follow || !cli.data.is_empty() || !cli.symbols.is_empty() {
        return fail(
            "the 65816 disassembler is a linear sweep: --entry, --follow, --data and --symbols are not available yet",
        );
    }
    let opts = rcdis::w65816::W65816Options {
        org: org + cli.skip as u32,
        m16: cli.m16,
        x16: cli.x16,
        comments: cli.addresses,
    };
    let result = match rcdis::w65816::disassemble(body, &opts) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    match &cli.output {
        Some(path) => {
            if let Err(e) = write_file(path, result.source.as_bytes(), cli.force) {
                return fail(e);
            }
        }
        None => rc_common::out(&result.source),
    }
    rc_common::err(&format!(
        "rcdis: {} instructions, {} data bytes, {} labels",
        result.instructions, result.data_bytes, result.labels
    ));
    ExitCode::SUCCESS
}

/// `--cpu sh2` and `--cpu v30`: a linear sweep over a raw file, with addresses of more than 16 bits. `sweep` takes the bytes,
/// the address of the first and whether to add comments.
fn run_sweep(
    cli: &Cli,
    name: &str,
    sweep: impl Fn(&[u8], u32, bool) -> Result<Disassembly, String>,
) -> ExitCode {
    let raw = match std::fs::read(&cli.file) {
        Ok(b) => b,
        Err(e) => return fail(format!("cannot read {}: {e}", cli.file.display())),
    };
    let Some(org) = &cli.org else {
        return fail(format!(
            "a raw {name} file needs --org <address> (the address of its first byte)"
        ));
    };
    let org = match rc_common::parse_number(org).map(u32::try_from) {
        Ok(Ok(a)) => a,
        Ok(Err(_)) => return fail("--org: out of range"),
        Err(e) => return fail(format!("--org: {e}")),
    };
    if cli.skip > raw.len() {
        return fail(format!("--skip {} is past the end of the file", cli.skip));
    }
    let body = &raw[cli.skip..];
    let body = &body[..cli.length.map_or(body.len(), |l| l.min(body.len()))];
    if !cli.entry.is_empty() || cli.follow || !cli.data.is_empty() || !cli.symbols.is_empty() {
        return fail(format!(
            "the {name} disassembler is a linear sweep: --entry, --follow, --data and --symbols are not available"
        ));
    }
    let Some(org) = org.checked_add(cli.skip as u32) else {
        return fail("the start address passes the address space");
    };
    let result = match sweep(body, org, cli.addresses) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    match &cli.output {
        Some(path) => {
            if let Err(e) = write_file(path, result.source.as_bytes(), cli.force) {
                return fail(e);
            }
        }
        None => rc_common::out(&result.source),
    }
    rc_common::err(&format!(
        "rcdis: {} instructions, {} data bytes, {} labels",
        result.instructions, result.data_bytes, result.labels
    ));
    ExitCode::SUCCESS
}
