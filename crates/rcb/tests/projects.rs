//! `rcb new` then `rcb build` for every machine's template, and the project file's rules.

use rcb::{Project, templates};
use std::path::PathBuf;
use std::process::Command;

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rcb-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn rcb(args: &[&str], dir: &std::path::Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_rcb"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

#[test]
fn every_template_builds_as_it_is() {
    let d = temp("all");
    for t in templates::ALL {
        let name = format!("p-{}", t.machine);
        let out = rcb(&["new", &name, "--machine", t.machine], &d);
        assert!(
            out.status.success(),
            "{}: {}",
            t.machine,
            String::from_utf8_lossy(&out.stderr)
        );
        if t.machine == "pcengine-cd" {
            // the one project that needs a file of the user's: a System Card ROM, here one in form only
            let out = rcb(&["build", "-C", &name], &d);
            let e = String::from_utf8_lossy(&out.stderr).to_string();
            assert!(!out.status.success() && e.contains("syscard3.pce"), "{e}");
            let mut card = vec![0x41u8; 0x4000 + 1311];
            card[0x4000..0x4002].copy_from_slice(&[0x82, 0xB1]);
            let text = b"PC Engine CD-ROM SYSTEM";
            card[0x4000 + 1237..][..text.len()].copy_from_slice(text);
            std::fs::write(d.join(&name).join("syscard3.pce"), card).unwrap();
        }
        let out = rcb(&["build", "-C", &name], &d);
        assert!(
            out.status.success(),
            "{}: {}",
            t.machine,
            String::from_utf8_lossy(&out.stderr)
        );
        let p = Project::load(&d.join(&name)).unwrap();
        assert!(p.output.exists(), "{}", t.machine);
        assert!(p.map_path().exists());
        let len = std::fs::metadata(&p.output).unwrap().len();
        assert!(len > 0, "{}", t.machine);
        // check writes nothing new, clean removes the folder
        assert!(rcb(&["check", "-C", &name], &d).status.success());
        assert!(rcb(&["clean", "-C", &name], &d).status.success());
        assert!(!d.join(&name).join("build").exists());
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn every_machine_that_targets_lists_has_a_template() {
    for (m, _) in rcb::machines() {
        let name = m.name();
        assert!(
            templates::ALL.iter().any(|t| t.machine == name),
            "`rcb targets` lists {name}, `rcb new` has no template for it"
        );
    }
}

#[test]
fn targets_lists_home_computers_first_then_consoles() {
    let d = temp("targets");
    let out = rcb(&["targets"], &d);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let home = text
        .find("home computers:")
        .expect("a home computers heading");
    let consoles = text.find("consoles:").expect("a consoles heading");
    assert!(home < consoles);
    let position = |name: &str| {
        text.find(&format!("  {name} "))
            .unwrap_or_else(|| panic!("{name} missing:\n{text}"))
    };
    for name in ["c64", "amiga", "x68000"] {
        assert!(position(name) < consoles, "{name} is a home computer");
    }
    for name in ["genesis", "neogeo", "nes", "snes", "pcengine"] {
        assert!(position(name) > consoles, "{name} is a console");
    }
    // every machine appears once
    let machines = rcb::machines().len();
    assert_eq!(
        text.lines().filter(|l| l.starts_with("  ")).count(),
        machines
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn new_refuses_what_exists_and_unknown_machines() {
    let d = temp("new");
    assert!(rcb(&["new", "a", "--machine", "nes"], &d).status.success());
    let out = rcb(&["new", "a", "--machine", "nes"], &d);
    assert!(!out.status.success() && String::from_utf8_lossy(&out.stderr).contains("exists"));
    let out = rcb(&["new", "b", "--machine", "vic20x"], &d);
    assert!(!out.status.success() && String::from_utf8_lossy(&out.stderr).contains("no template"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_project_table_expands_globs_and_the_default_output() {
    let d = temp("glob");
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::write(d.join("src/a.asm"), "nop\n").unwrap();
    std::fs::write(d.join("src/b.asm"), "nop\n").unwrap();
    std::fs::write(d.join("src/c.txt"), "x\n").unwrap();
    let p = Project::parse(
        &d,
        "[project]\nname = \"demo\"\nsources = [\"src/*.asm\"]\nseparate = true\nmachine = \"c64\"\n",
    );
    // `machine` belongs outside [project]: the keys after the table header are the table's
    assert!(p.is_err());
    let p = Project::parse(
        &d,
        "machine = \"c64\"\n[project]\nname = \"demo\"\nsources = [\"src/*.asm\"]\nseparate = true\n",
    );
    // (the toml above puts machine first: top-level; project table last)
    let p = p.unwrap();
    assert_eq!(p.output, d.join("build").join("demo.prg"));
    let inputs = &p.layout.input;
    assert_eq!(inputs.len(), 1);
    assert_eq!(
        inputs[0].src.as_ref().unwrap().list(),
        ["src/a.asm", "src/b.asm"]
    );
    let e = Project::parse(
        &d,
        "machine = \"c64\"\n[project]\nsources = [\"nothing/*.asm\"]\n",
    )
    .err()
    .unwrap();
    assert!(e.contains("nothing"), "{e}");
    let e = Project::parse(&d, "machine = \"c64\"\n[project]\nbogus = 1\n")
        .err()
        .unwrap();
    assert!(e.contains("bogus"), "{e}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn run_arguments_come_from_the_table_or_the_machine() {
    let d = temp("run");
    let p = Project::parse(&d, "machine = \"pcengine\"\n[project]\nname = \"x\"\n").unwrap();
    let a = p.run_args(false).unwrap();
    assert_eq!(a[0], "pcengine");
    assert_eq!(a[1], "--rom");
    let a = p.run_args(true).unwrap();
    assert!(a.contains(&"--symbols".to_string()));
    for (machine, id, flag) in [
        ("zx81", "zx81", "--snapshot"),
        ("vic20", "vic20", "--program"),
        ("c128", "c128", "--program"),
        ("nes", "nintendo-nes", "--rom"),
        ("snes", "nintendo-snes", "--rom"),
    ] {
        let p = Project::parse(
            &d,
            &format!("machine = \"{machine}\"\n[project]\nname = \"x\"\n"),
        )
        .unwrap();
        let a = p.run_args(false).unwrap();
        assert_eq!((a[0].as_str(), a[1].as_str()), (id, flag), "{machine}");
    }
    // The C64 and C128 jump to the load address of a bare --program, which is the BASIC SYS line; --run makes the
    // machine start the program the way BASIC does (checked in the emulator 2026-12-10: the border turns red).
    for machine in ["c64", "c128", "vic20"] {
        let p = Project::parse(
            &d,
            &format!("machine = \"{machine}\"\n[project]\nname = \"x\"\n"),
        )
        .unwrap();
        let a = p.run_args(false).unwrap();
        assert!(a.contains(&"--run".to_string()), "{machine}: {a:?}");
    }
    let p = Project::parse(&d, "machine = \"x68000\"\n[project]\nname = \"x\"\n").unwrap();
    let error = p.run_args(false).unwrap_err();
    assert!(error.contains("loaded by Human68k"), "{error}");
    let p = Project::parse(
        &d,
        "machine = \"x68000\"\n[project]\nname = \"x\"\noutput = \"build/x.xdf\"\n",
    )
    .unwrap();
    assert_eq!(p.run_args(false).unwrap()[..2], ["sharp-x68000", "--disk"]);
    let p = Project::parse(
        &d,
        "machine = \"snes\"\n[project]\nname = \"x\"\n[run]\nargs = [\"snes\", \"{output}\"]\n",
    )
    .unwrap();
    let a = p.run_args(false).unwrap();
    assert_eq!(a[0], "snes");
    assert!(a[1].ends_with("x.sfc"), "{a:?}");
    let _ = std::fs::remove_dir_all(&d);
}

/// Every project under `examples/` builds (so the examples cannot rot).
#[test]
fn the_examples_build() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut built = 0;
    for entry in std::fs::read_dir(&root).unwrap().flatten() {
        let dir = entry.path();
        if !dir.join("rcb.toml").exists() {
            continue;
        }
        let p = Project::load(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        // build in memory: the folders stay clean
        let b = p
            .build()
            .unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        assert!(!b.bytes.is_empty(), "{}", dir.display());
        built += 1;
    }
    assert!(built >= 12, "{built} examples");
}

#[test]
fn kits_are_listed_printed_and_written_into_new_projects() {
    let d = temp("kits");
    let out = rcb(&["kits"], &d);
    let list = String::from_utf8_lossy(&out.stdout).to_string();
    for t in templates::ALL {
        assert!(list.contains(t.machine), "{} has no kit: {list}", t.machine);
        let out = rcb(&["kit", t.machine], &d);
        assert!(out.status.success());
        assert!(!out.stdout.is_empty(), "{}", t.machine);
    }
    assert!(String::from_utf8_lossy(&rcb(&["kit", "c64"], &d).stdout).contains("BORDER"));
    assert!(!rcb(&["kit", "zx99"], &d).status.success());
    assert!(rcb(&["new", "p", "--machine", "c64"], &d).status.success());
    let kit = std::fs::read_to_string(d.join("p/src/kit.inc")).unwrap();
    assert!(kit.contains("SID_VOLUME"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_program_can_use_the_kit_names() {
    let d = temp("usekit");
    assert!(rcb(&["new", "p", "--machine", "c64"], &d).status.success());
    std::fs::write(
        d.join("p/src/main.asm"),
        ".include \"src/kit.inc\"\n* = $080D\nstart:  lda #RED\n        sta BORDER\n        lda #JOY_FIRE\n        jmp start\n",
    )
    .unwrap();
    let out = rcb(&["build", "-C", "p"], &d);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let prg = std::fs::read(d.join("p/build/p.prg")).unwrap();
    // load address, the SYS stub, then lda #2 / sta $d020
    assert!(
        prg.windows(5).any(|w| w == [0xA9, 0x02, 0x8D, 0x20, 0xD0]),
        "{prg:02X?}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_flat_68000_machines_get_debug_information_at_their_run_addresses() {
    let d = temp("dbg68k");
    for (machine, want) in [
        ("genesis", vec!["0x200"]),
        ("neogeo", vec!["0x0 "]),
        ("segacd", vec!["0xFF0584", "0x6000"]),
        ("sega32x", vec!["0x880800", "0x6000200"]),
    ] {
        let name = format!("p-{machine}");
        assert!(
            rcb(&["new", &name, "--machine", machine], &d)
                .status
                .success()
        );
        assert!(rcb(&["build", "-C", &name], &d).status.success());
        let text = std::fs::read_to_string(d.join(format!("{name}/build/{name}.rcdbg"))).unwrap();
        let info = rc_common::dbg::DebugInfo::parse(&text).unwrap();
        assert!(!info.lines.is_empty(), "{machine}: {text}");
        assert!(
            info.files.iter().all(|f| !f.contains('\\')),
            "{machine}: {text}"
        );
        for w in want {
            assert!(text.contains(w), "{machine} wants {w}: {text}");
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_loaded_68000_programs_get_offsets_and_an_anchor() {
    let d = temp("dbgrel");
    // the Atari ST, the Amiga and the X68000 load a program where the system puts it: offsets from the text, and how
    // the debugger finds it
    for (machine, method) in [
        ("atari-st", "gemdos"),
        ("amiga", "scan"),
        ("x68000", "scan"),
    ] {
        let name = format!("p-{machine}");
        assert!(
            rcb(&["new", &name, "--machine", machine], &d)
                .status
                .success()
        );
        let out = rcb(&["build", "-C", &name], &d);
        assert!(
            out.status.success(),
            "{machine}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = std::fs::read_to_string(d.join(format!("{name}/build/{name}.rcdbg")))
            .unwrap_or_else(|e| panic!("{machine}: {e}"));
        let info = rc_common::dbg::DebugInfo::parse(&text).unwrap();
        assert_eq!(
            info.base.as_deref(),
            Some(&*format!("text {method}")),
            "{text}"
        );
        let anchor = info.anchor.clone().unwrap();
        assert!(!anchor.is_empty() && anchor.len() <= 64, "{anchor}");
        assert!(!info.lines.is_empty(), "{machine}: {text}");
        // the first line of code is at offset 0
        assert_eq!(info.lines.iter().map(|l| l.2).min(), Some(0), "{text}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_anchor_masks_the_relocated_longs() {
    let d = temp("anchor");
    assert!(
        rcb(&["new", "p", "--machine", "atari-st"], &d)
            .status
            .success()
    );
    // lea msg,a0 has a relocated long at offset 2; moveq #0,d0 is plain
    std::fs::write(
        d.join("p/src/main.s"),
        "        .text\nstart:  lea     msg,a0\n        moveq   #0,d0\n        rts\nmsg:    dc.b    \"x\",0\n",
    )
    .unwrap();
    let out = rcb(&["build", "-C", "p"], &d);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = std::fs::read_to_string(d.join("p/build/p.rcdbg")).unwrap();
    let info = rc_common::dbg::DebugInfo::parse(&text).unwrap();
    // 41F9 = lea (abs).l,a0, then the 4 relocated bytes, 7000 = moveq #0,d0, 4E75 = rts
    assert!(
        info.anchor.unwrap().starts_with("41F9????????70004E75"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_build_writes_debug_information_and_rcb_debug_hands_it_to_the_emulator() {
    let d = temp("dbg");
    assert!(rcb(&["new", "p", "--machine", "c64"], &d).status.success());
    assert!(rcb(&["build", "-C", "p"], &d).status.success());
    let text = std::fs::read_to_string(d.join("p/build/p.rcdbg")).unwrap();
    assert!(text.starts_with("rcdbg 1"), "{text}");
    assert!(text.contains("main.asm"), "{text}");
    assert!(text.contains("sym start"), "{text}");
    let p = Project::load(&d.join("p")).unwrap();
    let args = p.run_args(true).unwrap();
    assert!(args.iter().any(|a| a == "--source-info"), "{args:?}");
    assert!(
        !p.run_args(false)
            .unwrap()
            .iter()
            .any(|a| a == "--source-info")
    );
    let _ = std::fs::remove_dir_all(&d);
}
