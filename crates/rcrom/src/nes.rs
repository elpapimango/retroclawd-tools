//! NES / Famicom images (iNES and NES 2.0): what the 16-byte header says. Parsing is `rc-ines`.

use crate::Info;

#[must_use]
pub fn is_ines(b: &[u8]) -> bool {
    b.starts_with(b"NES\x1A")
}

/// # Errors
/// The text of `rc-ines`'s error when the header or the sizes it declares do not fit the file.
pub fn info(file: &[u8]) -> Result<Info, String> {
    let n = ines::Ines::parse(file).map_err(|e| e.to_string())?;
    let mut i = Info {
        kind: if n.nes2 {
            "NES 2.0 image"
        } else {
            "iNES image"
        },
        ..Info::default()
    };
    i.field(
        "mapper",
        format!("{} (submapper {})", n.mapper, n.submapper),
    );
    i.field("PRG ROM", format!("{} KiB", n.prg_rom.len() / 1024));
    if n.chr_rom.is_empty() {
        i.field("CHR", format!("RAM, {} KiB", n.chr_ram / 1024));
    } else {
        i.field("CHR ROM", format!("{} KiB", n.chr_rom.len() / 1024));
    }
    i.field("mirroring", format!("{:?}", n.mirroring));
    i.field("battery", if n.battery { "yes" } else { "no" });
    i.field("timing", format!("{:?}", n.timing));
    i.field("console", format!("{:?}", n.console));
    if n.trainer.is_some() {
        i.notes.push("512-byte trainer present".to_string());
    }
    Ok(i)
}
