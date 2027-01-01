use clap::{Parser, Subcommand};
use rc_common::write_file;
use rcrom::{atari, md, pce};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "rcrom",
    version,
    about = "Look inside Mega Drive, PC Engine, Master System, NES, SNES, Game Boy and Atari console ROM images, and fix Sega and Game Boy checksums",
    long_about = "Look inside Mega Drive, PC Engine, Master System, NES, SNES, Game Boy and Atari console ROM images, and fix Sega and Game Boy checksums.\n\n\
        Mega Drive: the header (titles, serial, region, ranges, SRAM, checksum), the checksum repair and the Super Magic Drive \
        .smd interleave. PC Engine HuCards: size, banks, copier header, reset vector. Master System and Game Gear: the TMR SEGA header and its \
        checksum. Game Boy: the header, the logo and both checksums. Atari 2600, 5200, 7800 (.a78) and Lynx (.lnx, BS93): what is in them, and adding or removing headers.\n\n\
        The kind of a file is decided by its content, then by its extension. Nothing overwrites an existing file without --force."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show what is in the ROM.
    Info { file: PathBuf },
    /// Mega Drive, Master System, Game Boy: write the correct checksum into the header (a copy with -o, else in place).
    Fix {
        file: PathBuf,
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
        /// Also set the header's ROM end to the last byte of the file.
        #[arg(long)]
        rom_end: bool,
        #[arg(long)]
        force: bool,
    },
    /// Mega Drive: .smd to plain ROM, or a plain ROM to .smd (by the output's extension).
    Convert {
        input: PathBuf,
        output: PathBuf,
        #[arg(long)]
        force: bool,
    },
    /// Atari 7800, Lynx: put a header in front of a ROM (.a78 or .lnx by the output's extension).
    Wrap {
        input: PathBuf,
        output: PathBuf,
        /// Copy the header of this file instead of making a new one.
        #[arg(long)]
        header_from: Option<PathBuf>,
        /// The title of a new header.
        #[arg(long, default_value = "")]
        title: String,
        /// .a78: mark the cartridge as PAL.
        #[arg(long)]
        pal: bool,
        #[arg(long)]
        force: bool,
    },
    /// Remove a header: PC Engine copier header, .a78 or .lnx.
    Strip {
        input: PathBuf,
        output: PathBuf,
        #[arg(long)]
        force: bool,
    },
}

