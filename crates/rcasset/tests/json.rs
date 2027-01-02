//! `--json`, read by `serde_json` and checked against the schema (see `rc-testkit`). Every command runs once.

use rc_testkit::{Tool, folder, json};

#[test]
fn every_conversion() {
    let t = Tool {
        name: "rcasset",
        exe: env!("CARGO_BIN_EXE_rcasset"),
        dir: folder("rcasset-all"),
    };
    t.check_every_command();
    let file = std::fs::File::create(t.dir.join("p.png")).unwrap();
    let mut enc = png::Encoder::new(file, 256, 192);
    enc.set_color(png::ColorType::Indexed);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_palette(vec![0, 0, 0, 255, 255, 255]);
    let mut w = enc.write_header().unwrap();
    w.write_image_data(&[1; 256 * 192]).unwrap();
    w.finish().unwrap();

    let r = t.result(&["tiles", "p.png", "-f", "nes", "-o", "p.chr"]);
    assert_eq!(
        r,
        json!({"width": 256, "height": 192, "colours": 2, "written": [{"path": "p.chr", "bytes": 32 * 24 * 16}]})
    );
    let r = t.result(&["palette", "p.png", "-f", "snes", "-o", "p.pal"]);
    assert_eq!(r["written"][0]["bytes"], 4);
    let r = t.result(&["spectrum", "p.png", "-o", "p.scr"]);
    assert_eq!(r["written"][0]["bytes"], 6912);
    assert_eq!(
        t.failure(&["spectrum", "p.png", "-o", "p.scr"], 1)[0]["code"],
        "RC-IO-E002"
    );
    assert_eq!(
        t.failure(&["spectrum", "no.png", "-o", "q.scr"], 1)[0]["code"],
        "RC-IO-E001"
    );
    assert_eq!(
        t.failure(&["spectrum", "p.scr", "-o", "q.scr"], 1)[0]["file"],
        "p.scr"
    );
}
