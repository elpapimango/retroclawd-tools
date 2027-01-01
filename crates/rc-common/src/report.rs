//! What a tool says when it ends: text for people, or with `--json` one document for programs.
//!
//! The document is described by `docs/schema/rc-output-v1.json` and `docs/ai-usage.md`. Changing its shape means a
//! new [`SCHEMA`] number.

use crate::json::Json;
use crate::{Diag, Severity, err, out};
use std::ffi::OsString;
use std::fmt;
use std::path::Path;
use std::process::ExitCode;

/// The version of the document's shape.
pub const SCHEMA: i64 = 1;

/// A diagnostic code. A released code keeps its meaning for good; new kinds of problem get new codes.
pub struct Code {
    pub id: &'static str,
    pub meaning: &'static str,
}

macro_rules! codes {
    ($($name:ident = $id:literal, $meaning:literal;)*) => {
        $(#[doc = $meaning] pub const $name: &str = $id;)*
        /// Every code there is, in the order `docs/ai-usage.md` lists them.
        pub const CODES: &[Code] = &[$(Code { id: $id, meaning: $meaning }),*];
    };
}

codes! {
    USAGE = "RC-CLI-E001", "The command line is wrong: an unknown option, a missing argument, a value that does not parse.";
    CANNOT_READ = "RC-IO-E001", "An input file cannot be read.";
    OUTPUT_EXISTS = "RC-IO-E002", "The output file exists and `--force` was not given.";
    CANNOT_WRITE = "RC-IO-E003", "An output file or folder cannot be written.";
    ASM_ERROR = "RC-ASM-E001", "The assembler refuses the source; `file` and `line` say where.";
    ASM_DENIED = "RC-ASM-E002", "`--deny-warnings` was given and there are warnings.";
    ASM_FORCED_ABSOLUTE = "RC-ASM-W001", "6502: an operand takes the absolute form only because its symbol is defined later in the source.";
    DISK_DAMAGE = "RC-DISK-E001", "`rcdisk validate` found damage in the image.";
    DISK_SUSPECT = "RC-DISK-W001", "`rcdisk validate` found something odd that is not damage.";
    TAPE_PROBLEM = "RC-TAPE-E001", "`rctape validate` found a problem in the tape.";
    CHD_MISMATCH = "RC-CHD-E001", "`rcchd verify` computed another hash than the file holds.";
}

/// A path as the JSON output writes it: with forward slashes on every system.
pub fn slashes(path: &Path) -> String {
    slash_text(&path.to_string_lossy())
}

fn slash_text(path: &str) -> String {
    // elsewhere a backslash is an ordinary character of a file name
    if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.to_string()
    }
}

/// Why a command could not do its work: the text people read, and the same as diagnostics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    text: String,
    diags: Vec<Diag>,
    listed: bool,
}

impl Failure {
    /// A failure about a file: `text` is the whole message, the path included.
    pub fn about(path: &Path, code: &'static str, text: impl Into<String>) -> Self {
        let text = text.into();
        let message = text.replace(&path.display().to_string(), &slashes(path));
        Self {
            diags: vec![Diag::new(path.to_string_lossy(), 0, message).with_code(code)],
            text,
            listed: false,
        }
    }

    /// What is wrong with the contents of a file.
    pub fn in_file(path: &Path, problem: impl fmt::Display) -> Self {
        Self::new(
            format!("{}: {problem}", path.display()),
            vec![Diag::new(path.to_string_lossy(), 0, problem.to_string())],
        )
    }

    /// `text` for people, `diags` for programs.
    pub fn new(text: impl Into<String>, diags: Vec<Diag>) -> Self {
        Self {
            text: text.into(),
            diags,
            listed: false,
        }
    }

    /// Print the diagnostics as lines of their own followed by their number, the way an assembler does.
    pub fn listed(mut self) -> Self {
        self.listed = true;
        self
    }

