//! Atari 8-bit `.car` cartridges through the program. The header (`CART`, a big-endian type and byte-sum checksum,
//! four reserved bytes) is the Atari800 `cart.txt` layout the format crate implements; the check here is that the
//! bytes made are read back by the format crate's own parser and that the ROM survives.

use std::process::{Command, Output};

fn rcsnap(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rcsnap"))
        .args(args)
        .output()
        .expect("runs rcsnap")
}

fn ok(args: &[&str]) -> String {
    let out = rcsnap(args);
    assert!(
        out.status.success(),
        "rcsnap {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn a_raw_8k_rom_becomes_a_car_and_back() {
    let dir = std::env::temp_dir().join(format!("rcsnap-car-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let p = |n: &str| dir.join(n).to_string_lossy().into_owned();
    let rom: Vec<u8> = (0..8192).map(|i| (i * 13 % 251) as u8).collect();
    std::fs::write(p("game.bin"), &rom).unwrap();
    ok(&["convert", &p("game.bin"), &p("game.car")]);
    let car = std::fs::read(p("game.car")).unwrap();
    assert_eq!(&car[..4], b"CART");
    assert_eq!(
        u32::from_be_bytes(car[4..8].try_into().unwrap()),
        1,
        "standard 8K"
    );
    let sum: u32 = rom.iter().map(|&b| u32::from(b)).sum();
    assert_eq!(u32::from_be_bytes(car[8..12].try_into().unwrap()), sum);
    assert_eq!(
        atari_media::Cartridge::parse_car(&car).unwrap().rom(),
        &rom[..]
    );
    let info = ok(&["info", &p("game.car")]);
    assert!(
        info.contains("Atari .car") && info.contains("8192"),
        "{info}"
    );
    ok(&["convert", &p("game.car"), &p("back.bin")]);
    assert_eq!(std::fs::read(p("back.bin")).unwrap(), rom);
    ok(&["extract", &p("game.car"), "-d", &p("out")]);
    assert_eq!(std::fs::read(p("out/cartridge.bin")).unwrap(), rom);
    // a banked size has no guessable mapper
    std::fs::write(p("big.bin"), vec![0u8; 32768]).unwrap();
    assert!(
        !rcsnap(&["convert", &p("big.bin"), &p("big.car")])
            .status
            .success()
    );
    let _ = std::fs::remove_dir_all(&dir);
}
