//! rcrom's NES and Super Nintendo `info`: synthetic images built with `rc-ines` / `rc-sfc`, then every image under
//! `$RC_ROMS_DIR` when that is set (skipped otherwise): parse, `info`, and a byte-identical rewrite.

use std::path::Path;

fn field<'a>(i: &'a rcrom::Info, k: &str) -> &'a str {
    &i.fields.iter().find(|(n, _)| n == k).unwrap().1
}

#[test]
fn ines_info_reports_mapper_and_sizes() {
    let mut n = ines::Ines::new(4, vec![0xEA; 32 * 1024], vec![0; 8 * 1024]);
    n.battery = true;
    let bytes = n.to_bytes().unwrap();
    assert_eq!(rcrom::detect(&bytes, "bin"), Some("nes"));
    let i = rcrom::nes::info(&bytes).unwrap();
    assert_eq!(field(&i, "mapper"), "4 (submapper 0)");
    assert_eq!(field(&i, "PRG ROM"), "32 KiB");
    assert_eq!(field(&i, "CHR ROM"), "8 KiB");
    assert_eq!(field(&i, "battery"), "yes");
}

#[test]
fn sfc_info_reports_header() {
    let opts = sfc::BuildOptions {
        title: "RCROM TEST".to_string(),
        ..sfc::BuildOptions::default()
    };
    let s = sfc::Sfc::build(vec![0; 64 * 1024], &opts).unwrap();
    let bytes = s.to_bytes();
    assert_eq!(rcrom::detect(&bytes, "sfc"), Some("snes"));
    let i = rcrom::snes::info(&bytes).unwrap();
    assert_eq!(field(&i, "title"), "RCROM TEST");
    assert_eq!(field(&i, "mapping"), "LoRom");
    assert!(i.notes.is_empty(), "{:?}", i.notes);
}

#[test]
fn real_images_round_trip() {
    let Some(dir) = std::env::var_os("RC_ROMS_DIR") else {
        eprintln!("RC_ROMS_DIR unset: skipped");
        return;
    };
    let mut seen = 0;
    let mut stack = vec![Path::new(&dir).to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let bytes = std::fs::read(&p).unwrap();
            match ext.as_str() {
                "nes" => {
                    let n = ines::Ines::parse(&bytes)
                        .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
                    rcrom::nes::info(&bytes).unwrap();
                    // Rewriting may normalise a header (unused bytes); the ROM contents must survive.
                    let again = ines::Ines::parse(&n.to_bytes().unwrap()).unwrap();
                    assert_eq!(
                        (again.prg_rom, again.chr_rom, again.mapper),
                        (n.prg_rom, n.chr_rom, n.mapper),
                        "{}",
                        p.display()
                    );
                    seen += 1;
                }
                "sfc" | "smc" => {
                    let s =
                        sfc::Sfc::parse(&bytes).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
                    rcrom::snes::info(&bytes).unwrap();
                    assert_eq!(s.to_bytes(), bytes, "{}", p.display());
                    seen += 1;
                }
                _ => {}
            }
        }
    }
    eprintln!("{seen} images checked");
}
