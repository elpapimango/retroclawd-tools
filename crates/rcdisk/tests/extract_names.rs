//! A name stored in an image is data from somebody else: `extract` must write into the output folder whatever it says.
//! The images are crafted by writing the names into the directory, where `add` would refuse them.

use rc_testkit::{Tool, files_below, folder};

fn rcdisk(test: &str) -> Tool {
    let t = Tool {
        name: "rcdisk",
        exe: env!("CARGO_BIN_EXE_rcdisk"),
        dir: folder(&format!("rcdisk-names-{test}")),
    };
    std::fs::write(t.dir.join("data"), b"data").unwrap();
    t
}

fn run(t: &Tool, args: &[&str]) {
    let o = t.output(args);
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success(), "{args:?}: {err}");
}

/// Puts one file on a new disk, writes `stored` over its 11 name bytes, extracts everything to `deep/out` and returns
/// the files that appeared.
fn extract_patched(t: &Tool, image: &str, stored: &[u8; 11]) -> Vec<String> {
    for old in [image, "deep"] {
        let _ = std::fs::remove_file(t.dir.join(old));
        let _ = std::fs::remove_dir_all(t.dir.join(old));
    }
    run(t, &["create", image]);
    run(t, &["add", image, "data", "--name", "QQQQQQQQ.QQQ"]);
    let path = t.dir.join(image);
    let mut bytes = std::fs::read(&path).unwrap();
    let at = bytes
        .windows(11)
        .position(|w| w == b"QQQQQQQQQQQ")
        .expect("the directory entry");
    bytes[at..at + 11].copy_from_slice(stored);
    std::fs::write(&path, bytes).unwrap();
    run(t, &["extract", image, "-d", "deep/out"]);
    let mut files = files_below(&t.dir);
    files.retain(|f| f != image && f != "data");
    files
}

#[test]
fn fat_names_stay_in_the_folder() {
    let t = rcdisk("fat");
    for (stored, file) in [
        (b"GAME    PRG", "GAME.PRG"),
        (b"A.B-C~1 X  ", "A.B-C~1.X"),
        (b"../EVIL TXT", ".._EVIL.TXT"),
        (b"..\\EVIL TXT", ".._EVIL.TXT"),
        (b"/EVIL   TXT", "_EVIL.TXT"),
        (b"\\EVIL   TXT", "_EVIL.TXT"),
        (b"C:EVIL  TXT", "C_EVIL.TXT"),
        (b"A\x01B\x7F    TXT", "A_B_.TXT"),
        (b"..         ", "__"),
        (b".          ", "_"),
        (b".       .  ", "___"),
        (b"           ", "_"),
    ] {
        let found = extract_patched(&t, "a.st", stored);
        assert_eq!(found, [format!("deep/out/{file}")], "{stored:?}");
    }
}

#[test]
fn cpm_names_stay_in_the_folder() {
    let t = rcdisk("cpm");
    for (stored, file) in [
        (b"GAME    BIN", "GAME.BIN"),
        (b"A-B$#1  X  ", "A-B$#1.X"),
        (b"/EVIL   TXT", "_EVIL.TXT"),
        (b"\\EVIL   TXT", "_EVIL.TXT"),
        (b"SUB/EVILTXT", "SUB_EVIL.TXT"),
        (b"SUB\\EVILTXT", "SUB_EVIL.TXT"),
        // bit 7 of a name byte is an attribute, not part of the character
        (b"\xAFEVIL   TXT", "_EVIL.TXT"),
    ] {
        let found = extract_patched(&t, "a.dsk", stored);
        assert_eq!(found, [format!("deep/out/{file}")], "{stored:?}");
    }
}

#[test]
fn amiga_names_stay_in_the_folder() {
    let t = rcdisk("adf");
    run(&t, &["create", "a.adf"]);
    // AmigaDOS allows every one of these; only `/` and `:` are special to it
    for name in [
        "..",
        "...",
        "..\\evil",
        "\\evil",
        "s/..\\..\\evil",
        "s/startup-sequence",
        "Read Me.txt",
    ] {
        run(&t, &["add", "a.adf", "data", "--name", name]);
    }
    run(&t, &["extract", "a.adf", "-d", "deep/out"]);
    let mut expected = [
        "a.adf",
        "data",
        "deep/out/__",
        "deep/out/___",
        "deep/out/.._evil",
        "deep/out/_evil",
        "deep/out/s_.._.._evil",
        "deep/out/s_startup-sequence",
        "deep/out/Read Me.txt",
    ]
    .map(str::to_string)
    .to_vec();
    expected.sort();
    assert_eq!(files_below(&t.dir), expected);
}

#[test]
fn names_that_become_equal_are_all_kept() {
    let t = rcdisk("equal");
    run(&t, &["create", "a.adf"]);
    for name in ["a\\b.txt", "a_b.txt", "a/b.txt"] {
        run(&t, &["add", "a.adf", "data", "--name", name]);
    }
    run(&t, &["extract", "a.adf", "-d", "out"]);
    assert_eq!(
        files_below(&t.dir.join("out")),
        ["a_b-2.txt", "a_b-3.txt", "a_b.txt"]
    );
}

#[test]
fn hard_disk_names_stay_in_the_folder() {
    let t = rcdisk("hd");
    run(&t, &["hd", "new", "hd.img", "--size", "8M"]);
    run(&t, &["hd", "add", "hd.img", "data"]);
    let path = t.dir.join("hd.img");
    let blank = std::fs::read(&path).unwrap();
    let at = blank.windows(11).position(|w| w == b"DATA       ");
    let at = at.expect("the directory entry");
    for (stored, file) in [
        (b"DATA       ", Some("DATA")),
        (b"A\x01B     TXT", Some("A_B.TXT")),
        (b"../EVIL TXT", None),
        (b"..\\EVIL TXT", None),
        (b"/EVIL   TXT", None),
        (b"C:EVIL  TXT", None),
    ] {
        let _ = std::fs::remove_dir_all(t.dir.join("deep"));
        let mut bytes = blank.clone();
        bytes[at..at + 11].copy_from_slice(stored);
        std::fs::write(&path, bytes).unwrap();
        let o = t.output(&["hd", "extract", "hd.img", "-d", "deep/out"]);
        assert_eq!(o.status.success(), file.is_some(), "{stored:?}");
        let mut found = files_below(&t.dir);
        found.retain(|f| f != "hd.img" && f != "data");
        let expected: Vec<_> = file.iter().map(|f| format!("deep/out/{f}")).collect();
        assert_eq!(found, expected, "{stored:?}");
    }
}
