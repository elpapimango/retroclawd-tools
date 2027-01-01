//! Amiga `.adf` floppies: a raw dump holding an OFS or FFS file system (the work is the `rc-amiga` crate's; this layer
//! maps it to the [`Disk`] operations).
//!
//! File names are paths: `s/startup-sequence` is the file `startup-sequence` in the directory `s`; `add` makes the
//! directories on the way. The format crate has no delete or rename (an AmigaDOS delete must unlink a header from its
//! hash chain and free its blocks, and nothing has checked that against a real disk), so `rm` and `rename` say so.
//! A disk that is not DOS (a game with its own boot block, `NDOS`) is refused with that reason.

use crate::adz;
use crate::cpm::glob;
use crate::{AddOptions, Check, Disk, Exported, Extracted, FileRow, ReadOptions};
use amiga::adf::{Adf, Entry, Format, Fs, STANDARD_BOOT_CODE};

pub struct AdfDisk {
    adf: Adf,
    /// Read from, and written back as, an `.adz` (gzip).
    packed: bool,
}

/// Every file and directory of the disk, as `(path, entry)`, directories first within their parent's order.
fn walk(adf: &Adf) -> Result<Vec<(String, Entry)>, String> {
    let mut out = Vec::new();
    let mut stack = vec![String::new()];
    let mut seen = 0usize;
    while let Some(dir) = stack.pop() {
        for e in adf.list(&dir).map_err(|e| e.to_string())? {
            seen += 1;
            if seen > adf.total_blocks() {
                return Err("the directory tree is larger than the disk: a loop".to_string());
            }
            let path = if dir.is_empty() {
                e.name.clone()
            } else {
                format!("{dir}/{}", e.name)
            };
            if e.is_dir {
                stack.push(path.clone());
            }
            out.push((path, e));
        }
    }
    out.sort_by_key(|(path, _)| path.to_ascii_uppercase());
    Ok(out)
}

impl AdfDisk {
    fn data_per_block(&self) -> usize {
        if self.adf.fs() == Fs::Ffs { 512 } else { 488 }
    }

    fn files_matching(&self, pattern: &str) -> Result<Vec<(String, Entry)>, String> {
        Ok(walk(&self.adf)?
            .into_iter()
            .filter(|(path, e)| !e.is_dir && glob(pattern, path))
            .collect())
    }
}

impl Disk for AdfDisk {
    fn format(&self) -> String {
        if self.packed { "adz" } else { "adf" }.to_string()
    }

    fn description(&self) -> String {
        format!(
            "Amiga {} disk{}, {} blocks",
            if self.adf.fs() == Fs::Ffs {
                "FFS"
            } else {
                "OFS"
            },
            if self.packed { " (gzip, .adz)" } else { "" },
            self.adf.total_blocks()
        )
    }

    fn info(&self) -> Vec<(String, String)> {
        vec![
            ("format".into(), self.format()),
            ("name".into(), self.adf.name()),
            (
                "file system".into(),
                if self.adf.fs() == Fs::Ffs {
                    "FFS"
                } else {
                    "OFS"
                }
                .into(),
            ),
            ("blocks".into(), self.adf.total_blocks().to_string()),
            ("free blocks".into(), self.adf.free_blocks().to_string()),
            (
                "boot code".into(),
                if self.adf.boot_code().iter().any(|&b| b != 0) {
                    "present"
                } else {
                    "none"
                }
                .into(),
            ),
        ]
    }

    fn files(&self) -> Vec<FileRow> {
        let per = self.data_per_block();
        walk(&self.adf)
            .unwrap_or_default()
            .into_iter()
            .map(|(path, e)| FileRow {
                name_hex: path.bytes().map(|b| format!("{b:02x}")).collect(),
                kind: if e.is_dir { "dir" } else { "file" }.to_string(),
                blocks: if e.is_dir {
                    0
                } else {
                    (e.size as usize).div_ceil(per) as u32
                },
                size: (!e.is_dir).then_some(u64::from(e.size)),
                flags: Vec::new(),
                name: path,
            })
            .collect()
    }

    fn free_blocks(&self) -> u64 {
        self.adf.free_blocks() as u64
    }

    fn read(&self, pattern: &str, _: &ReadOptions) -> Result<Vec<Extracted>, String> {
        let found = self.files_matching(pattern)?;
        if found.is_empty() {
            return Err(format!("no file matches \"{pattern}\""));
        }
        found
            .into_iter()
            .map(|(path, _)| {
                let data = self
                    .adf
                    .read_file(&path)
                    .map_err(|e| format!("{path}: {e}"))?;
                Ok(Extracted {
                    file_name: rc_common::host_file_name(&path),
                    name: path,
                    data,
                })
            })
            .collect()
    }

