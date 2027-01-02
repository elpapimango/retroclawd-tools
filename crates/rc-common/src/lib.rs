//! Pieces every retroclawd tool shares: how numbers are written on a command line, how a problem in a
//! source file is reported, and the "never overwrite without `--force`" rule for output files.

pub mod dbg;
pub mod json;
pub mod obj;
pub mod prg;
pub mod report;

use report::Failure;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// How bad a [`Diag`] is: an error fails the run, a warning does not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Severity {
    #[default]
    Error,
    Warning,
}

/// A problem tied to a place in a source file. `Display` is `file:line: message`, the shape editors
/// and terminals make clickable; a warning says so: `file:line: warning: message`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diag {
    pub severity: Severity,
    pub file: String,
    /// 1-based; 0 when the problem is not about a line.
    pub line: usize,
    /// One of [`report::CODES`], for the JSON output; the text does not show it.
    pub code: Option<&'static str>,
    pub message: String,
}

impl Diag {
    /// An error.
    pub fn new(file: impl Into<String>, line: usize, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            file: file.into(),
            line,
            code: None,
            message: message.into(),
        }
    }

    pub fn with_code(mut self, code: &'static str) -> Self {
        self.code = Some(code);
        self
    }

    pub fn warning(file: impl Into<String>, line: usize, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            ..Self::new(file, line, message)
        }
    }
}

impl fmt::Display for Diag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.severity {
            Severity::Error => "",
            Severity::Warning => "warning: ",
        };
        if self.line == 0 {
            write!(f, "{}: {kind}{}", self.file, self.message)
        } else {
            write!(f, "{}:{}: {kind}{}", self.file, self.line, self.message)
        }
    }
}

impl std::error::Error for Diag {}

/// Parses a number as people write addresses: `$C000`, `0xC000`, `C000h`, `%1010`, `0b1010` or decimal.
pub fn parse_number(text: &str) -> Result<i64, String> {
    let t = text.trim();
    let (digits, radix) = if let Some(h) = t.strip_prefix('$') {
        (h, 16)
    } else if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        (h, 16)
    } else if let Some(b) = t.strip_prefix('%') {
        (b, 2)
    } else if let Some(b) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        (b, 2)
    } else if t.len() > 1
        && t.ends_with(['h', 'H'])
        && t.chars().next().is_some_and(|c| c.is_ascii_digit())
    {
        (&t[..t.len() - 1], 16)
    } else {
        (t, 10)
    };
    if digits.is_empty() {
        return Err(format!("\"{text}\" is not a number"));
    }
    i64::from_str_radix(&digits.replace('_', ""), radix)
        .map_err(|_| format!("\"{text}\" is not a number"))
}

/// Like [`parse_number`] but the value must be a 16-bit address.
pub fn parse_address(text: &str) -> Result<u16, String> {
    let value = parse_number(text)?;
    u16::try_from(value).map_err(|_| format!("\"{text}\" does not fit in 16 bits"))
}

/// Prints to standard output; a closed pipe (`rcdisk list | head`) ends the program quietly instead of
/// panicking like `println!`.
pub fn out(text: &str) {
    use std::io::Write as _;
    let mut stdout = io::stdout().lock();
    if let Err(e) = stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
        && e.kind() == io::ErrorKind::BrokenPipe
    {
        std::process::exit(0);
    }
}

/// Writes raw bytes to standard output, with the same closed-pipe rule as [`out`].
pub fn out_bytes(bytes: &[u8]) {
    use std::io::Write as _;
    let mut stdout = io::stdout().lock();
    if let Err(e) = stdout.write_all(bytes).and_then(|()| stdout.flush())
        && e.kind() == io::ErrorKind::BrokenPipe
    {
        std::process::exit(0);
    }
}

/// Prints to standard error (messages and progress); never panics.
pub fn err(text: &str) {
    use std::io::Write as _;
    let _ = io::stderr().lock().write_all(text.as_bytes());
}

/// Reads an input file.
pub fn read_file(path: &Path) -> Result<Vec<u8>, Failure> {
    fs::read(path).map_err(|e| cannot_read(path, &e))
}

/// Reads a text file (UTF-8).
pub fn read_text(path: &Path) -> Result<String, Failure> {
    fs::read_to_string(path).map_err(|e| cannot_read(path, &e))
}

fn cannot_read(path: &Path, e: &io::Error) -> Failure {
    Failure::about(
        path,
        report::CANNOT_READ,
        format!("cannot read {}: {e}", path.display()),
    )
}

/// Makes a folder for output files (and its parents).
pub fn create_folder(path: &Path) -> Result<(), Failure> {
    fs::create_dir_all(path).map_err(|e| {
        Failure::about(
            path,
            report::CANNOT_WRITE,
            format!("cannot create {}: {e}", path.display()),
        )
    })
}

/// A name stored in an image, as the name of a file in an output folder: `/`, `\`, `:` and control characters become
/// `_`, and so does every character of a name of only dots and spaces (`..`); an empty name is `_`. The result is
/// always one plain path component, on Windows and Unix alike; any other name is unchanged.
pub fn host_file_name(name: &str) -> String {
    if name.is_empty() {
        return "_".to_string();
    }
    // Windows drops dots and spaces at the end, so `.. ` is `..` there
    let only_dots = name.chars().all(|c| c == '.' || c == ' ');
    name.chars()
        .map(|c| {
            if only_dots || matches!(c, '/' | '\\' | ':') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// Writes `bytes` to `path`. An existing file is an error unless `force`; the file is written to a
/// sibling temporary name first so a failure never leaves half a file behind.
pub fn write_file(path: &Path, bytes: &[u8], force: bool) -> Result<(), String> {
    write_output(path, bytes, force).map_err(String::from)
}

/// [`write_file`], with the error as a [`Failure`].
pub fn write_output(path: &Path, bytes: &[u8], force: bool) -> Result<(), Failure> {
    if !force && path.exists() {
        return Err(Failure::about(
            path,
            report::OUTPUT_EXISTS,
            format!("{} exists; use --force to overwrite it", path.display()),
        ));
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".rc-tmp");
    let tmp = std::path::PathBuf::from(tmp);
    let write = || -> io::Result<()> {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&tmp);
        Failure::about(
            path,
            report::CANNOT_WRITE,
            format!("cannot write {}: {e}", path.display()),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_every_notation() {
        assert_eq!(parse_number("$C000"), Ok(0xC000));
        assert_eq!(parse_number("0xc000"), Ok(0xC000));
        assert_eq!(parse_number("0C000h"), Ok(0xC000));
        assert_eq!(parse_number("%1010"), Ok(10));
        assert_eq!(parse_number("0b1010"), Ok(10));
        assert_eq!(parse_number("49152"), Ok(49152));
        assert_eq!(parse_number("1_000"), Ok(1000));
        assert!(parse_number("nope").is_err());
        assert!(parse_number("$").is_err());
        assert_eq!(
            parse_address("0x10000").unwrap_err(),
            "\"0x10000\" does not fit in 16 bits"
        );
    }

    #[test]
    fn an_existing_file_needs_force() {
        let dir = std::env::temp_dir().join(format!("rc-common-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("out.bin");
        write_file(&path, b"one", false).unwrap();
        assert!(
            write_file(&path, b"two", false)
                .unwrap_err()
                .contains("--force")
        );
        assert_eq!(fs::read(&path).unwrap(), b"one");
        write_file(&path, b"two", true).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        fs::remove_dir_all(&dir).unwrap();
    }
}