fn ext(p: &Path) -> String {
    p.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn read(p: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| format!("cannot read {}: {e}", p.display()))
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Command::Info { file } => {
            let bytes = read(&file)?;
            let kind = rcrom::detect(&bytes, &ext(&file))
                .ok_or("not a ROM image I know (Mega Drive, PC Engine, Master System, NES, Super Nintendo, Game Boy, Atari)")?;
            let info = match kind {
                "md-smd" => md::info(&md::deinterleave(&bytes)?, true)?,
                "md" => md::info(&bytes, false)?,
                "nes" => rcrom::nes::info(&bytes)?,
                "snes" => rcrom::snes::info(&bytes)?,
                "sms" => rcrom::sms::info(&bytes),
                "gb" => rcrom::gb::info(&bytes),
                "atari" => atari::info(&bytes, &ext(&file)),
                _ => pce::info(&bytes),
            };
            let mut text = format!("{}\n", info.kind);
            for (k, v) in &info.fields {
                text.push_str(&format!("{:<18}{v}\n", format!("{k}:")));
            }
            for n in &info.notes {
                text.push_str(&format!("  note: {n}\n"));
            }
            rc_common::out(&text);
            Ok(())
        }
        Command::Fix {
            file,
            output,
            rom_end,
            force,
        } => {
            let mut bytes = read(&file)?;
            if rcrom::detect(&bytes, &ext(&file)) == Some("sms") {
                if rom_end {
                    return Err("--rom-end is for Mega Drive headers".to_string());
                }
                let (old, new) = rcrom::sms::fix(&mut bytes)?;
                let target = output.as_ref().unwrap_or(&file);
                write_file(target, &bytes, force || output.is_none())?;
                rc_common::out(&format!(
                    "checksum ${old:04X} -> ${new:04X}; wrote {}\n",
                    target.display()
                ));
                return Ok(());
            }
            if rcrom::detect(&bytes, &ext(&file)) == Some("gb") {
                if rom_end {
                    return Err("--rom-end is for Mega Drive headers".to_string());
                }
                let (old, new) = rcrom::gb::fix(&mut bytes)?;
                let target = output.as_ref().unwrap_or(&file);
                write_file(target, &bytes, force || output.is_none())?;
                rc_common::out(&format!(
                    "header checksum ${:02X} -> ${:02X}, ROM checksum ${:04X} -> ${:04X}; wrote {}\n",
                    old.0,
                    new.0,
                    old.1,
                    new.1,
                    target.display()
                ));
                return Ok(());
            }
            let smd = md::is_smd(&bytes);
            let mut rom = if smd {
                md::deinterleave(&bytes)?
            } else {
                bytes
            };
            let fixed = md::fix(&mut rom, rom_end)?;
            let out = if smd { md::interleave(&rom) } else { rom };
            let target = output.as_ref().unwrap_or(&file);
            write_file(target, &out, force || output.is_none())?;
            rc_common::out(&format!(
                "checksum ${:04X} -> ${:04X}{}; wrote {}\n",
                fixed.old_checksum,
                fixed.new_checksum,
                if fixed.rom_end_set {
                    ", ROM end set"
                } else {
                    ""
                },
                target.display()
            ));
            Ok(())
        }
        Command::Convert {
            input,
            output,
            force,
        } => {
            let bytes = read(&input)?;
            let out = if ext(&output) == "smd" {
                if md::is_smd(&bytes) {
                    return Err("the input is already an .smd file".to_string());
                }
                md::interleave(&bytes)
            } else if md::is_smd(&bytes) {
                md::deinterleave(&bytes)?
            } else {
                return Err(
                    "the input is not an .smd file (to make one, give an output ending in .smd)"
                        .to_string(),
                );
            };
            write_file(&output, &out, force)?;
            rc_common::out(&format!(
                "wrote {} ({} bytes)\n",
                output.display(),
                out.len()
            ));
            Ok(())
        }
        Command::Wrap {
            input,
            output,
            header_from,
            title,
            pal,
            force,
        } => {
            let rom = read(&input)?;
            if atari::header_len(&rom) > 0 {
                return Err("the input already has a header".to_string());
            }
            let mut out = match header_from {
                Some(path) => {
                    let donor = read(&path)?;
                    let len = atari::header_len(&donor);
                    if len == 0 {
                        return Err(format!("{} has no .a78 or .lnx header", path.display()));
                    }
                    donor[..len].to_vec()
                }
                None => match ext(&output).as_str() {
                    "a78" => atari::a78_header(&title, rom.len(), pal).to_vec(),
                    "lnx" => atari::lnx_header(&title, rom.len())?.to_vec(),
                    _ => return Err("the output ends in .a78 or .lnx".to_string()),
                },
            };
            out.extend_from_slice(&rom);
            write_file(&output, &out, force)?;
            rc_common::out(&format!(
                "wrote {} ({} bytes)\n",
                output.display(),
                out.len()
            ));
            Ok(())
        }
        Command::Strip {
            input,
            output,
            force,
        } => {
            let bytes = read(&input)?;
            let header = atari::header_len(&bytes);
            if header > 0 {
                write_file(&output, &bytes[header..], force)?;
                rc_common::out(&format!(
                    "wrote {} ({} bytes)\n",
                    output.display(),
                    bytes.len() - header
                ));
                return Ok(());
            }
            if !pce::has_copier_header(&bytes) {
                return Err(
                    "no 512-byte copier header (the size is a multiple of 8 KiB)".to_string(),
                );
            }
            write_file(&output, pce::strip(&bytes), force)?;
            rc_common::out(&format!(
                "wrote {} ({} bytes)\n",
                output.display(),
                bytes.len() - pce::COPIER_HEADER
            ));
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("rcrom: {e}");
            ExitCode::from(1)
        }
    }
}