    fn add(&mut self, host_name: &str, data: &[u8], opts: &AddOptions) -> Result<String, String> {
        let path = opts.name.clone().unwrap_or_else(|| {
            std::path::Path::new(host_name)
                .file_name()
                .map_or(host_name.to_string(), |n| n.to_string_lossy().into_owned())
        });
        let exists = walk(&self.adf)?
            .iter()
            .any(|(p, _)| p.eq_ignore_ascii_case(&path));
        if exists {
            return Err(if opts.replace {
                format!(
                    "{path} is on the disk already, and an ADF file cannot be replaced yet (no delete): make a new disk"
                )
            } else {
                format!("{path} is already on the disk")
            });
        }
        // the directories on the way
        let mut dir = String::new();
        let parts: Vec<&str> = path.split('/').collect();
        for part in &parts[..parts.len() - 1] {
            if !dir.is_empty() {
                dir.push('/');
            }
            dir.push_str(part);
            if self.adf.list(&dir).is_err() {
                self.adf.mkdir(&dir).map_err(|e| format!("{dir}: {e}"))?;
            }
        }
        self.adf
            .add_file(&path, data)
            .map_err(|e| format!("{path}: {e}"))?;
        Ok(path)
    }

    fn remove(&mut self, _: &str) -> Result<Vec<String>, String> {
        Err("an ADF cannot delete files yet: the format crate has no delete; make a new disk without them".to_string())
    }

    fn rename(&mut self, _: &str, _: &str) -> Result<(), String> {
        Err("an ADF cannot rename files yet: the format crate has no rename".to_string())
    }

    fn check(&self) -> Check {
        let mut check = Check {
            free_blocks: self.adf.free_blocks() as u64,
            ..Check::default()
        };
        match walk(&self.adf) {
            Ok(all) => check.files = all.iter().filter(|(_, e)| !e.is_dir).count(),
            Err(e) => check.errors.push(e),
        }
        if let Err(e) = self.adf.verify() {
            check.errors.push(e.to_string());
        }
        check
    }

    fn to_bytes(&self) -> Vec<u8> {
        let adf = self.adf.to_bytes();
        if self.packed {
            // a disk this layer parsed is a whole disk, so packing it cannot fail
            adz::pack(&adf).expect("a parsed disk has the size of a disk")
        } else {
            adf
        }
    }

    fn label(&self) -> (String, String) {
        (self.adf.name(), String::new())
    }

    fn export(&self) -> (Vec<Exported>, Vec<String>) {
        let mut files = Vec::new();
        let mut skipped = Vec::new();
        for (path, e) in walk(&self.adf).unwrap_or_default() {
            if e.is_dir {
                continue;
            }
            match self.adf.read_file(&path) {
                Ok(data) => files.push(Exported {
                    name: path.replace('/', "_"),
                    kind: String::new(),
                    data,
                }),
                Err(err) => skipped.push(format!("\"{path}\": {err}")),
            }
        }
        (files, skipped)
    }
}

/// An `.adf`, or an `.adz` (found by the gzip signature; it is written back packed).
pub fn open(bytes: &[u8]) -> Result<Box<dyn Disk>, String> {
    let packed = adz::is_gzip(bytes);
    let raw = adz::unpack_if_packed(bytes)?;
    Ok(Box::new(AdfDisk {
        adf: Adf::parse(&raw).map_err(|e| e.to_string())?,
        packed,
    }))
}

/// A blank disk: `adf` (FFS), `adf-ofs`, `adf-boot` (FFS with the standard boot code, so a startup sequence runs).
pub fn create(format: &str, name: Option<&str>) -> Result<Box<dyn Disk>, String> {
    let (fs, boot) = match format {
        "adf" | "adz" => (Fs::Ffs, false),
        "adf-ofs" => (Fs::Ofs, false),
        "adf-boot" => (Fs::Ffs, true),
        other => {
            return Err(format!(
                "unknown Amiga format \"{other}\" (adf, adf-ofs, adf-boot, adz)"
            ));
        }
    };
    let adf = Adf::format(&Format {
        name: name.unwrap_or("Empty").to_string(),
        fs,
        boot_code: boot.then(|| STANDARD_BOOT_CODE.to_vec()),
        ..Format::default()
    })
    .map_err(|e| e.to_string())?;
    Ok(Box::new(AdfDisk {
        adf,
        packed: format == "adz",
    }))
}
