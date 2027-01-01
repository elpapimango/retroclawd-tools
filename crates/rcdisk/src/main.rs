use clap::{Parser, Subcommand};
use rc_common::json::Json;
use rc_common::report::{self, Failure, Report, Tool, Written, fail, rows, strings};
use rc_common::{Diag, create_folder, parse_args, read_file};
use rcdisk::{AddOptions, Disk, FORMATS, ReadOptions};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "rcdisk",
    version,
    about = "Look inside, edit, create and convert disk images",
    long_about = "Look inside, edit, create and convert disk images.\n\n\
        Commodore .d64 (35/40 tracks), .x64, .d71, .d81 are read and written; .g64 is read (its standard \
        sectors) and converts to .d64.\n\n\
        add, rm and rename change IMAGE in place (written atomically); use -o to write a copy instead. \
        Nothing else overwrites an existing file without --force."
)]
struct Cli {
    /// Print the outcome as one JSON document on standard output.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

/// `rcdisk backup ...`
#[derive(Subcommand)]
enum BackupCommand {
    /// Write an empty, formatted backup RAM: `mcd` (8 KiB) or `pce` (2 KiB).
    New {
        kind: String,
        out: PathBuf,
        #[arg(long)]
        force: bool,
    },
    /// Say what the file is: kind, size, formatted or not, free space, bytes of saved data.
    Info { file: PathBuf },
}

/// `rcdisk hd ...`: Atari ST hard disk images (an AHDI root sector, FAT16 partitions).
#[derive(Subcommand)]
enum HdCommand {
    /// Make a disk image with one partition, formatted FAT16.
    New {
        out: PathBuf,
        /// The whole disk (`8M`, `32M`, ...; at most 512M).
        #[arg(long)]
        size: String,
        /// The partition (default: the whole disk but the root sector).
        #[arg(long)]
        partition: Option<String>,
        #[arg(long)]
        force: bool,
    },
    /// Show the partitions and the files in the root directory of one.
    List {
        image: PathBuf,
        #[arg(long, default_value_t = 0)]
        partition: usize,
    },
    /// Copy files into the root directory of a partition (8.3 names), writing IMAGE in place or a copy with -o.
    Add {
        image: PathBuf,
        files: Vec<PathBuf>,
        /// The name on the disk (with one file).
        #[arg(long)]
        name: Option<String>,
        #[arg(long, default_value_t = 0)]
        partition: usize,
        /// Replace a file of the same name.
        #[arg(long)]
        replace: bool,
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
    },
    /// Copy files out of the root directory of a partition.
    Extract {
        image: PathBuf,
        names: Vec<String>,
        #[arg(long, short = 'd')]
        dir: Option<PathBuf>,
        #[arg(long, default_value_t = 0)]
        partition: usize,
        #[arg(long)]
        force: bool,
    },
}

#[derive(Subcommand)]
enum Command {
    /// Console backup RAM files (Mega-CD internal RAM, PC Engine backup RAM): make an empty formatted one, show what a file is.
    Backup {
        #[command(subcommand)]
        action: BackupCommand,
    },
    /// Atari ST hard disk images: AHDI partitions with FAT16.
    Hd {
        #[command(subcommand)]
        action: HdCommand,
    },
    /// Show the directory.
    List { image: PathBuf },
    /// Show facts about the disk: format, name, ID, free blocks.
    Info { image: PathBuf },
    /// Check the disk for damage (broken or shared sector chains, a wrong BAM). Exit status 1 on errors.
    Validate { image: PathBuf },
    /// Copy files out of the image.
    Extract {
        image: PathBuf,
        /// ATR: first raw sector (one-based); requires -o, without file names.
        #[arg(long, value_parser = parse_u16)]
        sector: Option<u16>,
        /// ATR: number of consecutive sectors to extract.
        #[arg(long, requires = "sector")]
        count: Option<u16>,
        /// Names or patterns (`*`, `?`); with none, every file.
        names: Vec<String>,
        /// Directory to write into (created if missing); default: the current directory.
        #[arg(long, short = 'd')]
        dir: Option<PathBuf>,
        /// With a single file: write it to this exact path instead.
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
        /// CP/M: keep the AMSDOS / +3DOS header in the extracted file.
        #[arg(long)]
        keep_header: bool,
        #[arg(long)]
        force: bool,
    },
    /// Put host files on the disk.
    Add {
        image: PathBuf,
        /// ATR: replace whole consecutive sectors from one raw file, starting here (one-based).
        #[arg(long, value_parser = parse_u16)]
        sector: Option<u16>,
        files: Vec<PathBuf>,
        /// Name on the disk (single file only); default: the file name without extension.
        #[arg(long)]
        name: Option<String>,
        /// File type. Commodore: prg, seq or usr (default from the extension: .seq/.txt -> seq, .usr -> usr,
        /// else prg). CP/M with --header: bin or bas.
        #[arg(long = "type", short = 't')]
        kind: Option<String>,
        /// CP/M user area 0-15 (or write the name as `3:NAME.EXT`).
        #[arg(long, default_value_t = 0)]
        user: u8,
        /// CP/M: put an `amsdos` or `plus3dos` header in front of the data (`none` stores the file as it is).
        #[arg(long)]
        header: Option<String>,
        /// Load address for a binary with a header (`0x4000`, `$4000`, `16384`).
        #[arg(long, value_parser = parse_u16)]
        load: Option<u16>,
        /// Entry address for an AMSDOS binary (default: the load address).
        #[arg(long, value_parser = parse_u16)]
        entry: Option<u16>,
        /// Replace files of the same name.
        #[arg(long)]
        replace: bool,
        /// Write the changed image here instead of changing IMAGE.
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
        #[arg(long)]
        force: bool,
    },
    /// Delete files (patterns allowed).
    Rm {
        image: PathBuf,
        names: Vec<String>,
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
        #[arg(long)]
        force: bool,
    },
    /// Rename a file.
    Rename {
        image: PathBuf,
        old: String,
        new: String,
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
        #[arg(long)]
        force: bool,
    },
    /// Make a new, blank, formatted image.
    Create {
        output: PathBuf,
        /// ATR: sector count (default 720). Creates unformatted zero-filled sectors.
        #[arg(long)]
        sectors: Option<u16>,
        /// ATR: 128 or 256 (default 128); first three sectors always have 128 bytes.
        #[arg(long)]
        sector_size: Option<u16>,
        /// One of: d64, d64-40, x64, d71, d81, dsk, dsk-system, dsk-ibm, dsk-plus3, st, st-ss, atr (see `rcdisk formats`;
        /// default: from the output file's extension).
        #[arg(long, short = 'f')]
        format: Option<String>,
        /// Disk name.
        #[arg(long, short = 'n')]
        name: Option<String>,
        /// Two-character disk ID.
        #[arg(long)]
        id: Option<String>,
        #[arg(long)]
        force: bool,
    },
    /// Convert to another format (by the output's extension, or --to).
    Convert {
        input: PathBuf,
        output: PathBuf,
        #[arg(long)]
        to: Option<String>,
        #[arg(long)]
        force: bool,
    },
    /// List the formats create and convert know.
    Formats,
    /// Atari ST: make the boot sector executable with CODE (a raw 68000 program, at most 480 bytes): a BRA.S to
    /// offset 30, the code there, and the checksum word that makes the sector sum to $1234.
    Boot {
        image: PathBuf,
        code: PathBuf,
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
        #[arg(long)]
        force: bool,
    },
}

fn parse_u16(text: &str) -> Result<u16, String> {
    rc_common::parse_address(text)
}

const TOOL: Tool = Tool {
    name: "rcdisk",
    version: env!("CARGO_PKG_VERSION"),
    failure: 1,
};

fn open_image(path: &Path) -> Result<Box<dyn Disk>, Failure> {
    let bytes = read_file(path)?;
    Ok(rcdisk::open(&path.to_string_lossy(), &bytes)
        .map_err(|e| format!("{}: {e}", path.display()))?)
}

/// `.adf` to `.adz` or `.xdf` to `.dim`, or back, byte for byte: `None` when the input and the format are not such a pair.
fn pack_or_unpack(input: &Path, format: &str) -> Result<Option<Vec<u8>>, Failure> {
    let from = input
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let bytes = match (from.as_deref(), format) {
        (Some("adf"), "adz") | (Some("adz"), "adf") => read_file(input)?,
        (Some(from @ "xdf"), "dim") | (Some(from @ "dim"), "xdf") => {
            let packed = rcdisk::x68k::repack(from, format, &read_file(input)?)
                .map_err(|e| format!("{}: {e}", input.display()))?;
            return Ok(Some(packed));
        }
        _ => return Ok(None),
    };
    let disk =
        rcdisk::adz::unpack_if_packed(&bytes).map_err(|e| format!("{}: {e}", input.display()))?;
    if format == "adz" {
        let packed = rcdisk::adz::pack(&disk).map_err(|e| format!("{}: {e}", input.display()))?;
        Ok(Some(packed))
    } else {
        Ok(Some(disk))
    }
}

fn format_for(path: &Path, given: &Option<String>) -> Result<String, String> {
    if let Some(f) = given {
        return Ok(f.to_ascii_lowercase());
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
    {
        Some(e)
            if [
                "d64", "x64", "d71", "d81", "g64", "atr", "msa", "adf", "adz", "xdf", "dim",
            ]
            .contains(&e.as_str()) =>
        {
            Ok(e)
        }
        Some(e) if e == "dsk" || e == "edsk" => Ok("dsk".to_string()),
        Some(e) if e == "st" => Ok("st".to_string()),
        _ => Err(format!(
            "cannot tell the format from \"{}\"; name it .d64/.x64/.d71/.d81/.dsk/.st/.msa/.adf/.adz/.xdf/.dim/.atr or give --format (see `rcdisk formats`)",
            path.display()
        )),
    }
}

/// Where a changed image goes: back to IMAGE (replacing it atomically) or to a new file.
fn save(
    written: &mut Written,
    disk: &dyn Disk,
    image: &Path,
    output: &Option<PathBuf>,
    force: bool,
) -> Result<(), Failure> {
    let bytes = disk.to_bytes();
    match output {
        Some(out) => written.write(out, &bytes, force),
        None => written.write(image, &bytes, true),
    }
}

fn files_json(disk: &dyn Disk) -> Json {
    Json::Arr(
        disk.files()
            .into_iter()
            .map(|f| {
                Json::obj([
                    ("name", Json::str(f.name)),
                    ("name_hex", Json::str(f.name_hex)),
                    ("type", Json::str(f.kind)),
                    ("blocks", Json::Num(f.blocks as i64)),
                    ("size", f.size.map_or(Json::Null, |s| Json::Num(s as i64))),
                    (
                        "flags",
                        Json::Arr(f.flags.into_iter().map(Json::Str).collect()),
                    ),
                ])
            })
            .collect(),
    )
}

fn main() -> ExitCode {
    let cli = parse_args!(Cli, TOOL, std::env::args_os());
    TOOL.finish(cli.json, run(cli))
}

fn read_hard_disk(path: &Path) -> Result<rcdisk::hd::HardDisk, Failure> {
    let bytes = read_file(path)?;
    Ok(rcdisk::hd::HardDisk::parse(bytes).map_err(|e| format!("{}: {e}", path.display()))?)
}

fn run_hd(action: HdCommand, json: bool) -> Result<Json, Failure> {
    use rcdisk::hd::{HardDisk, SECTOR, parse_size, safe_file_name};
    let mut written = Written::default();
    Ok(match action {
        HdCommand::New {
            out,
            size,
            partition,
            force,
        } => {
            let total = parse_size(&size)? / SECTOR as u64;
            let part = match partition {
                Some(p) => parse_size(&p)? / SECTOR as u64,
                None => total.saturating_sub(1),
            };
            let disk = HardDisk::create(total, part)?;
            written.write(&out, disk.bytes(), force)?;
            rc_common::err(&format!(
                "rcdisk: {} ({} sectors, one partition of {} sectors)\n",
                out.display(),
                total,
                part
            ));
            written.with([
                ("sectors", Json::num(total)),
                ("partition_sectors", Json::num(part)),
            ])
        }
        HdCommand::List { image, partition } => {
            let disk = read_hard_disk(&image)?;
            if json {
                let partitions = disk.partitions()?;
                let partitions = partitions.iter().enumerate().map(|(i, p)| {
                    Json::obj([
                        ("index", Json::num(i)),
                        ("id", Json::str(p.id_text())),
                        ("start_sector", Json::num(p.start)),
                        ("sectors", Json::num(p.size)),
                        ("bootable", Json::Bool(p.flag & 0x80 != 0)),
                    ])
                });
                let files = disk.list(partition)?.into_iter().map(|e| {
                    Json::obj([
                        ("name", Json::str(e.name)),
                        ("size", Json::num(e.size)),
                        ("directory", Json::Bool(e.directory)),
                    ])
                });
                return Ok(Json::obj([
                    ("partitions", Json::Arr(partitions.collect())),
                    ("partition", Json::num(partition)),
                    ("files", Json::Arr(files.collect())),
                ]));
            }
            for (i, p) in disk.partitions()?.iter().enumerate() {
                rc_common::out(&format!(
                    "partition {i}: {} start {} size {} sectors{}\n",
                    p.id_text(),
                    p.start,
                    p.size,
                    if p.flag & 0x80 != 0 {
                        " (bootable)"
                    } else {
                        ""
                    }
                ));
            }
            for e in disk.list(partition)? {
                rc_common::out(&format!("{:<12} {:>10}\n", e.name, e.size));
            }
            Json::Null
        }
        HdCommand::Add {
            image,
            files,
            name,
            partition,
            replace,
            output,
        } => {
            if files.is_empty() {
                return fail("no files to add".to_string());
            }
            if name.is_some() && files.len() != 1 {
                return fail("--name works with a single file".to_string());
            }
            let mut disk = read_hard_disk(&image)?;
            let mut names = Vec::new();
            for f in &files {
                let data = read_file(f)?;
                let on_disk = match &name {
                    Some(n) => n.clone(),
                    None => f
                        .file_name()
                        .and_then(|n| n.to_str())
                        .ok_or_else(|| format!("{} has no usable file name", f.display()))?
                        .to_string(),
                };
                disk.add(partition, &on_disk, &data, replace)?;
                rc_common::err(&format!(
                    "rcdisk: {} -> {on_disk} ({} bytes)\n",
                    f.display(),
                    data.len()
                ));
                names.push(on_disk);
            }
            match output {
                Some(o) => written.write(&o, disk.bytes(), false)?,
                None => written.write(&image, disk.bytes(), true)?,
            }
            written.with([("names", strings(names))])
        }
        HdCommand::Extract {
            image,
            names,
            dir,
            partition,
            force,
        } => {
            let disk = read_hard_disk(&image)?;
            let wanted: Vec<String> = if names.is_empty() {
                disk.list(partition)?
                    .into_iter()
                    .filter(|e| !e.directory)
                    .map(|e| e.name)
                    .collect()
            } else {
                names
            };
            let dir = dir.unwrap_or_else(|| PathBuf::from("."));
            std::fs::create_dir_all(&dir).map_err(|e| {
                let text = format!("cannot make {}: {e}", dir.display());
                Failure::about(&dir, report::CANNOT_WRITE, text)
            })?;
            for n in &wanted {
                let file = safe_file_name(n)?;
                let data = disk.read(partition, file)?;
                written.write(&dir.join(rc_common::host_file_name(file)), &data, force)?;
                rc_common::err(&format!("rcdisk: {file} ({} bytes)\n", data.len()));
            }
            written.with([("names", strings(wanted))])
        }
    })
}

fn run_backup(action: BackupCommand, json: bool) -> Result<Json, Failure> {
    use rcdisk::backup::{self, Kind};
    let mut written = Written::default();
    Ok(match action {
        BackupCommand::New { kind, out, force } => {
            let bytes = backup::new(Kind::parse(&kind)?);
            written.write(&out, &bytes, force)?;
            rc_common::err(&format!(
                "rcdisk: {} ({} bytes, formatted)\n",
                out.display(),
                bytes.len()
            ));
            written.with([])
        }
        BackupCommand::Info { file } => {
            let bytes = read_file(&file)?;
            let i = backup::info(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
            if json {
                return Ok(Json::obj([
                    (
                        "kind",
                        Json::str(match i.kind {
                            Kind::MegaCd => "mcd",
                            Kind::PcEngine => "pce",
                        }),
                    ),
                    ("size", Json::num(i.size)),
                    ("formatted", Json::Bool(i.formatted)),
                    ("data_bytes", Json::num(i.data_bytes)),
                    ("free_blocks", i.free_blocks.map_or(Json::Null, Json::num)),
                    ("free_bytes", i.free_bytes.map_or(Json::Null, Json::num)),
                ]));
            }
            let mut t = format!(
                "kind:       {}\nsize:       {} bytes\nformatted:  {}\nsaved data: {} non-zero bytes (entries are not parsed)\n",
                if i.kind == Kind::MegaCd {
                    "Mega-CD backup RAM"
                } else {
                    "PC Engine backup RAM"
                },
                i.size,
                if i.formatted { "yes" } else { "no" },
                i.data_bytes
            );
            if let Some(f) = i.free_blocks {
                t.push_str(&format!(
                    "free blocks: {f} (header word, meaning unconfirmed)\n"
                ));
            }
            if let Some(f) = i.free_bytes {
                t.push_str(&format!("free bytes: {f}\n"));
            }
            rc_common::out(&t);
            Json::Null
        }
    })
}

fn run(cli: Cli) -> Result<Report, Failure> {
    let json = cli.json;
    let mut written = Written::default();
    let result = match cli.command {
        Command::Backup { action } => run_backup(action, json)?,
        Command::Hd { action } => run_hd(action, json)?,
        Command::Formats => {
            let more = [
                ("g64", "read only (converts to d64)"),
                ("atr", "raw sectors only; unformatted 128/256-byte creation"),
            ];
            let all = FORMATS.iter().chain(&more);
            if !json {
                for (name, text) in all.clone() {
                    rc_common::out(&format!("{name:<8} {text}\n"));
                }
            }
            let all = all.map(|(name, text)| {
                Json::obj([
                    ("name", Json::str(*name)),
                    ("description", Json::str(*text)),
                ])
            });
            Json::obj([("formats", Json::Arr(all.collect()))])
        }
        Command::List { image } => {
            let disk = open_image(&image)?;
            if json {
                Json::obj([
                    ("format", Json::str(disk.format())),
                    ("name", Json::str(disk.label().0)),
                    ("id", Json::str(disk.label().1)),
                    ("files", files_json(disk.as_ref())),
                    ("free_blocks", Json::Num(disk.free_blocks() as i64)),
                ])
            } else {
                let plain = matches!(
                    disk.format().as_str(),
                    "dsk" | "msa" | "adf" | "adz" | "xdf" | "dim"
                ) || disk.format().starts_with("st");
                if plain {
                    // CP/M: name, size, type and what the header says.
                    for f in disk.files() {
                        let size = f.size.map_or(String::new(), |s| format!("{s}"));
                        let flags = if f.flags.is_empty() {
                            String::new()
                        } else {
                            format!(" <{}>", f.flags.join(","))
                        };
                        rc_common::out(&format!("{:<14}{size:>8}  {}{flags}\n", f.name, f.kind));
                    }
                    let unit = if disk.format() == "adf" || disk.format() == "adz" {
                        "blocks"
                    } else {
                        "KB"
                    };
                    rc_common::out(&format!("{} {unit} free.\n", disk.free_blocks()));
                    return Ok(Json::Null.into());
                }
                let (name, id) = disk.label();
                rc_common::out(&format!("0 \"{name:<16}\" {id}\n"));
                for f in disk.files() {
                    let quoted = format!("\"{}\"", f.name);
                    let flags = if f.flags.is_empty() {
                        String::new()
                    } else {
                        format!(" <{}>", f.flags.join(","))
                    };
                    rc_common::out(&format!("{:<5}{quoted:<19}{}{flags}\n", f.blocks, f.kind));
                }
                rc_common::out(&format!("{} blocks free.\n", disk.free_blocks()));
                Json::Null
            }
        }
        Command::Info { image } => {
            let bytes = read_file(&image)?;
            let facts = if rcdisk::sniff(&image.to_string_lossy(), &bytes)? == "atr" {
                rcdisk::atari::info(&bytes)?
            } else {
                rcdisk::open(&image.to_string_lossy(), &bytes)?.info()
            };
            if !json {
                for (k, v) in &facts {
                    rc_common::out(&format!("{k:<20}{v}\n"));
                }
            }
            rows(facts)
        }
        Command::Validate { image } => {
            let disk = open_image(&image)?;
            let check = disk.check();
            if !json {
                for e in &check.errors {
                    rc_common::out(&format!("error: {e}\n"));
                }
                for w in &check.warnings {
                    rc_common::out(&format!("warning: {w}\n"));
                }
                rc_common::out(&format!(
                    "{}: {} file(s), {} blocks free, {} error(s), {} warning(s)\n",
                    image.display(),
                    check.files,
                    check.free_blocks,
                    check.errors.len(),
                    check.warnings.len()
                ));
            }
            let file = image.to_string_lossy();
            let errors = check
                .errors
                .iter()
                .map(|e| Diag::new(&*file, 0, e).with_code(report::DISK_DAMAGE));
            let warnings = check
                .warnings
                .iter()
                .map(|w| Diag::warning(&*file, 0, w).with_code(report::DISK_SUSPECT));
            return Ok(Report {
                exit: u8::from(!check.errors.is_empty()),
                diags: errors.chain(warnings).collect(),
                result: Json::obj([
                    ("ok", Json::Bool(check.errors.is_empty())),
                    ("files", Json::num(check.files)),
                    ("free_blocks", Json::num(check.free_blocks)),
                    ("errors", strings(check.errors)),
                    ("warnings", strings(check.warnings)),
                ]),
            });
        }
        Command::Extract {
            image,
            sector,
            count,
            names,
            dir,
            output,
            keep_header,
            force,
        } => {
            if let Some(sector) = sector {
                if !names.is_empty() || dir.is_some() || keep_header {
                    return fail("--sector cannot be combined with names, --dir or --keep-header");
                }
                let out = output.ok_or("--sector requires -o FILE")?;
                let bytes = read_file(&image)?;
                let raw = rcdisk::atari::extract_sectors(&bytes, sector, count.unwrap_or(1))?;
                written.write(&out, &raw, force)?;
                return Ok(written.with([]).into());
            }
            let disk = open_image(&image)?;
            let patterns = if names.is_empty() {
                vec!["*".to_string()]
            } else {
                names
            };
            let mut taken = Vec::new();
            for p in &patterns {
                match disk.read(p, &ReadOptions { keep_header }) {
                    Ok(found) => taken.extend(found),
                    Err(e) if names_were_given(&patterns) => return fail(e),
                    Err(_) => {}
                }
            }
            if taken.is_empty() {
                return fail("the disk has no files".to_string());
            }
            let names = strings(taken.iter().map(|f| f.name.clone()));
            if let Some(out) = output {
                if taken.len() != 1 {
                    return fail(format!(
                        "-o takes one file, {} matched; use -d",
                        taken.len()
                    ));
                }
                written.write(&out, &taken[0].data, force)?;
                rc_common::err(&format!(
                    "rcdisk: {} -> {} ({} bytes)\n",
                    taken[0].name,
                    out.display(),
                    taken[0].data.len()
                ));
            } else {
                let dir = dir.unwrap_or_else(|| PathBuf::from("."));
                create_folder(&dir)?;
                let mut used = std::collections::HashSet::new();
                for f in taken {
                    // Two files may map to one host name; keep both.
                    let mut file_name = f.file_name.clone();
                    let mut n = 2;
                    while !used.insert(file_name.to_ascii_lowercase()) {
                        let (stem, ext) =
                            f.file_name.rsplit_once('.').unwrap_or((&f.file_name, ""));
                        file_name = format!("{stem}-{n}.{ext}");
                        n += 1;
                    }
                    let path = dir.join(&file_name);
                    written.write(&path, &f.data, force)?;
                    rc_common::err(&format!(
                        "rcdisk: {} -> {} ({} bytes)\n",
                        f.name,
                        path.display(),
                        f.data.len()
                    ));
                }
            }
            written.with([("names", names)])
        }
        Command::Add {
            image,
            sector,
            files,
            name,
            kind,
            user,
            header,
            load,
            entry,
            replace,
            output,
            force,
        } => {
            if let Some(sector) = sector {
                if files.len() != 1
                    || name.is_some()
                    || kind.is_some()
                    || user != 0
                    || header.is_some()
                    || load.is_some()
                    || entry.is_some()
                    || replace
                {
                    return fail("--sector takes one raw file, without filesystem options");
                }
                let bytes = read_file(&image)?;
                let raw = read_file(&files[0])?;
                let changed = rcdisk::atari::insert_sectors(&bytes, sector, &raw)?;
                match output {
                    Some(out) => written.write(&out, &changed, force)?,
                    None => written.write(&image, &changed, true)?,
                }
                return Ok(written.with([]).into());
            }
            if files.is_empty() {
                return fail("no files to add".to_string());
            }
            if name.is_some() && files.len() != 1 {
                return fail("--name works with a single file".to_string());
            }
            let mut disk = open_image(&image)?;
            let mut names = Vec::new();
            for f in &files {
                let data = read_file(f)?;
                let opts = AddOptions {
                    name: name.clone(),
                    kind: kind.clone(),
                    replace,
                    user,
                    header: header.clone(),
                    load,
                    entry,
                };
                let stored = disk.add(&f.to_string_lossy(), &data, &opts)?;
                rc_common::err(&format!(
                    "rcdisk: {} -> \"{stored}\" ({} bytes)\n",
                    f.display(),
                    data.len()
                ));
                names.push(stored);
            }
            save(&mut written, disk.as_ref(), &image, &output, force)?;
            written.with([("names", strings(names))])
        }
        Command::Rm {
            image,
            names,
            output,
            force,
        } => {
            if names.is_empty() {
                return fail("no names to delete".to_string());
            }
            let mut disk = open_image(&image)?;
            let mut deleted = Vec::new();
            for n in &names {
                for removed in disk.remove(n)? {
                    rc_common::err(&format!("rcdisk: deleted \"{removed}\"\n"));
                    deleted.push(removed);
                }
            }
            save(&mut written, disk.as_ref(), &image, &output, force)?;
            written.with([("deleted", strings(deleted))])
        }
        Command::Rename {
            image,
            old,
            new,
            output,
            force,
        } => {
            let mut disk = open_image(&image)?;
            disk.rename(&old, &new)?;
            save(&mut written, disk.as_ref(), &image, &output, force)?;
            rc_common::err(&format!("rcdisk: \"{old}\" is now \"{new}\"\n"));
            written.with([("old", Json::str(old)), ("new", Json::str(new))])
        }
        Command::Create {
            output,
            sectors,
            sector_size,
            format,
            name,
            id,
            force,
        } => {
            let format = format_for(&output, &format)?;
            if format == "atr" {
                if name.is_some() || id.is_some() {
                    return fail("ATR raw creation has no filesystem name or ID");
                }
                let bytes =
                    rcdisk::atari::create(sectors.unwrap_or(720), sector_size.unwrap_or(128))?;
                written.write(&output, &bytes, force)?;
                return Ok(written.with([("format", Json::str(format))]).into());
            }
            if sectors.is_some() || sector_size.is_some() {
                return fail("--sectors and --sector-size apply only to ATR");
            }
            let disk = rcdisk::create(&format, name.as_deref(), id.as_deref())?;
            written.write(&output, &disk.to_bytes(), force)?;
            rc_common::err(&format!(
                "rcdisk: created {} ({})\n",
                output.display(),
                disk.description()
            ));
            written.with([("format", Json::str(disk.format()))])
        }
        Command::Boot {
            image,
            code,
            output,
            force,
        } => {
            let disk = open_image(&image)?;
            if !disk.format().starts_with("st") {
                return fail(format!(
                    "{}: boot code is for Atari ST disks (.st)",
                    image.display()
                ));
            }
            let program = read_file(&code)?;
            let bytes = rcdisk::st::with_boot_code(&disk.to_bytes(), &program)?;
            match &output {
                Some(out) => written.write(out, &bytes, force)?,
                None => written.write(&image, &bytes, true)?,
            }
            rc_common::err(&format!(
                "rcdisk: {} is bootable ({} bytes of code)
",
                image.display(),
                program.len()
            ));
            written.with([("code_bytes", Json::num(program.len()))])
        }
        Command::Convert {
            input,
            output,
            to,
            force,
        } => {
            let format = format_for(&output, &to)?;
            if let Some(packed) = pack_or_unpack(&input, &format)? {
                // an Amiga disk packs and unpacks as the bytes it is, whatever is on it (a game disk has no DOS file system)
                written.write(&output, &packed, force)?;
                rc_common::err(&format!(
                    "rcdisk: {} -> {} ({format}, {} bytes)",
                    input.display(),
                    output.display(),
                    packed.len()
                ));
                return Ok(written
                    .with([("format", Json::str(format)), ("notes", Json::Arr(vec![]))])
                    .into());
            }
            let source = open_image(&input)?;
            let (disk, notes) = rcdisk::convert(source.as_ref(), &format)?;
            written.write(&output, &disk.to_bytes(), force)?;
            for n in &notes {
                rc_common::err(&format!("rcdisk: note: {n}\n"));
            }
            rc_common::err(&format!(
                "rcdisk: {} ({}) -> {} ({})",
                input.display(),
                source.format(),
                output.display(),
                disk.description()
            ));
            written.with([
                ("format", Json::str(disk.format())),
                ("notes", strings(notes)),
            ])
        }
    };
    Ok(result.into())
}

fn names_were_given(patterns: &[String]) -> bool {
    !(patterns.len() == 1 && patterns[0] == "*")
}
