# Machine coverage audit, 2026-12-09

A record of the audit that produced `docs/coverage.md`: what was asked, how it was run, what changed in each
repository, what was checked, and what is still open. Keep it as the template for the next audit. The matrix itself
lives in `docs/coverage.md`; the one-line decisions live in `docs/decisions/`.

## 1. The task

Audit and close machine coverage across `retroclawd` (the emulator), `retroclawd-core` (shared crates) and
`retroclawd-tools` (the toolchain), including the planned rcc C compiler.

1. **Scope.** Every machine under `retroclawd/machines/*/` and the emulator families in `apps/retroclawd/Cargo.toml`.
   For each machine, read its manifests, `CLAUDE.md` and `docs/` to find its media: disk, tape, snapshot, cartridge,
   CD, ROM, executable.
2. **Matrix.** Check each tool against each machine's media: `rcb` template, `rcasm` and `rcdis` (CPU), `rcld`
   (layout target), `rcasset` (graphics), `rcdisk`, `rctape`, `rcsnap`, `rcrom` and `rcchd`, and `rcc`. rcc is planned
   and not built, so every rcc cell is *not started*; the ABI documents it needs are recorded under `docs/rcc/abi/`.
   Each cell is supported, missing, not started or not applicable, and cites the file that proves it.
3. **Close every missing non-rcc cell**: implement it, or record a one-line decision (decision, reason) in
   `docs/decisions/<machine>.md`. Starting gaps: rctape (CPC `.cdt`, ZX81, Atari `.cas`), rcdisk (Amiga `.adf`, Atari
   `.atr` filesystem), rcb templates (VIC-20, C128, ZX81), rcld targets (ZX81, VIC-20), the README's Amiga row,
   smoke-test cases for Atari, Amiga, Sega, SNK and NEC, and whether CPC+/GX4000 has a manifest. Record without
   building: NES, SNES and X68000 emulator machines, rcc backends.
4. **Update `.claude/skills/add-machine/SKILL.md`**: step 4 names every tool and requires its coverage to be checked
   with gaps recorded as decisions; step 9 adds a `docs/coverage.md` row.
5. **Rules.** No ROMs, firmware, tokens or secrets committed. No `cargo publish`. Semver unchanged unless a crate
   changes. Each stage passes before the next. Work on a branch in each repo; the first instruction was not to push.
