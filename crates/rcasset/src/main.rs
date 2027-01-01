use clap::{Parser, Subcommand};
use rc_common::json::Json;
use rc_common::report::{Failure, Report, Tool, Written};
use rc_common::{parse_args, read_file};
use rcasset::Image;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "rcasset",
    version,
    about = "Convert pictures to the tile and palette formats of retro machines",
    long_about = "Reads a PNG (indexed, or with few enough colours) and writes the machine's data: tiles (nes, snes2, snes4, md4, pce4, sms4), a palette (snes, md, sms, gg) or a ZX Spectrum screen."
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
    /// Cut the picture into 8x8 tiles in a machine's format.
    Tiles {
        picture: PathBuf,
        #[arg(long, short = 'f')]
        format: String,
        #[arg(long, short = 'o')]
        output: PathBuf,
        #[arg(long)]
        force: bool,
    },
    /// Write the picture's palette as machine words (snes, md, sms, gg).
    Palette {
        picture: PathBuf,
        #[arg(long, short = 'f')]
        format: String,
        #[arg(long, short = 'o')]
        output: PathBuf,
        #[arg(long)]
        force: bool,
    },
    /// A 256x192 picture as a 6912-byte Spectrum screen (`.scr`).
    Spectrum {
        picture: PathBuf,
        #[arg(long, short = 'o')]
        output: PathBuf,
        #[arg(long)]
        force: bool,
    },
}

fn load(p: &Path) -> Result<Image, Failure> {
    Image::from_png(&read_file(p)?).map_err(|e| Failure::in_file(p, e))
}

fn run(cli: Cli) -> Result<Report, Failure> {
    let (image, bytes, output, force) = match cli.command {
        Command::Tiles {
            picture,
            format,
            output,
            force,
        } => {
            let image = load(&picture)?;
            let bytes = image.tiles(&format).map_err(|e| e.to_string())?;
            (image, bytes, output, force)
        }
        Command::Palette {
            picture,
            format,
            output,
            force,
        } => {
            let image = load(&picture)?;
            let bytes = image.palette_words(&format).map_err(|e| e.to_string())?;
            (image, bytes, output, force)
        }
        Command::Spectrum {
            picture,
            output,
            force,
        } => {
            let image = load(&picture)?;
            let bytes = image.spectrum_screen().map_err(|e| e.to_string())?;
            (image, bytes, output, force)
        }
    };
    let mut written = Written::default();
    written.write(&output, &bytes, force)?;
    eprintln!("rcasset: {} bytes to {}", bytes.len(), output.display());
    Ok(written
        .with([
            ("width", Json::num(image.width)),
            ("height", Json::num(image.height)),
            ("colours", Json::num(image.palette.len())),
        ])
        .into())
}

const TOOL: Tool = Tool {
    name: "rcasset",
    version: env!("CARGO_PKG_VERSION"),
    failure: 1,
};

fn main() -> ExitCode {
    let cli = parse_args!(Cli, TOOL, std::env::args_os());
    TOOL.finish(cli.json, run(cli))
}
