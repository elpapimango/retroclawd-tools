use clap::{Parser, ValueEnum};
use rc_common::{Diag, parse_number, write_file};
use rcasm::{Cpu, DiskFiles, Options, SymbolStyle};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "rcasm",
    version,
    about = "Two-pass assembler for the 6502, the Z80, the 65816, the SPC700, the SH-2, the HuC6280 and the 68000 family (68000 to 68040)",
    long_about = "Two-pass assembler for the 6502 and the Z80 with one shared syntax.\n\n\
        Labels (`name:`, local `@name`), `=`/`equ`, expressions, .org .byte .word .text .fill .align \
        .incbin .include .macro/.endm .if/.else/.endif .cpu .illegal .assert .error, `;` comments.\n\
        Writes a flat binary (or a .prg), a symbol file and a listing."
)]
struct Cli {
    /// The source file.
    source: PathBuf,

    /// CPU: 6502 (also 6507, 6510, 8502), 65sc02 (Atari Lynx), z80, huc6280, 65816, spc700, sh2 or 68000, 68008, 68010, 68020, 68030, 68040. A `.cpu` directive in the source can say it instead.
    #[arg(long, short = 'c')]
    cpu: Option<String>,

    /// Output file.
    #[arg(long, short = 'o')]
    output: Option<PathBuf>,

    /// What to write to the output file.
    #[arg(long, short = 'f', value_enum, default_value = "bin")]
    format: Format,

    /// Byte used between segments in `bin` and `prg` output.
    #[arg(long, default_value = "0", value_parser = parse_byte)]
    fill: u8,

    /// Write the symbol file here.
    #[arg(long, short = 's')]
    symbols: Option<PathBuf>,

    /// Symbol file style.
    #[arg(long, value_enum, default_value = "rc")]
    symbols_style: Style,

    /// Include constants (`=`, `equ`, -D) in the symbol file, not only labels.
    #[arg(long)]
    all_symbols: bool,

    /// Write a listing here.
    #[arg(long, short = 'l')]
    listing: Option<PathBuf>,

    /// Write debug information (`.rcdbg`: source line to address, labels) here.
    #[arg(long)]
    debug_info: Option<PathBuf>,

    /// Allow the undocumented 6502 opcodes.
    #[arg(long)]
    illegal: bool,

    /// Source syntax: native (rcasm's own, with the ca65 directives), oldstyle or std (vasm's modules).
    #[arg(long, default_value = "native", value_parser = parse_syntax)]
    syntax: rcasm::Syntax,

    /// Define a constant: NAME or NAME=VALUE (VALUE is 1 when left out).
    #[arg(short = 'D', value_name = "NAME[=VALUE]")]
    define: Vec<String>,

    /// Directory searched for .include / .incbin files (repeatable).
    #[arg(short = 'I', value_name = "DIR")]
    include: Vec<PathBuf>,

    /// Assemble and report errors, write nothing.
    #[arg(long)]
    check: bool,

    /// Treat warnings as errors: nothing is written and the exit status is 1.
    #[arg(long)]
    deny_warnings: bool,

    /// Do not print warnings (--deny-warnings still counts them).
    #[arg(long)]
    no_warnings: bool,

    /// Overwrite output files that already exist.
    #[arg(long)]
    force: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    /// One flat image from the lowest to the highest address.
    Bin,
    /// A .prg: the load address, then the flat image.
    Prg,
    /// 68000 only: a relocatable GEMDOS executable (`.PRG`) with text, data and bss sections.
    Gemdos,
    /// One file per segment: `<output>.<address>.bin`.
    Segments,
    /// A relocatable object (`.rco`) for `rcld` and `rcar`.
    Object,
}

#[derive(Clone, Copy, ValueEnum)]
enum Style {
    Rc,
    Vice,
}

fn parse_byte(text: &str) -> Result<u8, String> {
    let v = parse_number(text)?;
    u8::try_from(v).map_err(|_| format!("\"{text}\" does not fit in a byte"))
}

