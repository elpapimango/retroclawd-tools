//! Amstrad CPC `.cdt`, Atari 8-bit `.cas` and ZX81 `.p` / `.p81` tapes, through the program.

use rctape::tzx::{Block, Tape};
use std::path::PathBuf;
use std::process::{Command, Output};

fn rctape(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rctape"))
        .args(args)
        .output()
        .expect("runs rctape")
}

fn ok(args: &[&str]) -> String {
    let out = rctape(args);
    assert!(
        out.status.success(),
        "rctape {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

struct Temp(PathBuf);

impl Temp {
    fn new(tag: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("rctape-rec-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }
    fn write(&self, name: &str, bytes: &[u8]) -> String {
        std::fs::write(self.0.join(name), bytes).unwrap();
        self.path(name)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A turbo-speed block (`0x11`) whose data is `data`.
fn turbo(data: &[u8]) -> Block {
    let mut body = Vec::new();
    for word in [2168u16, 667, 735, 855, 1710, 8063] {
        body.extend_from_slice(&word.to_le_bytes());
    }
    body.push(8);
    body.extend_from_slice(&1000u16.to_le_bytes());
    body.extend_from_slice(&(data.len() as u32).to_le_bytes()[..3]);
    body.extend_from_slice(data);
    Block { id: 0x11, body }
}

fn cpc_header() -> Vec<u8> {
    let mut h = vec![0u8; 64];
    h[..5].copy_from_slice(b"HELLO");
    h[16] = 1; // block number
    h[17] = 1; // last block
    h[18] = 2; // binary
    h[19..21].copy_from_slice(&0x0100u16.to_le_bytes());
    h[21..23].copy_from_slice(&0x4000u16.to_le_bytes());
    h[23] = 0xFF; // first block
    h[24..26].copy_from_slice(&0x0100u16.to_le_bytes());
    h[26..28].copy_from_slice(&0x4000u16.to_le_bytes());
    let mut record = vec![0x2C];
    record.extend(h);
    record.extend_from_slice(&[0, 0]); // CRC, not checked
    record
}

#[test]
fn a_cdt_is_read_listed_and_written_back_byte_for_byte() {
    let t = Temp::new("cdt");
    let mut data = vec![0x16];
    data.extend(vec![0xAA; 258]);
    let tape = Tape {
        major: 1,
        minor: 20,
        blocks: vec![turbo(&cpc_header()), turbo(&data)],
    };
    let bytes = tape.to_bytes();
    let cdt = t.write("hello.cdt", &bytes);
    let list = ok(&["list", &cdt]);
    assert!(list.contains("CPC header \"HELLO\": binary, block 1 (last), 256 bytes at $4000"));
    assert!(list.contains("entry $4000"));
    assert!(list.contains("CPC data record, 1 chunk(s)"));
    let copy = t.path("copy.cdt");
    ok(&["convert", &cdt, &copy]);
    assert_eq!(std::fs::read(&copy).unwrap(), bytes);
    ok(&["validate", &cdt]);
}

/// One cassette record as the OS reads it. The checksum counts every byte of the record including the two `55`
/// sync bytes: the scenario cassette `atari800-boot.cas` has it that way and the emulator's OS boots it (2026-12-10;
/// the first version of `validate` left the sync bytes out and called that file damaged).
fn sio_record(control: u8, data: &[u8; 128]) -> Vec<u8> {
    let mut record = vec![0x55, 0x55, control];
    record.extend_from_slice(data);
    let sum = rctape::records::sio_checksum(&record);
    record.push(sum);
    record
}

#[test]
fn a_cassette_record_checksum_counts_the_sync_bytes() {
    // 55 + 55 + FC = 1A6, the carry added back: A7. Worked by hand, not by the function under test.
    assert_eq!(*sio_record(0xFC, &[0; 128]).last().unwrap(), 0xA7);
}

fn chunk(tag: &[u8; 4], aux: u16, data: &[u8]) -> Vec<u8> {
    let mut v = tag.to_vec();
    v.extend_from_slice(&(data.len() as u16).to_le_bytes());
    v.extend_from_slice(&aux.to_le_bytes());
    v.extend_from_slice(data);
    v
}

#[test]
fn an_atari_cas_lists_its_records_and_extracts_the_boot_data() {
    let t = Temp::new("cas");
    let mut first = [0u8; 128];
    first[..4].copy_from_slice(&[0, 1, 0, 7]);
    let second = [0x5A; 128];
    let mut cas = chunk(b"FUJI", 0, b"a test tape");
    cas.extend(chunk(b"baud", 600, &[]));
    cas.extend(chunk(b"data", 3000, &sio_record(0xFC, &first)));
    cas.extend(chunk(b"data", 100, &sio_record(0xFC, &second)));
    let path = t.write("boot.cas", &cas);
    let list = ok(&["list", &path]);
    assert!(list.contains("a test tape"));
    assert!(list.contains("600 baud"));
    assert_eq!(list.matches("full record (128 bytes)").count(), 2);
    ok(&["validate", &path]);
    let info = ok(&["info", &path]);
    assert!(info.contains("Atari 8-bit .cas"));
    assert!(info.contains("records:   4"));
    let dir = t.path("out");
    ok(&["extract", &path, "-d", &dir]);
    let boot = std::fs::read(t.0.join("out/boot.boot")).unwrap();
    assert_eq!(boot.len(), 256);
    assert_eq!(&boot[..4], &[0, 1, 0, 7]);
    assert!(boot[128..].iter().all(|&b| b == 0x5A));

    // a damaged checksum is reported and fails `validate`
    let mut bad = cas.clone();
    let last = bad.len() - 1;
    bad[last] ^= 0xFF;
    let bad = t.write("bad.cas", &bad);
    let out = rctape(&["validate", &bad]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("record 4: the checksum is wrong"));
}

/// A ZX81 program of one BASIC line: the sysvars of a saved program, up to `E_LINE`.
fn zx81_program() -> Vec<u8> {
    let mut data = vec![0u8; 0x407D - 0x4009];
    // D_FILE, VARS, E_LINE at 0x400C, 0x4010, 0x4014 (offsets 3, 7, 11)
    let line = [0x00, 0x0A, 0x03, 0x00, 0xEA, 0x76, 0x00]; // 10 REM
    let end = 0x407Du16 + line.len() as u16;
    data[3..5].copy_from_slice(&end.to_le_bytes());
    data[7..9].copy_from_slice(&(end + 25).to_le_bytes());
    data[11..13].copy_from_slice(&(end + 26).to_le_bytes());
    data.extend_from_slice(&line);
    data.extend(vec![0x76; 25]);
    data.push(0x80);
    data
}

#[test]
fn a_zx81_p_and_p81_list_validate_and_extract() {
    let t = Temp::new("zx81");
    let data = zx81_program();
    let p = t.write("demo.p", &data);
    let list = ok(&["list", &p]);
    assert!(list.contains("program"));
    assert!(list.contains("1 BASIC line(s) (10-10)"));
    ok(&["validate", &p]);
    ok(&["info", &p]);
    // the same program with a name header
    let named = rcsnap::zx81::write_p81("DEMO", &data).unwrap();
    let p81 = t.write("demo.p81", &named);
    assert!(ok(&["list", &p81]).contains("\"DEMO\""));
    let dir = t.path("out");
    ok(&["extract", &p81, "-d", &dir]);
    assert_eq!(std::fs::read(t.0.join("out/demo.p")).unwrap(), data);
    // an E_LINE that disagrees with the length is a problem
    let mut broken = data.clone();
    broken.pop();
    let broken = t.write("broken.p", &broken);
    assert!(!rctape(&["validate", &broken]).status.success());
}

#[test]
fn add_puts_a_program_on_a_cdt_as_cpc_records() {
    let t = Temp::new("cdt-add");
    let file = t.write("game code.bin", &[0x5A; 5000]);
    let cdt = t.path("new.cdt");
    ok(&["add", &cdt, &file, "--load", "0x4000", "--entry", "0x4003"]);
    let list = ok(&["list", &cdt]);
    assert!(
        list.contains(
            "CPC header \"GAME CODE\": binary, block 1, 2048 bytes at $4000, first block: 5000 bytes in all, entry $4003"
        ),
        "{list}"
    );
    assert!(list.contains("block 2, 2048 bytes at $4800"), "{list}");
    assert!(
        list.contains("block 3 (last), 904 bytes at $5000"),
        "{list}"
    );
    assert!(list.contains("8 chunk(s)"), "{list}");
    ok(&["validate", &cdt]);

    // a second file goes behind the first
    let basic = t.write("prog.bas", &[0, 0]);
    ok(&["add", &cdt, &basic, "--type", "basic"]);
    let list = ok(&["list", &cdt]);
    assert!(
        list.contains("CPC header \"PROG\": BASIC, block 1 (last), 2 bytes at $0170"),
        "{list}"
    );
    assert_eq!(list.lines().count(), 8, "{list}");
}

#[test]
fn an_amsdos_header_gives_the_cdt_its_addresses_and_is_left_off() {
    use dsk::cpm::header::{AMSDOS_BINARY, Amsdos, amsdos};
    let t = Temp::new("cdt-amsdos");
    let mut bytes = amsdos(&Amsdos {
        user: 0,
        name: *b"DEMO    BIN",
        kind: AMSDOS_BINARY,
        load: 0x8000,
        entry: 0x8010,
        length: 300,
    })
    .to_vec();
    bytes.extend([1; 384]); // whole CP/M records: longer than the 300 bytes the header names
    let file = t.write("demo.bin", &bytes);
    let cdt = t.path("demo.cdt");
    ok(&["add", &cdt, &file]);
    assert!(
        ok(&["list", &cdt])
            .contains("300 bytes at $8000, first block: 300 bytes in all, entry $8010")
    );
}

#[test]
fn options_of_the_other_machine_are_refused() {
    let t = Temp::new("cdt-options");
    let file = t.write("a.bin", &[1, 2, 3]);
    let (cdt, tzx) = (t.path("a.cdt"), t.path("a.tzx"));
    for args in [
        vec!["add", &cdt, &file, "--line", "10"],
        vec!["add", &cdt, &file, "--type", "data"],
        vec!["add", &cdt, &file, "--load", "0xFFFF"],
        vec!["add", &tzx, &file, "--entry", "0x8000"],
    ] {
        assert!(!rctape(&args).status.success(), "{args:?}");
    }
    assert!(!PathBuf::from(&cdt).exists() && !PathBuf::from(&tzx).exists());
}
