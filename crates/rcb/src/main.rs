use clap::{Parser, Subcommand};
use rc_common::json::Json;
use rc_common::report::{CANNOT_WRITE, Failure, Report, Tool, Written, slashes, strings};
use rc_common::{Diag, parse_args};
use rcb::{Project, templates};
use std::path::PathBuf;
use std::process::{Command as Proc, ExitCode, Stdio};

#[derive(Parser)]
#[command(
    name = "rcb",
    version,
    about = "Project driver: new, build, run, debug, clean, check",
    long_about = "A project is a folder with an rcb.toml (an rcld layout plus a [project] table naming the sources). \
        `rcb build` assembles and links it into the machine's own file (build/<name>.<ext>) with a map and a symbol \
        file; `rcb run` and `rcb debug` start the emulator (`rcd`, `rcdd`; RCB_EMULATOR names another program) on it."
)]
struct Cli {
    /// The project folder (default: the current one).
    #[arg(long, short = 'C', global = true, default_value = ".")]
    dir: PathBuf,
    /// Print the outcome as one JSON document on standard output (the emulator's own output goes to standard error).
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Make a new project folder.
    New {
        name: String,
        #[arg(long, short = 'm')]
        machine: String,
    },
    /// Assemble, link and write the image, the map and the symbol file.
    Build {
        #[arg(long)]
        force: bool,
    },
    /// Build, then start the emulator on the image.
    Run,
    /// Build, then start the debugging emulator (`rcdd`) with the symbols.
    Debug,
    /// Remove the build folder.
    Clean,
    /// Assemble and link without writing anything.
    Check,
    /// List the machines and the file each project makes.
    Targets,
    /// List the hardware kits (include files for the machines' registers).
    Kits,
    /// Print a machine's hardware kit (`rcb kit c64 > src/kit.inc`).
    Kit { machine: String },
}

const TOOL: Tool = Tool {
    name: "rcb",
    version: env!("CARGO_PKG_VERSION"),
    failure: 1,
};

