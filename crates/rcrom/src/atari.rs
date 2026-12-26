//! Atari console images: 2600 and 5200 cartridges (the ROM alone), 7800 `.a78`, Lynx `.lnx` and `BS93` programs.
//!
//! Sources: the A78 header specification (<https://7800.8bitdev.org/index.php/A78_Header_Specification>): 128 bytes,
//! `ATARI7800` at offset 1, the title at 17 (32 bytes), the ROM size at 49 and the cartridge type at 53 (high byte
//! first), the TV type at 57, and the closing text at 100. Lynx: a 64-byte `LNX` header holds the page size of bank 0
//! at 4 (low byte first), the title at 10, the maker at 42 and the screen rotation at 58. A `BS93` program is
//! `$80 $08`, load address and length (high byte first), `BS93`, then the code.
use crate::Info;

pub const A78_HEADER: usize = 128;
pub const LNX_HEADER: usize = 64;
const A78_END: &[u8; 28] = b"ACTUAL CART DATA STARTS HERE";

#[must_use]
pub fn is_a78(b: &[u8]) -> bool {
    b.len() >= A78_HEADER && &b[1..10] == b"ATARI7800"
}

#[must_use]
pub fn is_lnx(b: &[u8]) -> bool {
    b.len() >= LNX_HEADER && &b[..4] == b"LYNX"
}

#[must_use]
pub fn is_bs93(b: &[u8]) -> bool {
    b.len() >= 10 && &b[6..10] == b"BS93"
}

/// The bytes of the header in front of the ROM.
#[must_use]
pub fn header_len(b: &[u8]) -> usize {
    if is_a78(b) {
        A78_HEADER
    } else if is_lnx(b) {
        LNX_HEADER
    } else {
        0
    }
}

/// A version 3 header for a ROM of `size` bytes without extra hardware.
#[must_use]
pub fn a78_header(title: &str, size: usize, pal: bool) -> [u8; A78_HEADER] {
    let mut h = [0; A78_HEADER];
    h[0] = 3;
    h[1..10].copy_from_slice(b"ATARI7800");
    for (to, from) in h[17..49].iter_mut().zip(title.bytes()) {
        *to = from;
    }
    h[49..53].copy_from_slice(&(size as u32).to_be_bytes());
    h[55] = 1; // joysticks
    h[56] = 1;
    h[57] = u8::from(pal);
    h[100..].copy_from_slice(A78_END);
    h
}

/// A header for a ROM of `size` bytes in one bank of 256 blocks.
pub fn lnx_header(title: &str, size: usize) -> Result<[u8; LNX_HEADER], String> {
    let page = [256, 512, 1024, 2048]
        .into_iter()
        .find(|p| size <= p * 256)
        .ok_or("a Lynx bank holds at most 512 KiB")?;
    let mut h = [0; LNX_HEADER];
    h[..4].copy_from_slice(b"LYNX");
    h[4..6].copy_from_slice(&(page as u16).to_le_bytes());
    h[8..10].copy_from_slice(&1u16.to_le_bytes()); // header version
    for (to, from) in h[10..41].iter_mut().zip(title.bytes()) {
        *to = from;
    }
    Ok(h)
}

#[must_use]
pub fn info(b: &[u8], ext: &str) -> Info {
    let mut i = Info::default();
    let text = |r: std::ops::Range<usize>| crate::text(&b[r]);
    if is_a78(b) {
        i.kind = "Atari 7800 cartridge (.a78)";
        i.field("title", text(17..49));
        let size = u32::from_be_bytes([b[49], b[50], b[51], b[52]]) as usize;
        i.field("rom size", format!("{size} bytes"));
        i.field("cartridge type", format!("${:02X}{:02X}", b[53], b[54]));
        i.field("tv", if b[57] & 1 == 1 { "PAL" } else { "NTSC" });
        if size != b.len() - A78_HEADER {
            i.notes.push(format!(
                "the file holds {} bytes of ROM",
                b.len() - A78_HEADER
            ));
        }
    } else if is_lnx(b) {
        i.kind = "Atari Lynx cartridge (.lnx)";
        i.field("title", text(10..42));
        i.field("maker", text(42..58));
        i.field(
            "page size",
            format!("{} bytes", u16::from_le_bytes([b[4], b[5]])),
        );
        i.field(
            "rotation",
            match b[58] {
                1 => "left",
                2 => "right",
                _ => "none",
            },
        );
        i.field("rom size", format!("{} bytes", b.len() - LNX_HEADER));
    } else if is_bs93(b) {
        i.kind = "Atari Lynx program (BS93)";
        i.field(
            "load address",
            format!("${:04X}", u16::from_be_bytes([b[2], b[3]])),
        );
        i.field("size", format!("{} bytes", b.len() - 10));
    } else {
        i.kind = match ext {
            "a52" => "Atari 5200 cartridge",
            "a78" => "Atari 7800 cartridge without a header",
            "lnx" | "lyx" => "Atari Lynx cartridge without a header",
            _ => "Atari 2600 cartridge",
        };
        i.field("size", format!("{} bytes", b.len()));
        // where the machine starts: the 6507 reads $FFFC of the last bank, the 5200 $BFFE, the 7800 $FFFC
        let at = match ext {
            "a52" => 2,
            "lnx" | "lyx" => return i,
            _ => 4,
        };
        if b.len() >= at {
            let v = u16::from_le_bytes([b[b.len() - at], b[b.len() - at + 1]]);
            i.field("start address", format!("${v:04X}"));
        }
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_are_recognised_and_read_back() {
        let mut a78 = a78_header("HELLO", 32768, true).to_vec();
        a78.resize(A78_HEADER + 32768, 0);
        assert!(is_a78(&a78));
        assert_eq!(header_len(&a78), 128);
        let i = info(&a78, "a78");
        assert!(i.fields.contains(&("title".into(), "HELLO".into())));
        assert!(i.fields.contains(&("tv".into(), "PAL".into())));
        assert!(i.notes.is_empty());

        let mut lnx = lnx_header("HELLO", 128 * 1024).unwrap().to_vec();
        lnx.resize(LNX_HEADER + 128 * 1024, 0);
        assert!(is_lnx(&lnx));
        assert!(
            info(&lnx, "lnx")
                .fields
                .contains(&("page size".into(), "512 bytes".into()))
        );
        assert!(lnx_header("TOO BIG", 1 << 20).is_err());
    }
}
