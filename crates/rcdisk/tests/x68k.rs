//! X68000 `.xdf` / `.dim` floppies through the library, and the disks of the folder `RC_X68K_DISKS` when it is set.

use rcdisk::{AddOptions, Disk, ReadOptions};

fn blank() -> Box<dyn Disk> {
    rcdisk::create("xdf", None, None).unwrap()
}

fn read(d: &dyn Disk, name: &str) -> Vec<u8> {
    d.read(name, &ReadOptions::default())
        .unwrap()
        .remove(0)
        .data
}

#[test]
fn files_go_on_a_blank_disk_and_come_off_it_in_both_packings() {
    let mut d = blank();
    let free = d.free_blocks();
    // 1232 sectors less the boot sector, the FATs and the directory
    assert_eq!(free, 1232 - 11);
    let data: Vec<u8> = (0..5000u32).map(|n| (n * 7) as u8).collect();
    d.add("game.x", &data, &AddOptions::default()).unwrap();
    d.add("empty.txt", &[], &AddOptions::default()).unwrap();
    assert_eq!(free - d.free_blocks(), 5);
    d.rename("EMPTY.TXT", "none.txt").unwrap();
    for name in ["a.xdf", "a.dim"] {
        let bytes = if name == "a.dim" {
            rcdisk::x68k::repack("xdf", "dim", &d.to_bytes()).unwrap()
        } else {
            d.to_bytes()
        };
        let mut again = rcdisk::open(name, &bytes).unwrap();
        assert_eq!(read(again.as_ref(), "GAME.X"), data);
        assert!(again.check().errors.is_empty());
        assert_eq!(again.to_bytes(), bytes, "{name} is written back as it was");
        assert_eq!(again.remove("*").unwrap(), ["GAME.X", "NONE.TXT"]);
        assert_eq!(again.free_blocks(), free);
        assert_eq!(again.to_bytes().len(), bytes.len());
    }
}

#[test]
fn a_long_name_and_the_pcs_boot_sector_are_read() {
    let mut d = blank();
    d.add("longname.doc", b"text", &AddOptions::default())
        .unwrap();
    let mut b = d.to_bytes();
    let entry = 5 * 1024;
    b[entry..entry + 8].copy_from_slice(b"Readme_f");
    b[entry + 12..entry + 18].copy_from_slice(b"irst_x");
    b[..0x1E].fill(0);
    b[11..13].copy_from_slice(&1024u16.to_le_bytes());
    b[13] = 1;
    b[14] = 1;
    b[16] = 2;
    b[17] = 192;
    b[19..21].copy_from_slice(&1232u16.to_le_bytes());
    b[21] = 0xFE;
    b[22] = 2;
    let mut d = rcdisk::open("a.xdf", &b).unwrap();
    assert_eq!(d.files()[0].name, "Readme_first_x.DOC");
    assert_eq!(read(d.as_ref(), "Readme_first_x.DOC"), b"text");
    d.rename("Readme_first_x.DOC", "short.doc").unwrap();
    assert_eq!(d.files()[0].name, "SHORT.DOC");
}

#[test]
fn damaged_images_are_refused_or_reported() {
    assert!(rcdisk::open("a.xdf", &[0; 1000]).is_err());
    assert!(rcdisk::open("a.dim", &[0; 1000]).is_err());
    let good = blank().to_bytes();
    assert!(
        rcdisk::open("a.xdf", &vec![0; good.len()]).is_err(),
        "no file system"
    );
    // every number of the boot sector set to its extremes: refused or walked, never a panic
    for at in 0x12..0x1E {
        for v in [0, 1, 0xFF] {
            let mut b = good.clone();
            b[at] = v;
            if let Ok(d) = rcdisk::open("a.xdf", &b) {
                let _ = (d.files(), d.info(), d.check(), d.export());
            }
        }
    }
    let mut d = blank();
    d.add("a.x", &[1; 3000], &AddOptions::default()).unwrap();
    let mut b = d.to_bytes();
    b[1024 + 3..1024 + 9].fill(0x22);
    let d = rcdisk::open("a.xdf", &b).unwrap();
    assert!(!d.check().errors.is_empty());
}

/// Every disk with a file system has no damage, and every file can be read.
#[test]
fn the_disks_on_hand_are_read_whole() {
    let Ok(folder) = std::env::var("RC_X68K_DISKS") else {
        eprintln!("skipped: RC_X68K_DISKS is not set");
        return;
    };
    let mut opened = 0;
    for f in std::fs::read_dir(folder).unwrap() {
        let path = f.unwrap().path();
        let name = path.to_string_lossy().into_owned();
        if !(name.ends_with(".dim") || name.ends_with(".xdf")) {
            continue;
        }
        match rcdisk::open(&name, &std::fs::read(&path).unwrap()) {
            Ok(d) => {
                let c = d.check();
                assert!(c.errors.is_empty(), "{name}: {:?}", c.errors);
                let (files, skipped) = d.export();
                assert!(skipped.is_empty(), "{name}: {skipped:?}");
                assert_eq!(files.len(), c.files);
                opened += 1;
            }
            Err(e) => eprintln!("{name}: {e}"),
        }
    }
    assert!(opened > 0);
}