/// What was built: the facts of the result, the files, the assembler's warnings.
struct Built {
    facts: Vec<(&'static str, Json)>,
    written: Written,
    warnings: Vec<Diag>,
}

impl From<Built> for Report {
    fn from(b: Built) -> Report {
        Report {
            exit: 0,
            diags: b.warnings,
            result: b.written.with(b.facts),
        }
    }
}

fn build(p: &Project, write: bool, force: bool) -> Result<Built, Failure> {
    let mut written = Written::default();
    let b = p.build()?;
    for n in &b.notes {
        eprintln!("rcb: note: {n}");
    }
    if write {
        if let Some(dir) = p.output.parent() {
            std::fs::create_dir_all(dir).map_err(|e| {
                Failure::about(dir, CANNOT_WRITE, format!("{}: {e}", dir.display()))
            })?;
        }
        written.write(&p.output, &b.bytes, true).map_err(|e| {
            let text = format!("{}: {e}", p.output.display());
            Failure::about(&p.output, CANNOT_WRITE, text)
        })?;
        written.write(&p.map_path(), b.map.as_bytes(), true)?;
        // source-level debugging: which line made which bytes (`rcb debug` hands it to rcdd)
        match p.debug_info() {
            Ok(Some(text)) => written.write(&p.debug_info_path(), text.as_bytes(), true)?,
            Ok(None) => {}
            Err(e) => eprintln!("rcb: note: no debug information: {e}"),
        }
        if !b.symbols_text.is_empty() {
            written.write(&p.symbols_path(), b.symbols_text.as_bytes(), true)?;
        }
        let _ = force;
        eprintln!("rcb: {} ({} bytes)", p.output.display(), b.bytes.len());
    } else {
        eprintln!("rcb: ok, {} bytes", b.bytes.len());
    }
    Ok(Built {
        facts: vec![
            ("name", Json::str(p.name.clone())),
            ("machine", Json::str(p.machine.name())),
            ("image_bytes", Json::num(b.bytes.len())),
            ("notes", strings(b.notes)),
        ],
        written,
        warnings: b.warnings,
    })
}

fn launch(p: &Project, debug: bool, json: bool) -> Result<Built, Failure> {
    let mut built = build(p, true, true)?;
    let program = std::env::var("RCB_EMULATOR")
        .unwrap_or_else(|_| if debug { "rcdd" } else { "rcd" }.to_string());
    let args = p.run_args(debug)?;
    eprintln!("rcb: {program} {}", args.join(" "));
    let mut emulator = Proc::new(&program);
    emulator.args(&args);
    if json {
        // standard output is for the document
        emulator.stdout(Stdio::from(std::io::stderr()));
    }
    let status = emulator.status().map_err(|e| {
        format!("cannot start {program}: {e} (is it on the PATH? RCB_EMULATOR names another)")
    })?;
    if !status.success() {
        return Err(format!("{program} stopped with {status}").into());
    }
    built.facts.push(("program", Json::str(program)));
    built.facts.push(("args", strings(args)));
    Ok(built)
}

fn main() -> ExitCode {
    let cli = parse_args!(Cli, TOOL, std::env::args_os());
    TOOL.finish(cli.json, run(cli))
}

fn run(cli: Cli) -> Result<Report, Failure> {
    let json = cli.json;
    Ok(match cli.command {
        Command::New { name, machine } => {
            let t = templates::find(&machine).ok_or_else(|| {
                format!(
                    "no template for \"{machine}\"; try {}",
                    templates::ALL
                        .iter()
                        .map(|t| t.machine)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })?;
            let root = cli.dir.join(&name);
            if root.exists() {
                let text = format!("{} exists already", root.display());
                let message = format!("{} exists already", slashes(&root));
                let diag = Diag::new(root.to_string_lossy(), 0, message);
                return Err(Failure::new(text, vec![diag]));
            }
            let mut written = Written::default();
            for (path, text) in templates::project(&name, t) {
                let full = root.join(&path);
                if let Some(parent) = full.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&full, &text).map_err(|e| format!("{}: {e}", full.display()))?;
                written.note(&full, text.len() as u64);
            }
            eprintln!(
                "rcb: made {} ({machine}); cd {name} && rcb build",
                root.display()
            );
            written
                .with([("name", Json::str(name)), ("machine", Json::str(machine))])
                .into()
        }
        Command::Build { force } => build(&Project::load(&cli.dir)?, true, force)?.into(),
        Command::Check => build(&Project::load(&cli.dir)?, false, false)?.into(),
        Command::Run => launch(&Project::load(&cli.dir)?, false, json)?.into(),
        Command::Debug => launch(&Project::load(&cli.dir)?, true, json)?.into(),
        Command::Clean => {
            let dir = cli.dir.join("build");
            let found = dir.exists();
            if found {
                std::fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            let removed = found.then(|| slashes(&dir));
            Json::obj([("removed", strings(removed))]).into()
        }
        Command::Targets => {
            if json {
                let mut all = Vec::new();
                for (kind, machines) in rcb::machines_by_kind() {
                    all.extend(machines.into_iter().map(|(m, emulator)| {
                        Json::obj([
                            ("machine", Json::str(m.name())),
                            ("kind", Json::str(kind)),
                            ("extension", Json::str(rcb::default_extension(m))),
                            ("emulator", emulator.map_or(Json::Null, Json::str)),
                        ])
                    }));
                }
                return Ok(Json::obj([("targets", Json::Arr(all))]).into());
            }
            for (heading, machines) in rcb::machines_by_kind() {
                println!("{heading}:");
                for (m, emu) in machines {
                    println!(
                        "  {:<10} .{:<4} {}",
                        m.name(),
                        rcb::default_extension(m),
                        if emu.is_some() {
                            "runs in retroclawd"
                        } else {
                            "builds; not in the emulator yet"
                        }
                    );
                }
            }
            Json::Null.into()
        }
        Command::Kits => {
            if !json {
                for k in rcb::kits::ALL {
                    println!("{:<10} {}", k.machine, k.about);
                }
            }
            let kits = rcb::kits::ALL.iter().map(|k| {
                Json::obj([
                    ("machine", Json::str(k.machine)),
                    ("about", Json::str(k.about)),
                ])
            });
            Json::obj([("kits", Json::Arr(kits.collect()))]).into()
        }
        Command::Kit { machine } => {
            let kit = rcb::kits::find(&machine).ok_or_else(|| {
                format!(
                    "no kit for \"{machine}\"; try {}",
                    rcb::kits::ALL
                        .iter()
                        .map(|k| k.machine)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })?;
            if !json {
                print!("{}", kit.text);
            }
            Json::obj([
                ("machine", Json::str(machine)),
                ("text", Json::str(kit.text)),
            ])
            .into()
        }
    })
}
