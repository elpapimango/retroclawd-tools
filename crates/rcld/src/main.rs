use clap::{Parser, Subcommand};
use rc_common::json::Json;
use rc_common::report::{Failure, Report, Tool, Written, strings};
use rc_common::{Diag, parse_args, read_file, read_text};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "rcld",
    version,
    about = "Place assembled programs in memory and write a runnable image",
    long_about = "Place assembled programs in memory and write a runnable image.\n\n\
        A layout file (TOML) names the inputs (assembler sources, raw binaries, .prg files, symbol files), the memory \
        regions they may use and the machine. rcld assembles the sources, checks that nothing overlaps or leaves its \
        region, and writes the image the output's extension asks for: .prg, .d64, .d81 or .crt for the C64; .prg or .d64 for the \
        VIC-20; .prg, .d64, .d71 or .d81 for the C128; .p or .p81 for the ZX81; .tap, \
        .tzx, .sna, .z80, .szx or .dsk for the Spectrum; .dsk for the CPC; .xex for Atari; .bin for any.\n\n\
        `rcld template c64|vic20|c128|zx81|spectrum|cpc` prints a starting layout. Nothing overwrites an existing file without --force."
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
    /// Inspect ordered XEX load segments without executing INITAD/RUNAD.
    Inspect { image: PathBuf },
    /// Link: assemble, place, check and write the image.
    Build {
        layout: PathBuf,
        /// The image to write (default: `output` in the layout). The extension chooses the kind.
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
        /// Also write a map of the placed pieces and the region usage.
        #[arg(long)]
        map: Option<PathBuf>,
        /// Also write the labels of the sources as a symbol file (for `retroclawd --symbols`).
        #[arg(long)]
        symbols: Option<PathBuf>,
        /// A constant for the sources, like `rcasm -D`.
        #[arg(short = 'D', value_name = "NAME=VALUE")]
        defines: Vec<String>,
        #[arg(long)]
        force: bool,
    },
    /// Print a starting layout file for a machine.
    Template { machine: String },
}

const TOOL: Tool = Tool {
    name: "rcld",
    version: env!("CARGO_PKG_VERSION"),
    failure: 2,
};

fn main() -> ExitCode {
    let cli = parse_args!(Cli, TOOL, std::env::args_os());
    TOOL.finish(cli.json, run(cli))
}

fn parse_define(text: &str) -> Result<(String, i64), String> {
    let (name, value) = text
        .split_once('=')
        .ok_or_else(|| format!("-D wants NAME=VALUE, not \"{text}\""))?;
    Ok((name.trim().to_string(), rc_common::parse_number(value)?))
}

fn run(cli: Cli) -> Result<Report, Failure> {
    let json = cli.json;
    match cli.command {
        Command::Inspect { image } => {
            let bytes = read_file(&image)?;
            let mut segments = Vec::new();
            for (index, segment) in rcld::xex::inspect(&bytes)?.iter().enumerate() {
                let end = usize::from(segment.start) + segment.bytes.len() - 1;
                segments.push(Json::obj([
                    ("start", Json::num(segment.start)),
                    ("end", Json::num(end)),
                    ("bytes", Json::num(segment.bytes.len())),
                ]));
                if json {
                    continue;
                }
                rc_common::out(&format!(
                    "{index}: ${:04X}-${end:04X} ({} bytes)\n",
                    segment.start,
                    segment.bytes.len()
                ));
            }
            Ok(Json::obj([("segments", Json::Arr(segments))]).into())
        }
        Command::Template { machine } => {
            let text = rcld::templates::template(&machine).ok_or_else(|| {
                format!(
                    "no template for \"{machine}\"; try c64, spectrum, cpc, atari-st, pcengine, nes, snes, amiga or x68000"
                )
            })?;
            if !json {
                rc_common::out(text);
            }
            Ok(Json::obj([("machine", Json::str(machine)), ("text", Json::str(text))]).into())
        }
        Command::Build {
            layout: path,
            output,
            map,
            symbols,
            defines,
            force,
        } => {
            let text = read_text(&path)?;
            let layout = rcld::layout::parse(&text).map_err(|e| {
                let diag = Diag::new(path.to_string_lossy(), 0, e);
                Failure::new(diag.to_string(), vec![diag])
            })?;
            let base = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let out = match (output, &layout.output) {
                (Some(o), _) => o,
                (None, Some(o)) => base.join(o),
                (None, None) => {
                    return Err("no output: give -o FILE or output = \"...\" in the layout".into());
                }
            };
            let defines = defines
                .iter()
                .map(|d| parse_define(d))
                .collect::<Result<Vec<_>, _>>()?;
            let built = rcld::build_with_places(&layout, base, &out, &defines)?;
            for n in &built.notes {
                rc_common::err(&format!("rcld: note: {n}\n"));
            }
            let mut written = Written::default();
            written.write(&out, &built.bytes, force)?;
            if let Some(m) = map {
                written.write(&m, built.map.as_bytes(), force)?;
            }
            if let Some(s) = symbols {
                written.write(&s, built.symbols_text.as_bytes(), force)?;
            }
            rc_common::err(&format!(
                "rcld: {} ({} bytes)\n",
                out.display(),
                built.bytes.len()
            ));
            Ok(Report {
                exit: 0,
                diags: built.warnings,
                result: written.with([("notes", strings(built.notes))]),
            })
        }
    }
}
