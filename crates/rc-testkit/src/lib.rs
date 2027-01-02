//! Checks of the `--json` output from outside: `serde_json` reads it and `jsonschema` compares it with
//! `docs/schema/rc-output-v1.json`. Nothing here uses the writer the tools use.

pub use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

fn schema() -> &'static jsonschema::Validator {
    static SCHEMA: OnceLock<jsonschema::Validator> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/schema/rc-output-v1.json");
        let text = std::fs::read_to_string(path).unwrap();
        jsonschema::validator_for(&serde_json::from_str(&text).unwrap()).unwrap()
    })
}

/// A new empty folder for a test.
pub fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rc-json-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A tool run in a folder.
pub struct Tool {
    pub name: &'static str,
    pub exe: &'static str,
    pub dir: PathBuf,
}

impl Tool {
    pub fn output(&self, args: &[&str]) -> Output {
        Command::new(self.exe)
            .args(args)
            .current_dir(&self.dir)
            .output()
            .unwrap()
    }

    /// Runs with `--json` at the end and returns the document, which is all of standard output, fits the schema and
    /// agrees with the exit status.
    pub fn document(&self, args: &[&str]) -> Value {
        let o = self.output(&[args, &["--json"]].concat());
        let text = String::from_utf8(o.stdout).expect("UTF-8");
        let doc: Value =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{args:?}: {e}\n{text}"));
        let wrong: Vec<String> = schema().iter_errors(&doc).map(|e| e.to_string()).collect();
        assert!(wrong.is_empty(), "{args:?}: {wrong:?}\n{text}");
        assert_eq!(doc["tool"], self.name);
        assert_eq!(doc["exit"], json!(o.status.code()), "{args:?}");
        doc
    }

    /// The `result` of a command that succeeds.
    pub fn result(&self, args: &[&str]) -> Value {
        let doc = self.document(args);
        assert_eq!(doc["ok"], true, "{args:?}: {doc:#}");
        doc["result"].clone()
    }

    /// The diagnostics of a command that cannot finish.
    pub fn failure(&self, args: &[&str], exit: i32) -> Vec<Value> {
        let doc = self.document(args);
        assert_eq!(doc["exit"], exit, "{args:?}: {doc:#}");
        assert_eq!(doc["result"], Value::Null, "{args:?}");
        doc["diagnostics"].as_array().unwrap().clone()
    }

    /// Every command and subcommand documents `--json` in its `--help`, which stays text, and answers `--json` without
    /// other arguments with a document.
    pub fn check_every_command(&self) {
        let version = self.output(&["--version", "--json"]);
        assert!(version.status.success());
        assert!(version.stdout.starts_with(self.name.as_bytes()));
        self.check_command(&[]);
    }

    fn check_command(&self, path: &[&str]) {
        let o = self.output(&[path, &["--json", "--help"]].concat());
        assert!(o.status.success(), "{path:?}");
        let help = String::from_utf8(o.stdout).unwrap();
        assert!(help.contains("Usage:"), "{path:?}: {help}");
        assert!(help.contains("--json"), "{path:?}: {help}");
        self.document(path);
        let Some((_, commands)) = help.split_once("\nCommands:\n") else {
            return;
        };
        for line in commands.lines().take_while(|l| !l.is_empty()) {
            // names are indented by two; deeper lines continue a description
            let Some(rest) = line.strip_prefix("  ").filter(|r| !r.starts_with(' ')) else {
                continue;
            };
            let name = rest.split_whitespace().next().unwrap();
            if name != "help" {
                self.check_command(&[path, &[name]].concat());
            }
        }
    }
}

/// Every file below a folder, as sorted `a/b` paths: shows where a tool wrote, and that it wrote nowhere else.
pub fn files_below(dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let e = e.unwrap();
            let name = format!("{prefix}{}", e.file_name().to_str().unwrap());
            if e.file_type().unwrap().is_dir() {
                walk(&e.path(), &format!("{name}/"), out);
            } else {
                out.push(name);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, "", &mut out);
    out.sort();
    out
}
