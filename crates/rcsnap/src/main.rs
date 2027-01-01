use clap::{Parser, Subcommand};
use rc_common::json::Json;
use rc_common::report::{Failure, Report, Tool, Written, fail, strings};
use rc_common::{create_folder, parse_args, read_file};
use rcsnap::carts;
use rcsnap::spectrum::{self, Format, Spec};
use rcsnap::{Image, zx81};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "rcsnap",
    version,
    about = "Look inside, convert and build snapshots and cartridges",
    long_about = "Look inside, convert and build snapshots and cartridges.\n\n\
        ZX Spectrum .z80, .sna and .szx convert into one another; ZX81 .p/.81/.p81, Amstrad CPC .sna, C64 .crt and \
        CPC Plus .cpr can be listed, dumped and (where it makes sense) converted. The kind of a file is decided \
        by its content, then by its extension.\n\n\
        Nothing overwrites an existing file without --force."
)]
struct Cli {
    /// Print the outcome as one JSON document on standard output.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show what is in the file: registers, memory, paging; name, chips, pages.
    Info { file: PathBuf },
    /// Convert to another format (by the output's extension).
    Convert {
        input: PathBuf,
        output: PathBuf,
        /// CPC .sna: the version to write (1, 2 or 3; default: keep).
        #[arg(long)]
        version: Option<u8>,
        /// Name for a .p81 or .crt (default: the output file name without extension).
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        force: bool,
    },
    /// Write the memory of a snapshot as a flat file (to standard output without -o).
    Dump {
        file: PathBuf,
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
        /// Only this part of the CPU address space: START:LENGTH, e.g. 0x8000:0x100.
        #[arg(long, value_name = "START:LEN")]
        range: Option<String>,
        /// 128K Spectrum: write this RAM bank (0-7) instead of the CPU's view.
        #[arg(long)]
        bank: Option<u8>,
        #[arg(long)]
        force: bool,
    },
    /// Write the chips of a .crt or the pages of a .cpr as files.
    Extract {
        file: PathBuf,
        #[arg(long, short = 'd')]
        dir: Option<PathBuf>,
        #[arg(long)]
        force: bool,
    },
    /// Make a 48K ZX Spectrum snapshot from programs (.z80, .sna or .szx by the output's extension).
    Create {
        output: PathBuf,
        /// Put a file in memory: ADDRESS:FILE (repeatable), e.g. 0x8000:game.bin.
        #[arg(long = "load", short = 'l', value_name = "ADDR:FILE", required = true)]
        loads: Vec<String>,
        /// Address to start at (default: the first --load address).
        #[arg(long, value_parser = parse_u16)]
        pc: Option<u16>,
        /// Stack pointer (default 0, the top of memory).
        #[arg(long, value_parser = parse_u16)]
        sp: Option<u16>,
        /// Border colour 0-7 (default 7).
        #[arg(long, default_value_t = 7)]
        border: u8,
        /// Interrupt mode 0-2 (default 1).
        #[arg(long, default_value_t = 1)]
        im: u8,
        /// Start with interrupts enabled (the default is disabled).
        #[arg(long)]
        ei: bool,
        #[arg(long)]
        force: bool,
    },
}

fn parse_u16(text: &str) -> Result<u16, String> {
    rc_common::parse_address(text)
}

const TOOL: Tool = Tool {
    name: "rcsnap",
    version: env!("CARGO_PKG_VERSION"),
    failure: 2,
};

fn main() -> ExitCode {
    let cli = parse_args!(Cli, TOOL, std::env::args_os());
    TOOL.finish(cli.json, run(cli))
}

fn read(path: &Path) -> Result<(Image, usize), Failure> {
    let bytes = read_file(path)?;
    let n = bytes.len();
    Ok((rcsnap::open(&path.to_string_lossy(), &bytes)?, n))
}