6. **Verify** in each touched repo: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo fmt --all --check`.

Later instructions from the owner during the run: compile with at most cores minus two jobs and at low priority
(`-j 6`, `nice -n 19` on this 8-core box); at the end, write this report; then commit, push and open pull requests,
asking before any merge.

## 2. How it was run

Repositories are under `~/workspace/`. The task named `/home/claude/elpapimango/`, which does not exist.
`retroclawd` uses `master`; `retroclawd-core` and `retroclawd-tools` use `main`. Branch `coverage-audit` was created
in `retroclawd` and `retroclawd-tools`. `retroclawd-core` was not touched: no gap needed a change to a shared crate.

Work went in stages, each committed after its crate tests, clippy and fmt passed:

1. rctape: CPC `.cdt`, Atari `.cas`, ZX81 `.p`/`.p81`.
2. rcdisk: Amiga `.adf` and Atari ST `.msa`.
3. rcsnap: Atari `.car`.
4. rcld and rcb: VIC-20, C128 and ZX81 targets, templates, kits.
5. Docs, decisions, the matrix and its test, planned rcc ABI documents.
6. retroclawd: README, smoke test, add-machine skill, emulator-side decisions.

## 3. What was added, changed, removed

Nothing was removed. All changes are on the branches; see the commit list in section 6.

### retroclawd-tools

**rctape** (`crates/rctape`)
- Added `src/cpc.rs`: recognises and describes Amstrad CPC header and data records inside a `.cdt` (a TZX file). CRCs
  are not checked.
- Added `src/records.rs`: Atari 8-bit `.cas` (`FUJI`/`baud`/`data` chunks, SIO checksums validated, payloads
  concatenated into `<name>.boot`) and ZX81 `.p`/`.81`/`.p81` (system-variable facts, E_LINE check, extract to `.p`).
- `lib.rs`: new `Image::Records`; `open()` routes `.cas` and ZX81 files to it; CPC rows in `rows()`.
- `main.rs`: `list`, `info`, `validate` and `extract` handle records; `.cdt` accepted as an output and `split --to cdt`.
- Dependencies: `atari-media` and `rcsnap`.
- Tests: `tests/records.rs` (3 tests), one expected string in `tests/cli.rs` updated to `.tap, .tzx or .cdt`.
- Docs: `docs/rctape.md` format table, CLI `long_about`.

**rcdisk** (`crates/rcdisk`)
- Added `src/adf.rs`: Amiga OFS and FFS through the `rc-amiga` crate. Recursive list, extract, add (creates parent
  directories, refuses an existing name). `rm` and `rename` return errors because the format crate has neither.
  `create` accepts `adf`, `adf-ofs`, `adf-boot`.
- Added `src/msa.rs`: Atari ST `.msa` decode and encode (run-length tracks), wrapped around the `.st` disk.
- `lib.rs`: formats, sniffing, open, create and `convert` know `msa` and `adf`; `main.rs` listing output.
- Dependency: `amiga` (`rc-amiga`).
- Tests: `tests/amiga_msa.rs` (5 tests). Docs: `docs/rcdisk.md`.

**rcsnap** (`crates/rcsnap`)
- Atari 8-bit `.car`: `info`, raw `.bin`/`.rom` to `.car` (8K and 16K only), `.car` to raw, `extract`. Dependency
  `atari-media`. Test `tests/car.rs`. Docs: `docs/rcsnap.md`.

**rcld** (`crates/rcld`)
- `Machine` gained `Vic20`, `C128`, `Zx81`; `cpu_of` maps them to 6502, 6502 and Z80.
- `basic.rs`: `cbm_stub(base, entry)` (the C64 stub is now a call to it) and `zx81_number` (the hidden five-byte
  number form).
- `emit.rs`: VIC-20 `.prg`/`.d64` with the BASIC start chosen by `options.memory` (`unexpanded` `$1001`, `3k` `$0401`,
  `8k` or more `$1201`); C128 `.prg`/`.d64`/`.d71`/`.d81` at `$1C01`; ZX81 `.p`/`.p81` (code in `1 REM`, `RAND USR`
  line, collapsed display file, system variables, PAL or NTSC MARGIN). `c64_prg` and `c64_disk` now share
  `cbm_prg` and `cbm_disk`.
- `templates.rs` and `main.rs` help list the new targets. Tests: 6 added to `tests/build.rs`. Docs: `docs/rcld.md`.

**rcb** (`crates/rcb`)
- Templates and kits (`kits/vic20.inc`, `kits/c128.inc`, `kits/zx81.inc`) for the three machines;
  `default_extension`; `run_args` maps `.d71` to `--disk` and `.p`/`.p81` to `--snapshot`.
- `machines()` now maps `Vic20`, `C128`, `Zx81`, and `Amiga` to the emulator ids `vic20`, `c128`, `zx81`,
  `amiga-500`. The Amiga entry was `None` although the emulator has had an Amiga machine; this corrects a stale value.
- Tests: run-argument checks in `tests/projects.rs`. Docs: `docs/rcb.md`.

**Documentation and checks**
- `docs/coverage.md`: the matrix, 18 machine rows by 10 columns, every cell with a status and a cited file.
- `docs/decisions/`: 15 files, one line each (decision, reason) for every missing or not-applicable cell.
- `docs/rcc/abi/`: README plus planned ABI documents for 68000, HuC6280, 6502, 65C816 and Z80. All marked planned,
  not started, needing owner sign-off; they hold only what `docs/rcc-architecture-review.md` already proposes.
- `crates/rc-common/tests/coverage.rs`: fails if a matrix cell has no status, cites a file that does not exist, or a
  decision record lacks a decision and reason.
- `CLAUDE.md` module list updated. This report added.

### retroclawd

- `README.md`: Amiga row in the family table (with an honest status: Kickstart 1.3 boots to the insert-disk screen;
  no disk DMA, sound, keyboard or mouse), Amiga in the `home` feature list and the family lists, and `amiga-500`,
  `amiga-1200` in the machine id list.
- `tools/smoke_test.sh`: cases for `atari-800xl`, `atari-st`, `amiga-500`, `genesis`, `segacd`, `neogeo`,
  `pcengine-cd` (all `--firmware auto`); the default family list extended to atari, amiga, sega, snk and nec; a skip
  when a family's `roms` folder is absent; `|| true` on the ROM-path grep so a case with no explicit path cannot abort
  the script under `set -e`.
- `.claude/skills/add-machine/SKILL.md`: step 4 names every tool and requires coverage checks with gaps recorded as
  decisions; step 9 requires the `docs/coverage.md` row.
- `docs/decisions/coverage-audit.md`: CPC+/GX4000 are covered by `cpc-family` with no manifest; no NES, SNES or X68000
  machines; rcc not started; smoke hashes not recorded.

### retroclawd-core

No change.

## 4. Matrix summary

Full matrix and citations: `docs/coverage.md`. Closed by implementation: CPC `.cdt`, Atari `.cas`, ZX81 tape and
snapshot reading in rctape, Amiga `.adf` and Atari ST `.msa` in rcdisk, Atari `.car` in rcsnap, rcld targets and rcb
templates for VIC-20, C128 and ZX81. Closed by decision: Atari `.atr` filesystem, ADF `rm`/`rename`/`.adz`, rcasset
for every machine except Spectrum, NES, SNES, Genesis and PC Engine, C128 and VIC-20 cartridges, ST `.stc`, `.cdt` CRC
checking and rcld `.cdt`/`.cpr` output, rcrom for NES, SNES, X68000 and Neo Geo, X68000 floppy format. Not started:
every rcc cell.

## 5. Verification

retroclawd-tools, run on the full workspace after the last change: `cargo test --workspace` passed,
`cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --all --check` clean.

retroclawd: no Rust file changed. `cargo fmt --all --check` is clean. `cargo test --workspace` stopped at
`atari-st-family` with five failing tests (`unsupported machine-create option "io_trace_file" for atari-st`,
`diag_file`, and the profile and watch-option tests). These are in code this work did not touch and look like tests
that need the crate's `debug` feature, but that was not confirmed, and the crates after it were not run. `cargo clippy --workspace --all-targets -- -D warnings` fails
in the `amiga` crate (`machines/amiga/crates/machines/amiga/src/bus.rs:525` and `:595`, "parameter is only used in
recursion" for `fc`), also code this work did not touch. Neither failure was fixed here: they belong to the Amiga and
Atari ST work and are outside this audit's scope.

## 6. Commits (branch `coverage-audit`)

retroclawd-tools: rctape records; rcdisk ADF and MSA; rcsnap `.car`; rcld and rcb VIC-20, C128, ZX81; docs, decisions,
ABI documents, matrix and test; this report.
retroclawd: README, smoke test, add-machine skill and decisions.
Commits are authored `Claude Code <noreply@anthropic.com>` with a `Co-Authored-By` line; no global git config changed.

## 7. What remains, and why

- **Nothing new has run in the emulator.** No ROMs or firmware exist on the machine used. New formats are checked by
  round trips and by reading images back with the other tools. The CPC record header layout, the MSA run rule, the
  ZX81 system-variable values, the VIC-20 and C128 BASIC start addresses and the three hardware kits were written
  from recalled public documentation and are marked so in the module docs. Boot an image of each in the emulator
  before relying on it.
- **Smoke-test hashes are not recorded** for the new cases. A hash needs a real boot. Run
  `tools/smoke_test.sh --update` where the ROMs are; until then those cases report `NEW`. The cycle counts are starting
  values. PC Engine has no case because HuCards need a game dump.
- **No version bump.** Crates changed, but the workspace shares one version and releases are separate "Release x"
  commits. Bumping is left to the owner. Nothing was published.
- **rcc is not started.** ABI documents need owner sign-off (`docs/rcc-architecture-review.md`, Part 19).
- **Deferred by decision**, each in `docs/decisions/`: rcasset bitmap modes, Atari DOS filesystem, ADF delete and
  rename (needs `retroclawd-core`), `.cdt` CRC checks and rcld `.cdt` output.
- **Emulator machines** for NES, SNES and X68000, and manifests for CPC+/GX4000, are not built.

## 8. Rerunning an audit

1. Enumerate machines from `retroclawd/machines/*/*.manifest.toml` and the families in `apps/retroclawd/Cargo.toml`;
   check `cpc-family`-style families for ids with no manifest.
2. For each, list media from manifests, `CLAUDE.md`, `docs/` and the emulator's media dialogs
   (`dialogs.rs`, `family_bridge.rs`).
3. Update or add the row in `docs/coverage.md` per tool; run `cargo test -p rc-common --test coverage`.
4. For each missing cell, implement or add one decision line with a reason.
5. Check `rcb::machines()` ids against the emulator's machine ids.
6. Run the three verification commands in each touched repo, with `-j` set to cores minus two and `nice -n 19`.
7. Do not record hashes or claim emulator validation without a real run.
