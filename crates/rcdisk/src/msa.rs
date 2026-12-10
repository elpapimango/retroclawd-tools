//! Atari ST `.msa` (Magic Shadow Archiver) disk images: a `.st` with each track run-length packed. `rcdisk` opens one
//! as the `.st` it holds (and writes it back packed), and `convert` goes either way.
//!
//! Layout, from the public format description `[H]`: a header of five big-endian words, `$0E0F`, sectors per track,
//! sides minus one, first track, last track; then for each track, side 0 then side 1, a big-endian word with the length
//! of the stored track and that many bytes. A stored length of exactly one raw track (sectors times 512) means the
//! bytes are raw; a shorter one is packed: `$E5`, a data byte and a big-endian count stand for that many repeats of the
//! byte; any other byte is itself. The raw order, track by track and side by side, is the `.st` order.

use crate::{AddOptions, Check, Disk, Exported, Extracted, FileRow, ReadOptions};

const SECTOR: usize = 512;
const MAGIC: u16 = 0x0E0F;
const RUN: u8 = 0xE5;

pub fn is_msa(bytes: &[u8]) -> bool {
    bytes.starts_with(&MAGIC.to_be_bytes())
}

/// The `.st` bytes of an `.msa`.
pub fn decode(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let word = |at: usize| -> Result<usize, String> {
        bytes
            .get(at..at + 2)
            .map(|b| usize::from(u16::from_be_bytes([b[0], b[1]])))
            .ok_or_else(|| "the .msa ends inside its header".to_string())
    };
    if word(0)? != usize::from(MAGIC) {
        return Err("not an .msa (the file does not start with $0E0F)".to_string());
    }
    let (spt, sides, first, last) = (word(2)?, word(4)? + 1, word(6)?, word(8)?);
    if !(1..=36).contains(&spt) || sides > 2 || first > last || last > 85 {
        return Err(format!(
            "an .msa with {spt} sectors, {sides} sides, tracks {first}-{last} is not a floppy"
        ));
    }
    let raw = spt * SECTOR;
    let mut out = vec![0u8; first * sides * raw];
    let mut at = 10;
    for _ in first..=last {
        for _ in 0..sides {
            let len = word(at)?;
            at += 2;
            let stored = bytes
                .get(at..at + len)
                .ok_or_else(|| "the .msa ends inside a track".to_string())?;
            at += len;
            if len == raw {
                out.extend_from_slice(stored);
                continue;
            }
            let start = out.len();
            let mut i = 0;
            while i < stored.len() {
                if stored[i] == RUN {
                    let (Some(&byte), Some(count)) = (stored.get(i + 1), stored.get(i + 2..i + 4))
                    else {
                        return Err("a run at the end of a track is cut short".to_string());
                    };
                    let count = usize::from(u16::from_be_bytes([count[0], count[1]]));
                    if out.len() - start + count > raw {
                        return Err("a packed track holds more than a track".to_string());
                    }
                    out.resize(out.len() + count, byte);
                    i += 4;
                } else {
                    out.push(stored[i]);
                    i += 1;
                }
            }
            if out.len() - start != raw {
                return Err(format!(
                    "a packed track unpacks to {} bytes, not {raw}",
                    out.len() - start
                ));
            }
        }
    }
    Ok(out)
}

fn pack(track: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < track.len() {
        let byte = track[i];
        let mut n = 1;
        while i + n < track.len() && track[i + n] == byte && n < 0xFFFF {
            n += 1;
        }
        if n >= 4 || byte == RUN {
            out.push(RUN);
            out.push(byte);
            out.extend_from_slice(&(n as u16).to_be_bytes());
        } else {
            out.extend(std::iter::repeat_n(byte, n));
        }
        i += n;
    }
    out
}

/// The `.msa` of `.st` bytes: the geometry comes from the boot sector's BPB.
pub fn encode(st: &[u8]) -> Result<Vec<u8>, String> {
    let le = |at: usize| usize::from(u16::from_le_bytes([st[at], st[at + 1]]));
    if st.len() < SECTOR {
        return Err("too short for a boot sector".to_string());
    }
    let (spt, sides, total) = (le(24), le(26), le(19));
    if !(1..=36).contains(&spt) || !(1..=2).contains(&sides) || total * SECTOR != st.len() {
        return Err(format!(
            "the boot sector says {spt} sectors per track, {sides} sides, {total} sectors: not the {} bytes here",
            st.len()
        ));
    }
    let raw = spt * SECTOR;
    let tracks = st.len() / (raw * sides);
    if tracks == 0 || tracks * raw * sides != st.len() {
        return Err("the image is not a whole number of tracks".to_string());
    }
    let mut out = Vec::new();
    for word in [MAGIC, spt as u16, sides as u16 - 1, 0, tracks as u16 - 1] {
        out.extend_from_slice(&word.to_be_bytes());
    }
    for track in st.chunks(raw) {
        let packed = pack(track);
        let stored: &[u8] = if packed.len() < raw { &packed } else { track };
        out.extend_from_slice(&(stored.len() as u16).to_be_bytes());
        out.extend_from_slice(stored);
    }
    Ok(out)
}

/// An `.msa` opened as the `.st` inside, written back packed.
pub struct MsaDisk {
    inner: Box<dyn Disk>,
}

pub fn open(bytes: &[u8]) -> Result<Box<dyn Disk>, String> {
    Ok(Box::new(MsaDisk {
        inner: crate::st::open(&decode(bytes)?)?,
    }))
}

impl Disk for MsaDisk {
    fn format(&self) -> String {
        "msa".to_string()
    }
    fn description(&self) -> String {
        format!("{} in an .msa", self.inner.description())
    }
    fn read_only(&self) -> Option<String> {
        self.inner.read_only()
    }
    fn info(&self) -> Vec<(String, String)> {
        let mut info = self.inner.info();
        if let Some(first) = info.first_mut() {
            first.1 = "msa".to_string();
        }
        info
    }
    fn files(&self) -> Vec<FileRow> {
        self.inner.files()
    }
    fn free_blocks(&self) -> u64 {
        self.inner.free_blocks()
    }
    fn read(&self, pattern: &str, opts: &ReadOptions) -> Result<Vec<Extracted>, String> {
        self.inner.read(pattern, opts)
    }
    fn add(&mut self, host_name: &str, data: &[u8], opts: &AddOptions) -> Result<String, String> {
        self.inner.add(host_name, data, opts)
    }
    fn remove(&mut self, pattern: &str) -> Result<Vec<String>, String> {
        self.inner.remove(pattern)
    }
    fn rename(&mut self, old: &str, new: &str) -> Result<(), String> {
        self.inner.rename(old, new)
    }
    fn check(&self) -> Check {
        self.inner.check()
    }
    fn to_bytes(&self) -> Vec<u8> {
        // the inner disk is a valid .st, so its geometry is readable
        encode(&self.inner.to_bytes()).unwrap_or_default()
    }
    fn label(&self) -> (String, String) {
        self.inner.label()
    }
    fn export(&self) -> (Vec<Exported>, Vec<String>) {
        self.inner.export()
    }
}
