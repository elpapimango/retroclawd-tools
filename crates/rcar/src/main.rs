use clap::{Parser, Subcommand};
use rc_common::json::Json;
use rc_common::obj::Archive;
use rc_common::parse_args;
use rc_common::report::{Failure, Report, Tool, Written, fail, strings};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "rcar",
    version,
    about = "Object libraries for rcasm and rcld",
    long_about = "Create, list, extract and edit object libraries (.rca): collections of rcasm objects (.rco) with an index of the names they export. rcld links a member only when something needs a name it defines."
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
    /// Make a library from objects.
    Create {
        library: PathBuf,
        #[arg(required = true)]
        objects: Vec<PathBuf>,
        #[arg(long)]
        force: bool,
    },
    /// Show the members (and with --symbols what they export and import).
    List {
        library: PathBuf,
        #[arg(long)]
        symbols: bool,
    },
    /// Write members out as `.rco` files into a directory.
    Extract {
        library: PathBuf,
        /// Members to extract (all when none are named).
        members: Vec<String>,
        #[arg(long, short = 'd', default_value = ".")]
        dir: PathBuf,
        #[arg(long)]
        force: bool,
    },
    /// Add objects to a library, replacing members of the same name.
    Add {
        library: PathBuf,
        #[arg(required = true)]
        objects: Vec<PathBuf>,
    },
    /// Remove members.
    Delete {
        library: PathBuf,
        #[arg(required = true)]
        members: Vec<String>,
    },
}

/// The members as an array: what `list --symbols` shows.
fn members(a: &Archive) -> Result<Json, Failure> {
    let mut all = Vec::new();
    for (i, name) in a.names().enumerate() {
        let o = a.member(i)?;
        let code: u32 = o.sections.iter().map(|s| s.size).sum();
        all.push(Json::obj([
            ("name", Json::str(name)),
            ("bytes", Json::num(a.member_bytes(i).map_or(0, <[u8]>::len))),
            ("sections", Json::num(o.sections.len())),
            ("code_bytes", Json::num(code)),
            ("cpu", Json::str(o.cpu.clone())),
            ("exports", strings(o.exports())),
            ("imports", strings(o.imports())),
        ]));
    }
    Ok(Json::Arr(all))
}

fn run(cli: Cli) -> Result<Report, Failure> {
    let json = cli.json;
    let mut written = Written::default();
    let result = match cli.command {
        Command::Create {
            library,
            objects,
            force,
        } => {
            let mut a = Archive::new();
            rcar::add_files(&mut a, &objects)?;
            written.write(&library, &a.encode()?, force)?;
            eprintln!("rcar: {} member(s)", a.len());
            written.with([("members", Json::num(a.len()))])
        }
        Command::List { library, symbols } => {
            let a = rcar::read_archive(&library)?;
            if !json {
                print!("{}", rcar::list(&a, symbols)?);
            }
            Json::obj([("members", members(&a)?)])
        }
        Command::Extract {
            library,
            members,
            dir,
            force,
        } => {
            let a = rcar::read_archive(&library)?;
            let names: Vec<String> = if members.is_empty() {
                a.names().map(str::to_string).collect()
            } else {
                members
            };
            for name in names {
                let i = a
                    .find(&name)
                    .ok_or_else(|| format!("{}: no member \"{name}\"", library.display()))?;
                let bytes = a.member_bytes(i).unwrap_or(&[]);
                // a member name is a file name, never a path
                let file = rcar::member_name(std::path::Path::new(&name))?;
                let file = dir.join(rc_common::host_file_name(&file));
                written.write(&file, bytes, force)?;
            }
            written.with([])
        }
        Command::Add { library, objects } => {
            let mut a = if library.exists() {
                rcar::read_archive(&library)?
            } else {
                Archive::new()
            };
            rcar::add_files(&mut a, &objects)?;
            written.write(&library, &a.encode()?, true)?;
            eprintln!("rcar: {} member(s)", a.len());
            written.with([("members", Json::num(a.len()))])
        }
        Command::Delete { library, members } => {
            let mut a = rcar::read_archive(&library)?;
            for m in &members {
                if !a.remove(m) {
                    return fail(format!("{}: no member \"{m}\"", library.display()));
                }
            }
            written.write(&library, &a.encode()?, true)?;
            eprintln!("rcar: {} member(s)", a.len());
            written.with([("members", Json::num(a.len()))])
        }
    };
    Ok(result.into())
}

const TOOL: Tool = Tool {
    name: "rcar",
    version: env!("CARGO_PKG_VERSION"),
    failure: 1,
};

fn main() -> ExitCode {
    let cli = parse_args!(Cli, TOOL, std::env::args_os());
    TOOL.finish(cli.json, run(cli))
}
