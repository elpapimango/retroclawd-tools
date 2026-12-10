//! Super Nintendo images (`.sfc`, `.smc`): the internal header. Parsing and mapping detection are `rc-sfc`.

use crate::Info;

/// # Errors
/// The text of `rc-sfc`'s error when no header position scores as a header.
pub fn info(file: &[u8]) -> Result<Info, String> {
    let s = sfc::Sfc::parse(file).map_err(|e| e.to_string())?;
    let h = &s.header;
    let mut i = Info {
        kind: "Super Nintendo image",
        ..Info::default()
    };
    i.field("title", h.title.clone());
    i.field(
        "mapping",
        format!(
            "{:?}{}",
            s.mapping,
            if h.fast_rom() { " FastROM" } else { "" }
        ),
    );
    i.field(
        "ROM",
        format!(
            "{} KiB (header says 2^{} KiB)",
            s.rom.len() / 1024,
            h.rom_size
        ),
    );
    i.field(
        "RAM",
        format!(
            "{} bytes{}",
            h.ram_bytes(),
            if h.has_battery() { ", battery" } else { "" }
        ),
    );
    i.field("coprocessor", format!("{:?}", h.coprocessor()));
    i.field("country", format!("${:02X}", h.country));
    i.field("version", format!("1.{}", h.version));
    i.field(
        "checksum",
        format!("${:04X} (complement ${:04X})", h.checksum, h.complement),
    );
    i.field("reset vector", format!("${:04X}", h.vectors.reset));
    i.field("NMI vector", format!("${:04X}", h.vectors.nmi));
    if s.copier_header.is_some() {
        i.notes
            .push("512-byte copier header in front of the ROM".to_string());
    }
    if h.checksum.wrapping_add(h.complement) != 0xFFFF {
        i.notes
            .push("checksum and complement do not add up to $FFFF".to_string());
    }
    Ok(i)
}