fn ext(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn note(notes: &mut Vec<String>, text: impl Into<String>) {
    let text = text.into();
    rc_common::err(&format!("rcsnap: note: {text}\n"));
    notes.push(text);
}

fn run(cli: Cli) -> Result<Report, Failure> {
    let json = cli.json;
    let mut written = Written::default();
    let result = match cli.command {
        Command::Info { file } => {
            let (image, len) = read(&file)?;
            let info = rcsnap::info(&image, len);
            if !json {
                let mut text = String::new();
                for (k, v) in &info.fields {
                    text.push_str(&format!("{:<22}{v}\n", format!("{k}:")));
                }
                for item in &info.items {
                    text.push_str(&format!("  {item}\n"));
                }
                rc_common::out(&text);
            }
            let details = ("details".to_string(), strings(info.items));
            let fields = info.fields.into_iter().map(|(k, v)| (k, Json::Str(v)));
            Json::Obj(fields.chain([details]).collect())
        }
        Command::Convert {
            input,
            output,
            version,
            name,
            force,
        } => {
            let mut notes = Vec::new();
            let bytes = convert(&input, &output, version, name, &mut notes)?;
            written.write(&output, &bytes, force)?;
            written.with([("notes", strings(notes))])
        }
        Command::Dump {
            file,
            output,
            range,
            bank,
            force,
        } => {
            let (image, _) = read(&file)?;
            let range = range.as_deref().map(parse_range).transpose()?;
            let bytes = match (&image, bank) {
                (Image::Spectrum { spec, .. }, Some(b)) => match &spec.ram {
                    spectrum::Ram::Banks(banks) if b < 8 => banks[b as usize].clone(),
                    spectrum::Ram::Banks(_) => return fail("--bank takes 0-7".to_string()),
                    spectrum::Ram::K48(_) => {
                        return fail("--bank works on 128K snapshots; this one is 48K".to_string());
                    }
                },
                (_, Some(_)) => {
                    return fail("--bank works on 128K Spectrum snapshots only".to_string());
                }
                (Image::Spectrum { spec, .. }, None) => match range {
                    Some((start, len)) => spec.read(start, len)?,
                    None => spec.address_space(),
                },
                (Image::CpcSna(s), None) => slice_of(&s.ram, 0, range)?,
                (Image::Zx81 { content, .. }, None) => slice_of(&content.data, 0x4009, range)?,
                _ => {
                    return fail(
                        "only snapshots have memory to dump; use extract for cartridges"
                            .to_string(),
                    );
                }
            };
            match output {
                Some(path) => written.write(&path, &bytes, force)?,
                None if json => {
                    return Ok(written
                        .with([
                            ("bytes", Json::num(bytes.len())),
                            ("hex", Json::hex(&bytes)),
                        ])
                        .into());
                }
                None => rc_common::out_bytes(&bytes),
            }
            written.with([("bytes", Json::num(bytes.len())), ("hex", Json::Null)])
        }
        Command::Extract { file, dir, force } => {
            let (image, _) = read(&file)?;
            let files: Vec<(String, Vec<u8>)> = match image {
                Image::Crt(c) => c
                    .chips
                    .iter()
                    .enumerate()
                    .map(|(n, ch)| {
                        (
                            format!(
                                "chip{:02}-bank{}-{:04X}.bin",
                                n + 1,
                                ch.bank,
                                ch.load_address
                            ),
                            ch.data.clone(),
                        )
                    })
                    .collect(),
                Image::Cpr(c) => c
                    .pages
                    .iter()
                    .map(|p| (format!("page{:02}.bin", p.bank), p.data.clone()))
                    .collect(),
                Image::Car(c) => vec![("cartridge.bin".to_string(), c.rom().to_vec())],
                _ => {
                    return fail(
                        "extract works on cartridges (.crt, .cpr, .car); use dump for snapshots"
                            .to_string(),
                    );
                }
            };
            let dir = dir.unwrap_or_else(|| PathBuf::from("."));
            create_folder(&dir)?;
            for (name, bytes) in &files {
                written.write(&dir.join(name), bytes, force)?;
                rc_common::err(&format!("rcsnap: {name} ({} bytes)\n", bytes.len()));
            }
            written.with([])
        }
        Command::Create {
            output,
            loads,
            pc,
            sp,
            border,
            im,
            ei,
            force,
        } => {
            let format = Format::from_extension(&output.to_string_lossy())
                .ok_or("the output must end in .z80, .sna or .szx")?;
            if border > 7 || im > 2 {
                return fail("--border takes 0-7 and --im 0-2".to_string());
            }
            let mut first = None;
            let mut spec = Spec::blank48(0);
            for l in &loads {
                let (addr, file) = l
                    .split_once(':')
                    .ok_or_else(|| format!("--load wants ADDRESS:FILE, not \"{l}\""))?;
                let addr = rc_common::parse_address(addr)?;
                let data = read_file(Path::new(file))?;
                spec.poke(addr, &data)?;
                first.get_or_insert(addr);
                rc_common::err(&format!(
                    "rcsnap: {file} -> {addr:#06X}..{:#06X}\n",
                    addr as usize + data.len().max(1) - 1
                ));
            }
            spec.cpu.pc = pc.or(first).expect("at least one --load");
            spec.cpu.sp = sp.unwrap_or(0);
            spec.cpu.im = im;
            spec.cpu.iff1 = ei;
            spec.cpu.iff2 = ei;
            spec.border = border;
            let bytes = spectrum::write(&spec, format)?;
            written.write(&output, &bytes, force)?;
            written.with([
                ("pc", Json::num(spec.cpu.pc)),
                ("sp", Json::num(spec.cpu.sp)),
            ])
        }
    };
    Ok(result.into())
}

fn parse_range(text: &str) -> Result<(u16, usize), String> {
    let (a, l) = text.split_once(':').ok_or("--range wants START:LENGTH")?;
    let start = rc_common::parse_address(a)?;
    let len = rc_common::parse_number(l)?;
    if len <= 0 {
        return Err("the length must be positive".to_string());
    }
    Ok((start, len as usize))
}

/// `data` starts at CPU address `base`; the range (if any) is in CPU addresses.
fn slice_of(data: &[u8], base: usize, range: Option<(u16, usize)>) -> Result<Vec<u8>, String> {
    let Some((start, len)) = range else {
        return Ok(data.to_vec());
    };
    let from = (start as usize)
        .checked_sub(base)
        .ok_or_else(|| format!("{start:#06X} is below the start of the data ({base:#06X})"))?;
    data.get(from..from + len)
        .map(<[u8]>::to_vec)
        .ok_or_else(|| format!("{len} bytes from {start:#06X} run past the end of the data"))
}

fn convert(
    input: &Path,
    output: &Path,
    version: Option<u8>,
    name: Option<String>,
    notes: &mut Vec<String>,
) -> Result<Vec<u8>, Failure> {
    let out_ext = ext(output);
    let default_name = || name.clone().unwrap_or_else(|| stem(output));
    // A raw ROM image is the one input that has no signature.
    if matches!(ext(input).as_str(), "bin" | "rom") {
        let raw = read_file(input)?;
        let bytes = match out_ext.as_str() {
            "crt" => c64_cartridge::write(&carts::crt_from_raw(&default_name(), &raw)?),
            "cpr" => {
                let (cart, n) = carts::cpr_from_raw(&raw)?;
                if let Some(n) = n {
                    note(notes, n);
                }
                cpc_cartridge::write(&cart).map_err(|e| e.to_string())?
            }
            "car" => atari_media::Cartridge::parse_raw(&raw, None)?.to_car(),
            _ => {
                return fail(
                    "a raw image converts to .crt (8K or 16K), .cpr or Atari .car (8K or 16K)"
                        .to_string(),
                );
            }
        };
        return Ok(bytes);
    }
    let (image, _) = read(input)?;
    let bytes = match image {
        Image::Spectrum { spec, .. } => {
            let to = Format::from_extension(&output.to_string_lossy())
                .ok_or("a Spectrum snapshot converts to .z80, .sna or .szx")?;
            for n in spectrum::losses(&spec, to)? {
                note(notes, n);
            }
            spectrum::write(&spec, to)?
        }
        Image::Zx81 { content, .. } => match out_ext.as_str() {
            "p81" => zx81::write_p81(&default_name(), &content.data)?,
            "p" | "81" => content.data,
            _ => return fail("a ZX81 program converts to .p, .81 or .p81".to_string()),
        },
        Image::CpcSna(mut s) => {
            if out_ext != "sna" {
                return fail("a CPC snapshot converts to .sna (--version 1, 2 or 3)".to_string());
            }
            if let Some(v) = version {
                if !(1..=3).contains(&v) {
                    return fail("--version takes 1, 2 or 3".to_string());
                }
                if v < s.version {
                    note(
                        notes,
                        format!(
                            "version {v} does not record the fields version {} added",
                            s.version
                        ),
                    );
                }
                if v > s.version {
                    note(
                        notes,
                        format!(
                            "version {v} fields not present in the source are written as zeros"
                        ),
                    );
                }
                s.version = v;
            }
            cpc_snapshot::write(&s).map_err(|e| e.to_string())?
        }
        Image::Crt(c) => match out_ext.as_str() {
            "bin" | "rom" => carts::raw_from_crt(&c)?,
            "crt" => c64_cartridge::write(&c),
            _ => {
                return fail(
                    "a .crt converts to .bin / .rom (plain cartridges) or .crt".to_string(),
                );
            }
        },
        Image::Car(c) => match out_ext.as_str() {
            "bin" | "rom" => c.rom().to_vec(),
            "car" => c.to_car(),
            _ => return fail("an Atari .car converts to .bin / .rom or .car".to_string()),
        },
        Image::Cpr(c) => match out_ext.as_str() {
            "bin" | "rom" => carts::raw_from_cpr(&c)?,
            "cpr" => cpc_cartridge::write(&c).map_err(|e| e.to_string())?,
            _ => return fail("a .cpr converts to .bin / .rom or .cpr".to_string()),
        },
    };
    Ok(bytes)
}
