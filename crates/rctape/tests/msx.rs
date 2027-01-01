//! MSX `.cas` tapes: bytes laid out by hand from the cassette format, and back.
use rctape::msx::{Content, from_disk_file, parse, write};

const MARKER: [u8; 8] = [0x1F, 0xA6, 0xDE, 0xBA, 0xCC, 0x13, 0x7D, 0x74];

/// `10 PRINT"A"` as MSX BASIC keeps it at $8001.
const PROGRAM: &[u8] = &[
    0x0A, 0x80, 0x0A, 0x00, 0x91, b'"', b'A', b'"', 0x00, 0x00, 0x00,
];

#[test]
fn a_binary_is_laid_out_as_bload_reads_it() {
    let content = Content::Binary {
        load: 0xC000,
        entry: 0xC001,
        data: &[0x00, 0xC9, 0x55],
    };
    let tape = write("GAME", &content).unwrap();
    let want = [
        &MARKER[..],
        &[0xD0; 10],
        b"GAME  ",
        &MARKER,
        &[0x00, 0xC0, 0x02, 0xC0, 0x01, 0xC0, 0x00, 0xC9, 0x55],
        &[0; 7],
    ]
    .concat();
    assert_eq!(tape, want);
    let back = parse(&tape, "t").unwrap();
    assert!(back.problems.is_empty());
    assert_eq!(back.rows[1].description, "$C000-$C002, start $C001");
    let (name, file) = &back.files[0];
    assert_eq!(name, "game.bin");
    assert_eq!(from_disk_file(file), Ok(Some(content)));
}

#[test]
fn basic_loses_the_padding_and_text_gets_its_line_ends() {
    let mut tape = write("PROG", &Content::Basic(PROGRAM)).unwrap();
    tape.extend(write("LIST", &Content::Ascii(b"10 CLS\n20 END\r\n")).unwrap());
    tape.extend(write("LIST", &Content::Ascii(&[b'x'; 300])).unwrap());
    let back = parse(&tape, "t").unwrap();
    assert_eq!(back.rows.len(), 2 + 2 + 3);
    assert!(back.problems.is_empty(), "{:?}", back.problems);
    let names: Vec<&str> = back.files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["prog.bas", "list.txt", "list-2.txt"]);
    assert_eq!(back.files[0].1, [&[0xFF], PROGRAM].concat());
    assert_eq!(back.files[1].1, b"10 CLS\r\n20 END\r\n");
    assert_eq!(back.files[2].1, [b'x'; 300]);
}

#[test]
fn a_name_cannot_leave_the_folder_and_a_cut_tape_is_a_problem() {
    let binary = Content::Binary {
        load: 0x9000,
        entry: 0x9000,
        data: &[1; 100],
    };
    let tape = write("../a\\b", &binary).unwrap();
    assert_eq!(parse(&tape, "t").unwrap().files[0].0, "___a_b.bin");
    assert_eq!(parse(&tape[..64], "t").unwrap().problems.len(), 1);
    assert_eq!(parse(&tape[..24], "t").unwrap().problems.len(), 1);
    // a loader's own block comes out as it is
    let more = [&tape[..], &MARKER, &[7; 8]].concat();
    let back = parse(&more, "t").unwrap();
    assert_eq!(back.files[0], ("t-block3.dat".to_string(), vec![7; 8]));
}

#[test]
fn what_is_no_file_is_refused() {
    assert!(write("TOOLONG", &Content::Ascii(b"")).is_err());
    assert!(write("A", &Content::Basic(b"10 PRINT")).is_err());
    let past_the_end = Content::Binary {
        load: 0xFFFF,
        entry: 0,
        data: &[0; 2],
    };
    assert!(write("A", &past_the_end).is_err());
    assert!(from_disk_file(&[0xFE, 0, 0]).is_err());
    assert!(from_disk_file(&[0xFE, 0, 0xC0, 9, 0xC0, 0, 0xC0, 1]).is_err());
    assert_eq!(from_disk_file(b"10 CLS"), Ok(None));
}