fn fail(message: impl std::fmt::Display) -> ExitCode {
    eprintln!("rcasm: {message}");
    ExitCode::from(1)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Some(model) = cli.cpu.as_deref().and_then(rcasm::m68k::parse_model) {
        return run_68000(&cli, model);
    }
    if matches!(cli.format, Format::Gemdos) {
        return fail("--format gemdos is for --cpu 68000");
    }
    let cpu = match cli.cpu.as_deref() {
        None => None,
        Some(name) => match Cpu::parse(name) {
            Some(c) => Some(c),
            None => return fail(format!("unknown CPU \"{name}\" (6502 or z80)")),
        },
    };
    let mut defines = Vec::new();
    for d in &cli.define {
        let (name, value) = match d.split_once('=') {
            Some((n, v)) => match parse_number(v) {
                Ok(v) => (n, v),
                Err(e) => return fail(format!("-D {d}: {e}")),
            },
            None => (d.as_str(), 1),
        };
        defines.push((name.to_string(), value));
    }
    let source = match std::fs::read(&cli.source) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => return fail(format!("cannot read {}: {e}", cli.source.display())),
    };
    let opts = Options {
        cpu,
        illegal: cli.illegal,
        include_dirs: cli.include.clone(),
        defines,
        object: false,
        syntax: cli.syntax,
    };
    let name = cli.source.to_string_lossy().into_owned();
    if matches!(cli.format, Format::Object) {
        return run_object(&cli, &name, &source, &opts);
    }
    let asm = match rcasm::assemble(&name, &source, &opts, &DiskFiles) {
        Ok(a) => a,
        Err(errors) => {
            report(&errors);
            return ExitCode::from(1);
        }
    };
    if !accept_warnings(&cli, &asm.warnings) {
        return ExitCode::from(1);
    }
    let total: usize = asm.segments.iter().map(|s| s.bytes.len()).sum();
    if cli.check {
        eprintln!(
            "rcasm: ok, {total} bytes in {} segment(s)",
            asm.segments.len()
        );
        return ExitCode::SUCCESS;
    }
    let Some(output) = cli.output.as_ref() else {
        return fail("no output file: give -o <file> (or --check)");
    };
    let result = (|| -> Result<(), String> {
        match cli.format {
            Format::Bin => {
                let (_, image) = rcasm::flat_image(&asm, cli.fill)?;
                write_file(output, &image, cli.force)?;
            }
            Format::Prg => {
                let image = rcasm::prg_image(&asm, cli.fill)?;
                write_file(output, &image, cli.force)?;
            }
            Format::Gemdos | Format::Object => unreachable!("handled above"),
            Format::Segments => {
                if asm.segments.is_empty() {
                    return Err("the program produced no bytes".to_string());
                }
                for seg in &asm.segments {
                    let mut file = output.as_os_str().to_owned();
                    file.push(format!(".{:04X}.bin", seg.start));
                    write_file(&PathBuf::from(file), &seg.bytes, cli.force)?;
                }
            }
        }
        if let Some(path) = &cli.symbols {
            let style = match cli.symbols_style {
                Style::Rc => SymbolStyle::Rc,
                Style::Vice => SymbolStyle::Vice,
            };
            let text = rcasm::symbols_text(&asm, cli.all_symbols, style);
            write_file(path, text.as_bytes(), cli.force)?;
        }
        if let Some(path) = &cli.listing {
            write_file(path, rcasm::listing_text(&asm).as_bytes(), cli.force)?;
        }
        if let Some(path) = &cli.debug_info {
            write_file(
                path,
                rcasm::debug_info(&asm).to_text().as_bytes(),
                cli.force,
            )?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        return fail(e);
    }
    let ranges: Vec<String> = asm
        .segments
        .iter()
        .map(|s| format!("${:04X}-${:04X}", s.start, s.end() - 1))
        .collect();
    eprintln!("rcasm: {total} bytes ({})", ranges.join(", "));
    ExitCode::SUCCESS
}

/// `--format object`: a relocatable `.rco`.
fn run_object(cli: &Cli, name: &str, source: &str, opts: &Options) -> ExitCode {
    let (object, warnings) =
        match rcasm::assemble_object_with_warnings(name, source, opts, &DiskFiles) {
            Ok(o) => o,
            Err(errors) => {
                report(&errors);
                return ExitCode::from(1);
            }
        };
    if !accept_warnings(cli, &warnings) {
        return ExitCode::from(1);
    }
    let summary = format!(
        "{} section(s), {} symbol(s), {} relocation(s)",
        object.sections.len(),
        object.symbols.len(),
        object.relocs.len()
    );
    if cli.check {
        eprintln!("rcasm: ok, {summary}");
        return ExitCode::SUCCESS;
    }
    let Some(output) = cli.output.as_ref() else {
        return fail("no output file: give -o <file> (or --check)");
    };
    if let Err(e) = write_file(output, &object.encode(), cli.force) {
        return fail(e);
    }
    eprintln!("rcasm: {summary}");
    ExitCode::SUCCESS
}

/// `--cpu 68000`: the 68000 back end. `bin` is a flat image at `.org`; `gemdos` is a relocatable `.PRG`.
fn run_68000(cli: &Cli, model: m68k::Model) -> ExitCode {
    use rcasm::m68k::{M68kOptions, assemble_m68k_for, listing_text, symbols_text};
    let mut defines = Vec::new();
    for d in &cli.define {
        let (name, value) = match d.split_once('=') {
            Some((n, v)) => match parse_number(v) {
                Ok(v) => (n, v),
                Err(e) => return fail(format!("-D {d}: {e}")),
            },
            None => (d.as_str(), 1),
        };
        defines.push((name.to_string(), value));
    }
    let source = match std::fs::read(&cli.source) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => return fail(format!("cannot read {}: {e}", cli.source.display())),
    };
    let relocatable = matches!(cli.format, Format::Gemdos);
    let object = matches!(cli.format, Format::Object);
    if matches!(cli.format, Format::Prg | Format::Segments) {
        return fail(
            "for the 68000 the formats are bin (a flat image at .org), gemdos (a relocatable .PRG) and object (.rco)",
        );
    }
    let opts = M68kOptions {
        relocatable,
        object,
        include_dirs: cli.include.clone(),
        defines,
    };
    let name = cli.source.to_string_lossy().into_owned();
    let asm = match assemble_m68k_for(model, &name, &source, &opts, &DiskFiles) {
        Ok(a) => a,
        Err(errors) => {
            report(&errors);
            return ExitCode::from(1);
        }
    };
    let summary = format!(
        "text {} bytes, data {} bytes, bss {} bytes{}",
        asm.text.len(),
        asm.data.len(),
        asm.bss,
        if object {
            let o = asm.object.as_ref();
            format!(
                ", {} symbol(s), {} relocation(s)",
                o.map_or(0, |o| o.symbols.len()),
                o.map_or(0, |o| o.relocs.len())
            )
        } else if relocatable {
            format!(", {} relocations", asm.relocs.len())
        } else {
            format!(", origin ${:06X}", asm.origin)
        }
    );
    if cli.check {
        eprintln!("rcasm: ok, {summary}");
        return ExitCode::SUCCESS;
    }
    let Some(output) = cli.output.as_ref() else {
        return fail("no output file: give -o <file> (or --check)");
    };
    let result = (|| -> Result<(), String> {
        if let Some(o) = &asm.object {
            write_file(output, &o.encode(), cli.force)?;
        } else if relocatable {
            let prg = rc_common::prg::Prg {
                text: asm.text.clone(),
                data: asm.data.clone(),
                bss: asm.bss,
                symbols: Vec::new(),
                flags: 0,
                fixups: asm.relocs.clone(),
            };
            write_file(output, &prg.to_bytes(), cli.force)?;
        } else {
            let image = asm.image();
            if image.is_empty() {
                return Err("the program produced no bytes".to_string());
            }
            write_file(output, &image, cli.force)?;
        }
        if let Some(path) = &cli.symbols {
            write_file(
                path,
                symbols_text(&asm, cli.all_symbols).as_bytes(),
                cli.force,
            )?;
        }
        if let Some(path) = &cli.listing {
            write_file(path, listing_text(&asm).as_bytes(), cli.force)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        return fail(e);
    }
    eprintln!("rcasm: {summary}");
    ExitCode::SUCCESS
}

/// Prints the warnings (unless --no-warnings); false when --deny-warnings turns them into a failure.
fn accept_warnings(cli: &Cli, warnings: &[Diag]) -> bool {
    if !cli.no_warnings {
        for w in warnings {
            eprintln!("{w}");
        }
    }
    let denied = cli.deny_warnings && !warnings.is_empty();
    if denied {
        eprintln!(
            "rcasm: {} warning(s), refused by --deny-warnings",
            warnings.len()
        );
    }
    !denied
}

fn report(errors: &[Diag]) {
    for e in errors {
        eprintln!("{e}");
    }
    eprintln!("rcasm: {} error(s)", errors.len());
}

fn parse_syntax(s: &str) -> Result<rcasm::Syntax, String> {
    rcasm::Syntax::parse(s).ok_or_else(|| format!("unknown syntax {s}: native, oldstyle or std"))
}
