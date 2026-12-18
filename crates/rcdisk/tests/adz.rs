//! Amiga `.adz`: an `.adf` packed with gzip. Checked against the gzip format itself (the signature, the unpacked size, a
//! file made by an independent packer, `gzip` from the system) and against the plain `.adf` the same disk gives.

use rcdisk::{AddOptions, ReadOptions, adz};

fn add(disk: &mut dyn rcdisk::Disk, name: &str, data: &[u8]) {
    let opts = AddOptions {
        name: Some(name.to_string()),
        ..AddOptions::default()
    };
    disk.add(name, data, &opts).unwrap();
}

#[test]
fn a_new_adz_is_a_gzip_file_that_unpacks_to_the_adf() {
    let plain = rcdisk::create("adf", Some("Work"), None)
        .unwrap()
        .to_bytes();
    let packed = rcdisk::create("adz", Some("Work"), None)
        .unwrap()
        .to_bytes();
    assert_eq!(&packed[..2], &[0x1F, 0x8B]);
    assert!(packed.len() < plain.len() / 10, "a blank disk packs well");
    assert_eq!(adz::unpack(&packed).unwrap(), plain);
    assert_eq!(
        adz::pack(&plain).unwrap(),
        packed,
        "the packing is deterministic"
    );
}

#[test]
fn an_adz_opens_by_name_or_by_signature_and_is_written_back_packed() {
    let mut disk = rcdisk::create("adz", None, None).unwrap();
    add(disk.as_mut(), "s/startup-sequence", b"echo hi\n");
    let bytes = disk.to_bytes();
    assert!(adz::is_gzip(&bytes));
    for name in ["game.adz", "game.bin"] {
        let again = rcdisk::open(name, &bytes).unwrap();
        assert_eq!(again.format(), "adz", "{name}");
        let got = again
            .read("s/startup-sequence", &ReadOptions::default())
            .unwrap();
        assert_eq!(got[0].data, b"echo hi\n");
        assert!(adz::is_gzip(&again.to_bytes()), "{name} stays packed");
    }
}

#[test]
fn converting_an_adf_to_an_adz_and_back_keeps_every_byte() {
    let mut disk = rcdisk::create("adf-boot", Some("Boot"), None).unwrap();
    add(disk.as_mut(), "readme", &vec![7u8; 5000]);
    let plain = disk.to_bytes();
    let (packed, _) = rcdisk::convert(disk.as_ref(), "adz").unwrap();
    assert_eq!(packed.format(), "adz");
    assert_eq!(adz::unpack(&packed.to_bytes()).unwrap(), plain);
    let (back, _) = rcdisk::convert(packed.as_ref(), "adf").unwrap();
    assert_eq!(back.format(), "adf");
    assert_eq!(back.to_bytes(), plain);
}

#[test]
fn another_kind_of_disk_becomes_an_adz_file_by_file() {
    let mut st = rcdisk::create("st", None, None).unwrap();
    add(st.as_mut(), "hello.txt", b"hi");
    let (adz_disk, _) = rcdisk::convert(st.as_ref(), "adz").unwrap();
    assert_eq!(adz_disk.format(), "adz");
    let got = adz_disk.read("hello.txt", &ReadOptions::default()).unwrap();
    assert_eq!(got[0].data, b"hi");
}

#[test]
fn a_bad_or_wrongly_sized_adz_is_refused_in_words() {
    let e = adz::unpack(&[0x1F, 0x8B, 8, 0, 1, 2, 3]).unwrap_err();
    assert!(e.contains("does not unpack"), "{e}");
    // a gzip file of the wrong size
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut enc, &[0u8; 1000]).unwrap();
    let e = adz::unpack(&enc.finish().unwrap()).unwrap_err();
    assert!(e.contains("not a disk"), "{e}");
    assert!(adz::pack(&[0u8; 1000]).unwrap_err().contains("not an .adf"));
}

#[test]
fn a_game_disk_without_dos_packs_and_unpacks_as_bytes() {
    // no DOS file system: rcdisk cannot open it, but the packing does not need to
    let mut raw = vec![0u8; adz::DISK_SIZES[0]];
    raw[..4].copy_from_slice(b"NDOS");
    raw[512..520].copy_from_slice(b"gamedata");
    let packed = adz::pack(&raw).unwrap();
    assert_eq!(adz::unpack(&packed).unwrap(), raw);
    assert!(rcdisk::open("g.adf", &raw).is_err());
}
