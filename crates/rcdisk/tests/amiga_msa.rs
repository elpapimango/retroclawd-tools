//! Amiga `.adf` (OFS and FFS) and Atari ST `.msa` images. The file systems and the packing are checked against
//! their documented layouts (the `rc-amiga` crate's ADF notes; the MSA header and run rule), not against rcdisk's own
//! output alone: the Amiga disk is also opened by the format crate directly, and the MSA is built by hand.

use rcdisk::{AddOptions, ReadOptions};

fn add(disk: &mut dyn rcdisk::Disk, name: &str, data: &[u8]) -> Result<String, String> {
    let opts = AddOptions {
        name: Some(name.to_string()),
        ..AddOptions::default()
    };
    disk.add(name, data, &opts)
}

#[test]
fn a_new_adf_is_a_dos_disk_the_format_crate_accepts() {
    for (format, ffs) in [("adf", true), ("adf-ofs", false), ("adf-boot", true)] {
        let disk = rcdisk::create(format, Some("Work"), None).unwrap();
        let bytes = disk.to_bytes();
        assert_eq!(bytes.len(), 901_120);
        assert_eq!(&bytes[..3], b"DOS");
        assert_eq!(bytes[3] & 1 != 0, ffs, "{format}: the FFS flag");
        let adf = amiga::adf::Adf::parse(&bytes).unwrap();
        assert_eq!(adf.name(), "Work");
        adf.verify().unwrap();
        assert!(
            rcdisk::open("x.adf", &bytes)
                .unwrap()
                .check()
                .errors
                .is_empty()
        );
    }
}

#[test]
fn files_and_directories_go_in_and_come_out_on_both_file_systems() {
    for format in ["adf", "adf-ofs"] {
        let mut disk = rcdisk::create(format, None, None).unwrap();
        let big: Vec<u8> = (0..70_000).map(|i| (i * 31 % 251) as u8).collect();
        assert_eq!(
            add(disk.as_mut(), "hello.txt", b"Hello, Amiga\n").unwrap(),
            "hello.txt"
        );
        add(disk.as_mut(), "s/startup-sequence", b"echo hi\n").unwrap();
        add(disk.as_mut(), "s/big.bin", &big).unwrap();
        let reopened = rcdisk::open("disk.adf", &disk.to_bytes()).unwrap();
        let names: Vec<String> = reopened.files().into_iter().map(|f| f.name).collect();
        assert_eq!(
            names,
            ["hello.txt", "s", "s/big.bin", "s/startup-sequence"],
            "{format}"
        );
        let got = reopened.read("s/big.bin", &ReadOptions::default()).unwrap();
        assert_eq!(got[0].data, big, "{format}");
        assert_eq!(got[0].file_name, "s_big.bin");
        assert_eq!(
            reopened.read("s/*", &ReadOptions::default()).unwrap().len(),
            2
        );
        let check = reopened.check();
        assert!(check.errors.is_empty(), "{format}: {:?}", check.errors);
        assert_eq!(check.files, 3);
        // a name that is there already, and a delete the format crate cannot do
        assert!(
            add(disk.as_mut(), "HELLO.TXT", b"x")
                .unwrap_err()
                .contains("already")
        );
        assert!(disk.remove("hello.txt").is_err());
    }
}

#[test]
fn a_disk_that_is_not_dos_is_refused_with_the_reason() {
    let err = rcdisk::open("game.adf", &vec![0u8; 901_120]).err().unwrap();
    assert!(err.contains("DOS"), "{err}");
    assert!(rcdisk::open("short.adf", &[0u8; 100]).is_err());
}

fn st_with(files: &[(&str, &[u8])]) -> Box<dyn rcdisk::Disk> {
    let mut disk = rcdisk::create("st", None, None).unwrap();
    for (name, data) in files {
        add(disk.as_mut(), name, data).unwrap();
    }
    disk
}

#[test]
fn an_msa_is_the_st_inside_and_converts_both_ways() {
    let st = st_with(&[("HELLO.TXT", b"Hello, ST\r\n"), ("RUN.PRG", &[0xE5; 3000])]);
    let (msa, _) = rcdisk::convert(st.as_ref(), "msa").unwrap();
    let msa_bytes = msa.to_bytes();
    assert_eq!(&msa_bytes[..2], &[0x0E, 0x0F]);
    assert!(
        msa_bytes.len() < st.to_bytes().len() / 4,
        "empty tracks pack"
    );
    // header: 9 sectors per track, 2 sides (stored 1), tracks 0-79
    assert_eq!(&msa_bytes[2..10], &[0, 9, 0, 1, 0, 0, 0, 79]);
    let reopened = rcdisk::open("disk.msa", &msa_bytes).unwrap();
    assert_eq!(reopened.format(), "msa");
    let got = reopened.read("RUN.PRG", &ReadOptions::default()).unwrap();
    assert_eq!(
        got[0].data,
        vec![0xE5; 3000],
        "the $E5 byte itself is packed as a run"
    );
    let (back, _) = rcdisk::convert(reopened.as_ref(), "st").unwrap();
    assert_eq!(back.to_bytes(), st.to_bytes());
    // changing the .msa changes what is inside and keeps it an .msa
    let mut reopened = reopened;
    add(reopened.as_mut(), "NEW.TXT", b"new").unwrap();
    let again = rcdisk::open("disk.msa", &reopened.to_bytes()).unwrap();
    assert_eq!(
        again.read("NEW.TXT", &ReadOptions::default()).unwrap()[0].data,
        b"new"
    );
}

#[test]
fn a_hand_made_msa_unpacks_and_a_damaged_one_is_an_error() {
    // one track of 9 sectors, one side: first stored raw would be 4608 bytes; here packed as three runs
    let mut msa = Vec::new();
    for w in [0x0E0Fu16, 9, 0, 0, 0] {
        msa.extend_from_slice(&w.to_be_bytes());
    }
    let packed: Vec<u8> = [
        &[0xAA][..],                   // a literal
        &[0xE5, 0x00, 0x11, 0xFF][..], // 4607 zero bytes ... (0x11FF)
    ]
    .concat();
    msa.extend_from_slice(&(packed.len() as u16).to_be_bytes());
    msa.extend_from_slice(&packed);
    let st = rcdisk::msa::decode(&msa).unwrap();
    assert_eq!(st.len(), 4608);
    assert_eq!(st[0], 0xAA);
    assert!(st[1..].iter().all(|&b| b == 0));
    // a run that overshoots the track, and a cut file
    let mut over = msa.clone();
    let at = over.len() - 2;
    over[at] = 0xFF;
    assert!(rcdisk::msa::decode(&over).is_err());
    assert!(rcdisk::msa::decode(&msa[..msa.len() - 1]).is_err());
}
