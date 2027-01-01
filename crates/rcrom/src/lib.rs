//! Mega Drive, PC Engine, NES, Super Nintendo, Master System, Game Gear and Game Boy ROM images: what is in them, and the repairs that are safe to make.
//!
//! Every layout fact here is marked with where it comes from. `[H]` is the public documentation recalled (the Sega Mega Drive
//! header at `$100`, the Super Magic Drive `.smd` interleave); nothing here is read from another emulator's source.
#![forbid(unsafe_code)]

pub mod atari;
pub mod gb;
pub mod md;
pub mod nes;
pub mod pce;
pub mod sms;
pub mod snes;

/// What `info` knows about a file: ordered `(label, value)` pairs, and free text notes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Info {
    pub kind: &'static str,
    pub fields: Vec<(String, String)>,
    pub notes: Vec<String>,
}

impl Info {
    pub(crate) fn field(&mut self, k: &str, v: impl Into<String>) {
        self.fields.push((k.to_string(), v.into()));
    }
}

/// Decides what a file is by its content, then by its extension (`ext` lower case, without the dot).
#[must_use]
pub fn detect(bytes: &[u8], ext: &str) -> Option<&'static str> {
    if atari::is_a78(bytes) || atari::is_lnx(bytes) || atari::is_bs93(bytes) {
        return Some("atari");
    }
    if matches!(ext, "a26" | "a52" | "a78" | "lnx" | "lyx") {
        return Some("atari");
    }
    if nes::is_ines(bytes) {
        return Some("nes");
    }
    if matches!(ext, "gb" | "gbc") || gb::has_logo(bytes) {
        return Some("gb");
    }
    if matches!(ext, "sfc" | "smc" | "swc" | "fig") {
        return Some("snes");
    }
    if md::is_smd(bytes) {
        return Some("md-smd");
    }
    if md::has_header(bytes) {
        return Some("md");
    }
    if matches!(ext, "sms" | "gg") || sms::header_at(bytes).is_some() {
        return Some("sms");
    }
    match ext {
        "nes" => Some("nes"),
        "pce" | "tg16" => Some("pce"),
        "md" | "gen" | "bin" | "smd" | "32x" => Some("md"),
        _ => None,
    }
}

/// Reads an ASCII field of a header: printable bytes kept, the rest dropped, trailing blanks removed.
pub(crate) fn text(b: &[u8]) -> String {
    let s: String = b
        .iter()
        .map(|&c| {
            if (0x20..0x7F).contains(&c) {
                c as char
            } else {
                ' '
            }
        })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s.trim().to_string()
}