    pub fn diags(&self) -> &[Diag] {
        &self.diags
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for Failure {}

impl From<String> for Failure {
    fn from(text: String) -> Self {
        Self {
            diags: vec![Diag::new("", 0, text.clone())],
            text,
            listed: false,
        }
    }
}

impl From<&str> for Failure {
    fn from(text: &str) -> Self {
        text.to_string().into()
    }
}

/// `Err` of a message, whatever the function returns otherwise.
pub fn fail<T>(problem: impl Into<Failure>) -> Result<T, Failure> {
    Err(problem.into())
}

/// Problems in source files, one a line.
impl From<Vec<Diag>> for Failure {
    fn from(diags: Vec<Diag>) -> Self {
        let lines: Vec<String> = diags.iter().map(Diag::to_string).collect();
        Self {
            text: lines.join("\n"),
            diags,
            listed: false,
        }
    }
}

impl From<Failure> for String {
    fn from(f: Failure) -> String {
        f.text
    }
}

/// What a command that did its work has to say in `--json` mode.
pub struct Report {
    /// Not 0 when the work was a check and the check failed.
    pub exit: u8,
    pub diags: Vec<Diag>,
    pub result: Json,
}

impl From<Json> for Report {
    fn from(result: Json) -> Self {
        Self {
            exit: 0,
            diags: Vec::new(),
            result,
        }
    }
}

/// The files a command writes, for the `written` array every such command has in its result.
#[derive(Default)]
pub struct Written(Vec<Json>);

impl Written {
    /// Writes a file ([`crate::write_output`]) and remembers it.
    pub fn write(&mut self, path: &Path, bytes: &[u8], force: bool) -> Result<(), Failure> {
        crate::write_output(path, bytes, force)?;
        self.note(path, bytes.len() as u64);
        Ok(())
    }

    /// Remembers a file something else wrote.
    pub fn note(&mut self, path: &Path, bytes: u64) {
        self.0.push(Json::obj([
            ("path", Json::path(path)),
            ("bytes", Json::num(bytes)),
        ]));
    }

    /// `{"written": [...]}` after the other facts of the result.
    pub fn with(self, facts: impl IntoIterator<Item = (&'static str, Json)>) -> Json {
        Json::obj(facts.into_iter().chain([("written", Json::Arr(self.0))]))
    }
}

/// Name and value pairs as an object.
pub fn rows(rows: impl IntoIterator<Item = (String, String)>) -> Json {
    Json::Obj(rows.into_iter().map(|(k, v)| (k, Json::Str(v))).collect())
}

/// An array of strings.
pub fn strings<S: Into<String>>(items: impl IntoIterator<Item = S>) -> Json {
    Json::Arr(items.into_iter().map(Json::str).collect())
}

/// `--json` is among the arguments (used when they do not parse).
pub fn wants_json(args: &[OsString]) -> bool {
    args.iter()
        .skip(1)
        .take_while(|a| *a != "--")
        .any(|a| a == "--json")
}

/// The program that reports.
pub struct Tool {
    pub name: &'static str,
    pub version: &'static str,
    /// The exit status of a command that fails.
    pub failure: u8,
}

impl Tool {
    /// Ends the program: prints the document (`json`) or the error message, and gives the exit status.
    pub fn finish(&self, json: bool, outcome: Result<Report, Failure>) -> ExitCode {
        match outcome {
            Ok(r) => {
                if json {
                    self.print(r.exit, r.diags, r.result);
                }
                ExitCode::from(r.exit)
            }
            Err(f) => {
                if json {
                    self.print(self.failure, f.diags, Json::Null);
                } else if f.listed {
                    err(&format!(
                        "{}\n{}: {} error(s)\n",
                        f.text,
                        self.name,
                        f.diags.len()
                    ));
                } else {
                    err(&format!("{}: {}\n", self.name, f.text));
                }
                ExitCode::from(self.failure)
            }
        }
    }

    /// A command line that did not parse, in `--json` mode. `text` is the argument parser's message.
    pub fn usage_error(&self, exit: i32, text: &str) -> ExitCode {
        let exit = u8::try_from(exit).unwrap_or(2);
        let text = text.split("\n\nUsage:").next().unwrap_or(text).trim();
        let text = text.strip_prefix("error: ").unwrap_or(text);
        let diag = Diag::new("", 0, text).with_code(USAGE);
        self.print(exit, vec![diag], Json::Null);
        ExitCode::from(exit)
    }

    fn print(&self, exit: u8, mut diags: Vec<Diag>, result: Json) {
        for d in &mut diags {
            d.file = slash_text(&d.file);
            d.message = slash_arguments(&d.message);
        }
        diags.sort_by(|a, b| (&a.file, a.line, &a.message).cmp(&(&b.file, b.line, &b.message)));
        let doc = Json::obj([
            ("tool", Json::str(self.name)),
            ("version", Json::str(self.version)),
            ("schema", Json::Num(SCHEMA)),
            ("ok", Json::Bool(exit == 0)),
            ("exit", Json::num(exit)),
            (
                "diagnostics",
                Json::Arr(diags.iter().map(diag_json).collect()),
            ),
            ("result", result),
        ]);
        out(&doc.pretty());
    }
}

/// Messages quote paths as they were given; the ones from the command line are found and written with slashes.
fn slash_arguments(message: &str) -> String {
    let mut text = message.to_string();
    if cfg!(windows) {
        let args = std::env::args_os().skip(1);
        for arg in args.map(|a| a.to_string_lossy().into_owned()) {
            if !arg.contains('\\') {
                continue;
            }
            text = text.replace(&arg, &slash_text(&arg));
        }
    }
    text
}

fn diag_json(d: &Diag) -> Json {
    Json::obj([
        (
            "severity",
            Json::str(match d.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            }),
        ),
        ("file", Json::str(d.file.clone())),
        ("line", Json::num(d.line)),
        ("column", Json::Null),
        ("code", d.code.map_or(Json::Null, Json::str)),
        ("message", Json::str(d.message.clone())),
    ])
}

/// Parses the command line like clap's `parse`, except that in `--json` mode a mistake is a document too. Returns
/// from the calling `main`. (A macro so that this crate does not depend on clap.)
#[macro_export]
macro_rules! parse_args {
    ($cli:ty, $tool:expr, $args:expr) => {{
        let args: Vec<std::ffi::OsString> = $args.into_iter().map(Into::into).collect();
        match <$cli as ::clap::Parser>::try_parse_from(&args) {
            Ok(cli) => cli,
            Err(e) if e.use_stderr() && $crate::report::wants_json(&args) => {
                return $tool.usage_error(e.exit_code(), &e.render().to_string());
            }
            Err(e) => e.exit(),
        }
    }};
}
