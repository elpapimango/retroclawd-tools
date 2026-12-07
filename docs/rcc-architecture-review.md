# rcc architecture review (Phase 2)

Date: 2026-12-07. Status: architecture review only. No source changed, nothing built or run, no crates created.

Baseline: `docs/rcc-investigation.md` (Phase 1, commit eda673f). Repositories read this session:

| Repository | Checkout | HEAD |
|---|---|---|
| retroclawd-tools | `C:\Users\mholmert\Workspace\retroclawd-tools` | eda673f |
| retroclawd-core | `C:\Users\mholmert\Workspace\retroclawd-core` | a5cec2c |
| retroclawd (emulator) | `C:\Users\mholmert\Workspace\retroclawd` | 9ad54bc |

GitHub state was read with `gh pr list` (read-only).

Labels: **VERIFIED** = read in the cited file this session. **INFERRED** = follows from verified facts. **PROPOSED** = a design recommendation. **UNKNOWN** = not established. Statements marked `[domain]` are hardware facts from general knowledge, not from a repository; check them against vendor documentation before relying on them.

Citations: `tools:` = retroclawd-tools, `core:` = retroclawd-core, `emu:` = retroclawd.

---

## Summary

1. **The tools are further along than Phase 1 said.** Phase 1 contains five material errors (Part 2). The most important: the emulator has a PC Engine machine, it has source-level debugging, and `rcdd` exists.
2. **rcld already packages all five mandatory consoles.** NES, SNES, PC Engine (with CD), Genesis and Neo Geo each have a packager module, and each is tested. What is missing for the console goal is the C front end, the IR, four code generators with their ABIs, and the runtime. Packaging, linking and most of the debugging plumbing already exist.
3. **The real gaps are narrower than Phase 1 claimed:**
   - No NES or SNES machine in the emulator. The emulator has PC Engine, Genesis, Sega CD, Neo Geo, Atari ST, Amiga, C64, Atari 800, Spectrum and CPC.
   - The symbol table is 16-bit (`core:crates/machine/src/symbols.rs`). A `--symbols` entry above `$FFFF` stops the emulator at start-up. Genesis and Neo Geo RAM labels live above `$FFFF`.
   - The object expression set has no bank-byte operator, so banked and 65C816 far relocations are not expressible.
   - The HuC6280 core has no external validation. It has no `tests/` directory.
   - 65C816 object-mode output has no tests.
4. **Recommendation:** C is compiled to rcasm native text (not directly to objects). One machine-independent typed IR with per-target legalization. First backend: 68000 (Genesis and Neo Geo together). Then HuC6280 (PC Engine), then 6502 (NES), then 65C816 (SNES). ABIs are proposed per CPU and need owner sign-off before any backend locks them in.
5. **Six decisions need the owner** (last section): lift the "no C compiler" non-goal; backend order; C dialect and `int` width; text-first output; three cross-repository changes; object-format policy and ABI sign-off.

---

## PART 1: Verified architectural findings

| ID | Finding | Class | Evidence |
|---|---|---|---|
| F-01 | Twelve workspace members; edition 2024; version 0.6.4 | VERIFIED | `tools:Cargo.toml:3`, `:5-8` |
| F-02 | rcasm `Cpu` enum has Mos6502, Z80, Huc6280, W65816, Spc700. **No 68000 variant.** 68000 uses its own API. | VERIFIED | `tools:crates/rcasm/src/cpu.rs:17-23`; `tools:crates/rcasm/src/m68k.rs:2249, 2259, 2381, 2391` |
| F-03 | rcasm names: `assemble` (flat, `Assembly`) and `assemble_object` (`rc_common::obj::Object`). Object mode is a flag of the same pass pipeline. | VERIFIED | `tools:crates/rcasm/src/asm.rs:218-234` |
| F-04 | `Files` trait for in-memory sources; `DiskFiles` default | VERIFIED | `tools:crates/rcasm/src/asm.rs:23-27` |
| F-05 | `.org` is an error in object mode; the linker places sections | VERIFIED | `tools:crates/rcasm/src/asm.rs:916-917` |
| F-06 | rcasm has no `.file` or `.line` directive | VERIFIED | Directive list in `tools:crates/rcasm/src/asm.rs:378-420` has no such entry |
| F-07 | `.dbyt` arm calls `eval_data` and `emit` but never `object_data`, so a label operand gets no relocation in object mode. `.byte` does call `object_data`. | VERIFIED | `.byte` path `tools:crates/rcasm/src/asm.rs:1229-1233`; `.dbyt` arm `:1254-1272` (Phase 1 cited 1255-1273; off by one) |
| F-08 | RCO1 readers reject unknown section, symbol and relocation flag bits | VERIFIED | `tools:crates/rc-common/src/obj.rs:382`, `:417`, `:467` |
| F-09 | RCO1 `cpu` is a free string; the linker compares strings for equality | VERIFIED | `tools:crates/rc-common/src/obj.rs:133-135`; `tools:crates/rcld/src/link.rs:260` |
| F-10 | Object relocation expression: `Num`, `Sym`, `Pc`, `Unary(u8, _)`, `Binary(u8, _, _)`, depth limit 64 | VERIFIED | `tools:crates/rc-common/src/obj.rs:68-77` |
| F-11 | Assembler unary operators are `-`, `+`, `~`, `!`, `<` (low byte), `>` (high byte). **No bank-byte operator.** | VERIFIED | `tools:crates/rcasm/src/expr.rs:94-106` |
| F-12 | `rc_common::dbg::DebugInfo`: `rcdbg 1` text format with `file`, `line`, `sym`, `base`, `anchor`. Reader rejects unknown records. | VERIFIED | `tools:crates/rc-common/src/dbg.rs:45, 81-134, 144, 152` |
| F-13 | rcld has per-console modules: `nes.rs`, `snes.rs`, `pcengine.rs`, `pcengine_cd.rs`, `genesis.rs`, `neogeo.rs`, `segacd.rs`, `atari.rs`, `amiga.rs`, `x68000.rs`, `human68k.rs`, `xex.rs`, `basic.rs`, plus `m68klink.rs` for 68000 object linking | VERIFIED | `tools:crates/rcld/src/` listing; module headers |
| F-14 | rcld `Machine` enum (C64, Atari, Spectrum, Cpc, AtariSt, PcEngine, Nes, Snes, Amiga, X68000, Genesis, NeoGeo, SegaCd, PcEngineCd, Generic) with serde names | VERIFIED | `tools:crates/rcld/src/layout.rs:35-67` |
| F-15 | CPU dispatch is a `match` in `cpu_of`; output extensions in `can_make`; both are closed | VERIFIED | `tools:crates/rcld/src/lib.rs:110-135`; `tools:crates/rcld/src/emit.rs:436-454` |
| F-16 | 68000 model selection: `m68k_model` refuses non-68000 CPUs for Genesis, Neo Geo and Sega CD | VERIFIED | `tools:crates/rcld/src/lib.rs:137-155` |
| F-17 | rcb machine map: 14 entries; PcEngine maps to `pcengine`, PcEngineCd to `pcengine-cd`, Genesis, NeoGeo, SegaCd to their ids; Nes, Snes, Amiga, X68000 map to `None` | VERIFIED | `tools:crates/rcb/src/lib.rs:56-73` |
| F-18 | rcb `run` builds the argument list from the machine id and the output extension; `None` gives an error that names the machine | VERIFIED | `tools:crates/rcb/src/lib.rs:233-251` |
| F-19 | `rcb debug` passes `--symbols` and, if `.rcdbg` exists, `--source-info` to the emulator | VERIFIED | `tools:crates/rcb/src/lib.rs:258-272` |
| F-20 | `rcb build` writes `.rcdbg` next to the output; `write_file(..., true)` always forces | VERIFIED | `tools:crates/rcb/src/main.rs:71-79` |
| F-21 | `rcb build --force` is ignored: `let _ = force;` | VERIFIED | `tools:crates/rcb/src/main.rs:79` |
| F-22 | `write_file` refuses to overwrite unless `force` is true | VERIFIED | `tools:crates/rc-common/src/lib.rs:111-114` |
| F-23 | rcb `project` keys: `name`, `sources`, `separate`, `output`. `sources` is a glob list; `*` only in the last path component | VERIFIED | `tools:crates/rcb/src/lib.rs:76, 146-171` |
| F-24 | rcb subcommands: New, Build, Run, Debug, Clean, Check, Targets, Kits, Kit | VERIFIED | `tools:crates/rcb/src/main.rs:27-50` |
| F-25 | rcld has a `template` subcommand that prints starting layouts per machine | VERIFIED | `tools:crates/rcld/src/templates.rs:1-4` |
| F-26 | The `rcb` design spec lists "No C compiler (decided: assembly only)" as a non-goal, and says the object and project formats "must not prevent adding a compiler front end later" | VERIFIED | `tools:docs/superpowers/specs/2026-11-23-rcb-toolchain-design.md:36` |
| F-27 | Emulator has PC Engine machines: `pcengine` and `pcengine-cd` | VERIFIED | `emu:machines/nec/crates/families/pcengine-family/src/lib.rs:19, 21`; `emu:machines/nec/crates/machines/pcengine/` |
| F-28 | Emulator has Genesis, Sega CD (`machines/sega`), Neo Geo (`machines/snk`), Atari ST (`machines/atari`), Amiga 500 and 1200 (`machines/amiga`), C64, Atari 800XL (`atari-800xl`), Spectrum, CPC | VERIFIED | `emu:machines/*/crates/machines/*/` listing; `emu:machines/snk/neogeo.manifest.toml:1` |
| F-29 | Emulator has **no NES or SNES machine**. No NES or SNES machine directory or manifest exists under `machines/`. A broad grep for `ines`/`sfc` matched unrelated words and was not used as evidence. | VERIFIED | `emu:machines/` listing; grep of `apps`, `shared`, `machines` |
| F-30 | Emulator has **no X68000 machine** | VERIFIED | `emu:machines/` listing |
| F-31 | Emulator source-level debugging: `.rcdbg` reader, `line_at`, `address_of`, relocated programs (GEMDOS basepage or anchor), 32-bit addresses | VERIFIED | `emu:apps/retroclawd/src/debug_source.rs:1-30, 86-146, 291` |
| F-32 | Emulator flags `--source-info FILE`, `--source-base ADDR` | VERIFIED | `emu:apps/retroclawd/src/lib.rs:365-372` |
| F-33 | Emulator routes: `POST /api/breakpoint/source`; step-line in the debugger API and in zrcp | VERIFIED | `emu:apps/retroclawd/src/debuggers/ui.rs:467`; `emu:apps/retroclawd/src/debuggers/zrcp.rs`, `api.rs` |
| F-34 | Emulator binaries: `rcd`, `rcdd`, `rcda`, `rcdc`, `rcdh` | VERIFIED | `emu:apps/retroclawd/Cargo.toml:90-110` |
| F-35 | Emulator `--show-overlay` (overlay panels) has the alias `debug-info`, which collides with the spec's `rcdd --debug-info FILE` | VERIFIED | `emu:apps/retroclawd/src/lib.rs:648-660` |
| F-36 | Emulator `--symbols` loads through `SymbolTable::parse`; a parse error exits with failure | VERIFIED | `emu:apps/retroclawd/src/lib.rs:2462-2466`; `emu:apps/retroclawd/src/debug_symbols.rs:14-25` |
| F-37 | `machine::SymbolTable` keys on `u16` (`BTreeMap<u16, String>`). Parsing rejects any address that does not fit in 16 bits. | VERIFIED | `core:crates/machine/src/symbols.rs:15-17`; `:287-293` (the message "does not fit in 16 bits") |
| F-38 | rcasm writes 68000 symbol values as six hex digits (`${:06X}`), so values above `$FFFF` reach the file | VERIFIED | `tools:crates/rcasm/src/m68k.rs:2569-2575` |
| F-39 | `machine::Bus` (8-bit machines) uses `u16` addresses | VERIFIED | `core:crates/machine/src/bus.rs:4-6` |
| F-40 | The 68000 bus uses `u32` addresses plus size and function code | VERIFIED | `core:crates/mc68000/src/bus.rs:54` |
| F-41 | The 65C816 bus uses `u32`. The core's registers are 16-bit `a`, `x`, `y`, `s`, `d`, with `db`, `pb` and the emulation flag `e` | VERIFIED | `core:crates/w65c816/src/cpu.rs:18-41` |
| F-42 | HuC6280 core: `mpr: [u8; 8]`; logical-to-physical translation `mpr[logical>>13] << 13 | logical & 0x1FFF` | VERIFIED | `core:crates/huc6280/src/cpu.rs:35, 81` |
| F-43 | HuC6280 zero-page base is `$2000`; stack base is `$2100` | VERIFIED | `core:crates/huc6280/src/cpu.rs:50-51` |
| F-44 | HuC6280 instructions handled by the core: TAM/TMA (`cpu.rs:874-883`); the disassembler lists TII, TIA, TAI, TDD, TIN, CSL, CSH, BSR, RMB, SMB, BBR, BBS, SET, SXY, TST, ST0 | VERIFIED | `core:crates/huc6280/src/cpu.rs:874-883`; `core:crates/huc6280/src/disassemble.rs` |
| F-45 | HuC6280 `Bus` exposes `irq_lines()` and `st(port, value)` (video ports) | VERIFIED | `core:crates/huc6280/src/cpu.rs:18-25` |
| F-46 | 2A03/2A07 has no decimal mode in the 6502 core | VERIFIED | `core:crates/mos6502/src/cpu.rs:52-55, 85-88` |
| F-47 | Core validation: 6502 runs Klaus Dormann's functional test (`mos6502/tests/functional.rs`, fixture bin); 65C816 and 68000 have SingleStepTests harnesses in the core (`w65c816/tests/singlestep.rs`, `mc68000/tests/singlestep.rs`); whether they need external data was not re-checked; m68k differential-tests against mc68000 | VERIFIED | `core:crates/mos6502/tests/functional.rs:1-6`; `core:crates/w65c816/tests/singlestep.rs:1-3`; `core:crates/mc68000/tests/singlestep.rs:1-5`; `core:crates/m68k/tests/differential.rs` |
| F-48 | **HuC6280 core has no `tests/` directory**; its tests are in-source only | VERIFIED | `core:crates/huc6280/` contains `Cargo.toml` and `src/` only |
| F-49 | Two 68000 cores. `rc-mc68000` (0.1.1) is the second core; which emulator machines use it was not re-checked. `rc-m68k` (0.2.1, one core for the whole 68k family) runs the Amiga, is used by rcasm and rcld (about 50 and 22 `m68k::` occurrences, respectively; `rg -c 'm68k::'`), and depends on `rc-mc68000` only as a dev-dependency for differential tests. | VERIFIED | `emu:machines/*/crates/machines/*/Cargo.toml`; `tools:crates/rcasm/Cargo.toml:21-22`; `core:crates/m68k/Cargo.toml` |
| F-50 | 68000 opcode pattern table is in `rc-mc68000` at `opcodes.rs:222` (Phase 1 said m68k) | VERIFIED | `core:crates/mc68000/src/opcodes.rs:222` |
| F-51 | Object-mode test coverage: `rcasm/tests/object.rs` covers 6502, HuC6280 and Z80 (13 `Cpu::` references in total); 68000 (`rcasm/tests/m68k_object.rs`, 4 tests); **65C816: none** | VERIFIED | grep of `tools:crates/rcasm/tests/` |
| F-52 | rcld has tests per console: `genesis.rs`, `neogeo.rs`, `segacd.rs`, `pcengine.rs`, `pcengine_cd.rs`, `nes_snes.rs`, `atari.rs`, `amiga_x68000.rs`, `m68k_objects.rs`, `emulator.rs` | VERIFIED | `tools:crates/rcld/tests/` listing |
| F-53 | Emulator-dependent tests are gated by `RETROCLAWD_BIN` and `RC_ROMS` and print "skipping" otherwise, so CI never runs them | VERIFIED | `tools:crates/rcld/tests/emulator.rs:7, 20-21, 99`; `tools:.github/workflows/` contains no `RC_ROMS` |
| F-54 | CI artifact list has rcasm, rcdis, rcdisk, rctape, rcsnap, rcrom, rcld. **Omits rcb, rcar, rcchd, rcasset.** | VERIFIED | `tools:.github/workflows/ci.yml:25-40` |
| F-55 | rcld crate doc says "There are no object files." This is stale: rcld consumes `obj` and `lib` inputs. | VERIFIED | `tools:crates/rcld/src/lib.rs:3`; `tools:crates/rcld/src/lib.rs` `linked_items` |
| F-56 | `docs/formats.md` lists four CPU names. `Cpu::name` also produces `65816` and `spc700`. | VERIFIED | `tools:docs/formats.md:11`; `tools:crates/rcasm/src/cpu.rs:45-53` |
| F-57 | `.cargo.off/config.toml` is a disabled `[patch]` pointing at `C:/Users/matti/...` | VERIFIED | `tools:.cargo.off/config.toml` |
| F-58 | GitHub: `elpapimango/retroclawd` PR #4 "rcdd: source-level debugging from .rcdbg (--source-info)" is **MERGED** (2026-11-24) | VERIFIED | `gh pr list -R elpapimango/retroclawd --search "rcdd source"` |
| F-59 | rcb and rcld PC Engine CD work merged 2026-12-05 | VERIFIED | `gh pr list -R elpapimango/retroclawd-tools` |
| F-60 | 65C816 flat assembly used by rcld's SNES packager; no object-mode call | VERIFIED | `tools:crates/rcld/src/snes.rs` (uses `Cpu::W65816`, flat) |
| F-61 | rcasm 65816 tests use `.a16` (width directive) | VERIFIED | `tools:crates/rcasm/tests/ca65_style.rs:81` |
| F-62 | PC Engine target: `.bank n` before `.org` places code in 8 KB bank n; bank 0 is visible at `$E000` after reset | VERIFIED (documented in the target's header) | `tools:crates/rcld/src/pcengine.rs` header |

---

## PART 2: Critical review of Phase 1

Each Phase 1 claim is checked against Part 1. Status: **Confirmed**, **Corrected**, **Refuted**, or **Not re-checked**.

| Phase 1 claim | Status | Correction |
|---|---|---|
| Part 1: twelve workspace members, CI omits rcb/rcar/rcchd/rcasset, ROM tests skipped | Confirmed | CI artifact list is at `ci.yml:25-40` |
| Part 1: `retroclawd-core` is not checked out under that name | **Refuted** | It is checked out at `Workspace/retroclawd-core` (HEAD a5cec2c). Its crates are the source of the `rc-*` packages. Phase 1 said the tools resolve from crates.io; the local copy is at least version-consistent (`m68k` 0.2.1, `mc68000` 0.1.1, `huc6280` 0.1.0, `w65c816` 0.1.0, `machine` 0.1.0). Whether the published crates are byte-identical to the local checkout is still **UNKNOWN**. |
| Part 3: rcld `Machine`, `link_with`, `rcb::kits`, `templates` | Confirmed | `link_with` is at `rcld/src/link.rs:184` |
| Part 4: `.dbyt` bug | Confirmed | Line numbers corrected (F-07) |
| Part 4: `rcb build --force` ignored | Confirmed | `rcb/src/main.rs:79` (F-21) |
| Part 4: rcb `sources` globs match only assembly, no compile step | Confirmed | Glob matches any file; there is no compiler (F-23). The statement "assembly only" is true of rcb. |
| Part 5: "rcc should emit `.rcdbg` lines" | Partially refuted | `rcb build` already writes `.rcdbg` from the assembler (F-20). The missing piece is C-line information, not the writer. |
| Part 6: RCO1 cannot express the four CPUs; flags reject unknown bits | Confirmed | Plus: no bank-byte operator (F-11) |
| Part 7: PC Engine is **not in the emulator** (`pcengine`: no hits) | **Refuted** | Machines `pcengine` and `pcengine-cd` exist (F-27). The grep missed `machines/nec`. |
| Part 7: `rcb run` on a PC Engine project would fail at the emulator | **Refuted** | The id exists (F-17), so `run_args` produces a valid command (F-18) |
| Part 7: Amiga is "no" in the emulator | **Refuted** | Amiga 500 and 1200 manifests exist (F-28). Refined: the rcb map says `None` (F-17), so `rcb run` on an Amiga project is refused. That is a mapping gap in rcb, not a missing machine. |
| Part 7: NES and SNES have no emulator machine | Confirmed | F-29 |
| Part 7: X68000 has no emulator machine | Confirmed | F-30 |
| Part 7: Genesis, NeoGeo, SegaCd in emulator | Confirmed | F-28 |
| Part 7: "plugins are discovered at runtime; MachineProfile and CpuFamily (protocol v11)" | Confirmed (protocol) | `emu:shared/crates/family-api/src/protocol.rs:3` (`PROTOCOL_VERSION: u16 = 11`). Runtime discovery was not re-read. |
| Part 8: rcasm object path; `.org` error; forward references default to 16-bit | Partly re-checked | `.org` error verified (F-05). Forward-reference default was not re-read in code; treat as documented behaviour in `CLAUDE.md` and **Not re-checked**. |
| Part 9: no source-line support; `rcdd` absent; docs describe nonexistent features | **Refuted** | F-31 to F-34. The features exist and PR #4 is merged (F-58). |
| Part 9: `symbols.rs:289-291` (emulator) rejects above `$FFFF` | Confirmed, **location corrected** | The file is `core:crates/machine/src/symbols.rs` (around line 292), not the emulator. Start-up failure is in the emulator (F-36). |
| Part 9: `MemoryBus` uses `u16` (`memory.rs:11`) | **Corrected** | The trait is `machine::Bus` in `core:crates/machine/src/bus.rs:4-6`. It is 16-bit and used by 8-bit machines only. The 68000 bus is 32-bit (F-40). |
| Part 9: "The `Machine` trait uses `u64`, while `MemoryBus` uses `u16`" | **Misleading** | The `u64` on `Machine` is `clock_hz` (a rate), not an address (`core:crates/machine/src/lib.rs:84`) |
| Part 9: "No frame or unwind information" | Not re-checked | Plausible: `.rcdbg` v1 has no frame records (F-12) |
| Part 10: rcasm builds Z80, HuC6280, 65816, SPC700 encoders by enumerating disassemblers (`cpu.rs:370-466`) | Partly confirmed | `rcasm/src/cpu.rs:118` dispatches HuC6280 to `crate::huc6280::encode`. How that encoder is built was not re-read. **Not re-checked** in detail. |
| Part 10: 68000 OPCODES table in `m68k` (`opcodes.rs:222`) | **Corrected** | It is `rc-mc68000` (F-50) |
| Part 11 risk 1: source-level debugging path does not exist | **Refuted** | F-31 to F-34 |
| Part 11 risk 2: 16-bit symbols and memory bus block 68000 | **Revised** | Symbols block 68000 symbol debugging above `$FFFF` (F-36, F-37). The 68000 bus is 32-bit (F-40). The bus is not a blocker. |
| Part 11 risk 3: "No C compiler" non-goal | Confirmed, with nuance | The same sentence says the formats must not prevent a later front end (F-26). That supports the recommendation. |
| Part 11 risk 5: platform lists disagree (PC Engine) | **Refuted for PC Engine**; **Corrected** | The disagreement is Amiga (`None` in rcb) and X68000 (`None`, no machine). |
| Part 11 risk 7: stale docs (`obj.rs:135`, `rcld/src/lib.rs:3`) | Confirmed | F-55, F-56 |
| Part 11 risk 8: CI gaps | Confirmed | F-53, F-54 |
| Part 11 risk 9: `rcb build --force` | Confirmed | F-21 |
| Part 11 risk 10: `.cargo.off` points at another user's path | Confirmed | F-57 |
| Part 12 D5: `.rcdbg` lines as Phase 1 output | Revised | rcb already writes them (F-20). The new work is C-line markers (Part 14). |
| Part 12 D4: Z80 first | **Superseded** | The owner's constraint is that Z80 must not displace a mandatory console (Part 5). |
| Part 13 Q5: "Is the emulator owned by the same person? Does PR #4 exist?" | **Answered** | PR #4 exists and is merged (F-58). All three repositories are under the `elpapimango` GitHub account (URLs in `CLAUDE.md` and remotes). |
| Part 13 Q7: "Is `pcengine` meant to be in the emulator now?" | **Answered** | Yes (F-27) |

Two Phase 1 claims are correct in substance and need no change: the RCO1 format assessment and the 6502 zero-page conclusion.

---

## PART 3: Console-first compiler architecture

### 3.1 Principle

rcc is a **front end plus code generators**. Everything after assembly text already exists: assembly, object format, linking, packaging, emulation, debugging. rcc must not reimplement any of those (PROPOSED; supported by F-02, F-13, F-27, F-31).

### 3.2 Crates

PROPOSED layout (no crate created by this review):

| Crate | Role | Depends on |
|---|---|---|
| `rcc` (lib) | Preprocessor, lexer, parser, sema, IR, lowering, emitters, target descriptions | `rc-common`, `rcasm` (for emitting and checking text), nothing from `rcld` |
| `rcc` (bin) | CLI: `rcc check`, `rcc compile -t TARGET file.c -o out.s` | `rcc` lib |
| `rcld` | Unchanged; gains nothing for C | `rcasm` |
| `rcb` | Calls `rcc` as a library to generate `.s`, then uses existing `src`/`obj` inputs | `rcc`, `rcld` |
| `runtime/` (non-crate) | Per-target runtime sources (rcasm native text) | assembled by rcb as `src` inputs, or packaged with `rcar` |

Dependency direction: `rcc` never depends on `rcld` or `rcb`. The target table is data passed in by the caller, so `rcc` does not keep a machine registry (Part 6). This follows the spec's rule that tools must not keep a separate machine list (`tools:docs/superpowers/specs/...` "one source of truth").

Release order: `rcc` depends on `rc-common` and `rcasm`, so it is released after `rcasm` and before `rcb` (CLAUDE.md release order is extended by one entry).

### 3.3 Pipeline

```
C source (.c)
  -> [pp]      preprocessor (#include, #define, #if); in-tree, no external cpp
  -> [parse]   C89 plus a selected C99 subset -> AST
  -> [sema]    types, scopes, storage classes, constant evaluation
  -> [ir]      machine-independent typed IR; target is a parameter
  -> [lower]   per-target legalization: 8/16/32-bit splitting, pointer width,
               address spaces, ABI call sequences, frame layout
  -> [emit]    per-CPU emitter -> rcasm native text (.s), with line markers
  -> rcb:
       (a) the .s file is a `src` input to rcld (rcld assembles it at link time), or
       (b) rcasm assemble_object / assemble_m68k_object -> .rco -> `obj` input
  -> rcld      layout rules, machine packager, image + .map + symbols + .rcdbg
```

### 3.4 What is reused and what is new

| Stage | Reused | New |
|---|---|---|
| Assembly | rcasm for all four CPUs (F-02) | Nothing in rcasm for MVP, except line markers (Part 14) |
| Object | RCO1/RCA1 (F-08) | Nothing for MVP (Part 10) |
| Link and packaging | rcld packagers and `m68klink` (F-13) | Layout templates for C projects (`rcld template` pattern, F-25) |
| Emulation | `rcd`, `rcdd` (F-34), machines (F-27, F-28) | NES and SNES machines (cross-repo, Part 16) |
| Debugging | `.rcdbg` v1 (F-12), `--source-info` (F-32) | `.rcdbg` v2 for functions and locals (cross-repo, Part 14) |
| Front end | Nothing | Everything in `rcc` |
| IR and lowering | Nothing | Everything in `rcc` |
| Runtime | rcasm sources, `rcar` | Runtime sources per target |

### 3.5 Why text, not objects, at the rcc boundary

See ADR-001 (Part 17). In short: rcasm is the one encoder (F-02, CLAUDE.md principle "one source of truth for instructions"); text is reviewable and gives Level 1 debugging for free; rcld already accepts `src` inputs (F-23, rcld `linked_items`).

---

## PART 4: CPU backend architecture

### 4.1 Summary table

| | 6502 (NES) | 65C816 (SNES) | HuC6280 (PC Engine) | 68000 (Genesis, Neo Geo) |
|---|---|---|---|---|
| Core in repo | `mos6502` (F-47: Klaus test) | `w65c816` (F-47: SingleStepTests, env-gated) | `huc6280` (F-48: **no external test**) | `mc68000` (SingleStepTests), `m68k` (differential) |
| rcasm target | `Cpu::Mos6502` | `Cpu::W65816` | `Cpu::Huc6280` | `assemble_m68k*` (separate API) |
| Object-mode tests | Yes (object.rs) | **No** (F-51) | Yes (object.rs) | Yes, 4 tests (m68k_object.rs) |
| Packager | `nes.rs` (mapper options) | `snes.rs` (flat only, F-60) | `pcengine.rs`, `pcengine_cd.rs` | `genesis.rs`, `neogeo.rs`, `segacd.rs`, `m68klink.rs` |
| Emulator | **None** for NES; the 6502 core runs in C64 and Atari 800 | **None** | `pcengine`, `pcengine-cd` | `genesis`, `segacd`, `neogeo` |
| Address width | 16-bit | 24-bit (bank byte) | 16-bit logical, 21-bit physical (MPR) | 32-bit (24 lines on the 68000) |
| Endianness | Little | Little | Little | **Big** |
| Integer registers | A, X, Y (8-bit) | A (C, 16-bit in native mode), X, Y | A, X, Y (8-bit) | D0–D7 (32-bit), A0–A7 |

### 4.2 Backend A: 6502 / NES

VERIFIED facts:
- `mos6502` has no decimal mode for the 2A03/2A07 (F-46). Codegen must not emit `SED`-dependent arithmetic.
- The 6502 core passes Klaus Dormann's functional test (F-47). This gives a strong CPU-level oracle for code generated for the 6502 family, independent of NES hardware.
- The packager already places banks and vectors ("a flat NES cartridge is 32 KB with vectors at the end", `nes_snes.rs`).

[domain] NES CPU RAM is 2 KB at `$0000–$07FF`; page 1 (`$0100–$01FF`) is the hardware stack; vectors are at `$FFFA–$FFFF`. Check against NES documentation before use.

Architecture PROPOSED:
- **Pseudo-registers in zero page.** The 6502 has three 8-bit registers and a fixed stack page, so a register allocator buys little. Use a fixed set of zero-page pseudo-registers for temporaries and argument bytes. This is the usual 6502 C approach; cc65 is a behavioural reference (Phase 1 constraint), not a source to copy.
- **Software C stack** in RAM, with a zero-page stack pointer. The hardware stack is too small and cannot be indexed.
- **Pointers.** 16-bit near pointers. Indirect access uses `(zp),Y` and `(zp,X)`. Each pointer temporary takes two bytes of zero page.
- **Banking.** Mapper switching is a platform concern (`nes.rs`), not a C concern in MVP. Code in a switchable bank is out of scope until far calls are designed.
- **Interrupts.** NMI, IRQ and RESET handlers in rcasm; the C-level handler must save every pseudo-register it touches.

### 4.3 Backend B: 65C816 / SNES

VERIFIED facts:
- Registers: 16-bit `a`, `x`, `y`, `s`; direct page `d`; data bank `db`; program bank `pb`; emulation flag `e` (F-41).
- Bus addresses are `u32`; the core models 24-bit addressing (F-41).
- rcasm supports width directives, e.g. `.a16` in tests (F-61).
- Object mode has **no tests** for 65C816 (F-51), and the SNES packager is flat-only (F-60).
- The emulator has no SNES machine (F-29), so no emulator-level validation exists.

Architecture PROPOSED:
- **Native mode only** for C code (`e = 0`). Emulation mode is for the reset path only.
- **Width state.** C code runs with `M = 0`, `X = 0` (16-bit accumulator and index). The emitter tracks width per instruction and emits `.a16`/`.a8`/`.i16`/`.i8` (rcasm) so the assembler agrees. Mixed-width asm interop must restore the state on return.
- **Data model.** Near data addressed through `DB`; far data through 24-bit pointers. The default data model (which bank holds globals) is a decision for Part 8.
- **Calls.** `JSR`/`RTS` within a bank, `JSL`/`RTL` across banks. A far pointer call needs the bank byte of the callee, which is **not expressible** in the object format (F-11, F-10). Until a bank operator exists, far calls are assembly-only or single-bank.
- **Interrupts.** Native-mode vectors are separate from emulation-mode vectors `[domain]`. Use an rcasm-written entry stub that saves `A`, `X`, `Y`, `D`, `DB` and restores them.
- **Stack** in bank 0 `[domain]`; the stack is 16-bit in native mode.

### 4.4 Backend C: HuC6280 / PC Engine

This is not a 6502 with extras. Its register and memory model differs at the root.

VERIFIED facts:
- **MPR banking.** Eight 8-bit memory-page registers. Each maps an 8 KB logical window to a physical 8 KB bank (`cpu.rs:35, 81`). The core's `TAM`/`TMA` move between `A` and the MPR set (`cpu.rs:874-883`).
- **Fixed pages.** The zero page is at logical `$2000` and the stack page is at `$2100` (`cpu.rs:50-51`). Zero-page operands in rcasm are a byte; the runtime must map a RAM page into MPR1 so that `$2000` is RAM.
- **Instruction set.** Block transfers (`TII`, `TIA`, `TAI`, `TDD`, `TIN`), `CSL`/`CSH` (speed), `SET` (memory-to-memory prefix; core flag `t_next`, `cpu.rs:39`), `ST0`–`ST2` (video port writes, `Bus::st`, F-45), `BSR`, `RMB`/`SMB`/`BBR`/`BBS`, `SXY`, `TST` (F-44).
- **Interrupts.** Three hardware lines (IRQ2, IRQ1, timer) in addition to NMI and reset (`cpu.rs:21-22`). The core's `irq_lines()` returns the asserted, unmasked set.
- **Boot.** Bank 0 is visible at `$E000` after reset (`pcengine.rs` header, F-62). PC Engine CD games boot through the System Card (`pcengine_cd.rs` header).
- **Object-mode bank placement** is **UNKNOWN**. The `.bank` directive is documented for the flat PC Engine target. Whether a section can be bound to a bank in object mode was not established.

Architecture PROPOSED:
- **Fixed bank 0 plus explicit windows for MVP.** Code in bank 0; data and additional code in other banks through a documented window-switch helper. This is the first HuC6280 milestone.
- **Far calls** (across banks) through a runtime trampoline that saves and restores `MPR` values. The bank number of the callee is a compile-time constant only if the bank assignment is known at compile time; that is the open point (above).
- **Zero page and stack.** Pseudo-registers in the `$2000` page; hardware stack at `$2100`. The emitter treats them as the 6502 family does (Part 4.2), but it may use the 65C02 instructions (`STZ`, `BRA`, `PHX`/`PHY`, `TAI`) that the 6502 backend must not use.
- **Interrupts.** Entry stubs in rcasm save `A`, `X`, `Y`, the zero-page pseudo-registers used, and restore with `RTI`.
- **Oracle gap.** The core has no external test (F-48). Before the PC Engine backend is trusted, add an external or differential suite for the HuC6280 core. This is a prerequisite (Part 16).

### 4.5 Backend D: Motorola 68000 (Genesis, Neo Geo; later Mega-CD, Atari ST, Amiga, X68000)

VERIFIED facts:
- Two cores (F-49), both instruction-exact against SingleStepTests or each other. Which emulator machines use `mc68000` was not re-checked (F-49).
- Big-endian data (`genesis.rs`, `neogeo.rs` headers describe fixed-address images).
- `m68klink.rs` links `TEXT`, `DATA`, `BSS` objects, placed at fixed addresses for cartridge machines and one after another for relocated programs (Atari ST, Amiga, X68000).
- Genesis: 256-byte vector table at `$000000`; header at `$000100` (`genesis.rs` header).
- Sega CD: initial program at `$FF0584` and up in work RAM (`segacd.rs` header).
- rcasm 68000 object output has four tests (F-51).

[domain] 68000 specifics: address error exception on odd word or long access (vector 3); the 68000 ignores address lines A24–A31; `MOVEM` for register saves; `LINK`/`UNLK` for frames.

Architecture PROPOSED (ABI detail in Part 8):
- **Register allocation.** A simple virtual-register model over `D0–D7` and `A0–A6` with a stack for spills. The 68000 has enough registers that a linear-scan allocator is worth its cost. Keep `A7` as the stack pointer and `A6` as the frame pointer.
- **Structure access.** Displacement addressing `d16(An)`. Pointer arithmetic is 32-bit.
- **Interrupts.** Autovector and exception stubs in rcasm; C handlers entered through a stub that saves `D0–D7/A0–A6` with `MOVEM` and returns with `RTE`.
- **Alignment.** C objects of `int` or pointer type are word-aligned by the layout; the emitter must never emit a word or long access to an odd address.

### 4.6 What can be shared

| Shared | Scope | Evidence |
|---|---|---|
| The IR, front end, sema, preprocessor | All targets | Part 3 |
| Lowering helpers for 8-bit arithmetic on 16-bit values | 6502, HuC6280 | Both are 8-bit with 16-bit pointers and carry chains (INFERRED) |
| The 6502 instruction knowledge | 6502, HuC6280 (superset), 65C816 (partly) | rcasm reuses `mos6502::disassemble::assemble_one` (CLAUDE.md principle; the call site was not re-read) |
| The 68000 backend | Genesis, Neo Geo, Sega CD; later ST, Amiga, X68000 | Same CPU; differences are startup, memory map, packaging (F-13) |
| Runtime algorithms (multiply, divide) | Per CPU, not byte-shared | Different instruction sets; share tests, not code |
| Test corpus and expected results | All targets | Part 18 |

Not shared: NES, PC Engine, SNES and Genesis differ in addressing (16-bit vs banked vs 24-bit vs flat 32-bit), so their ABIs and startup code are separate. The spec's warning applies: "Do not assume identical ABIs or memory models merely because two machines use related CPUs."

---

## PART 5: Backend implementation order and decision matrix

### 5.1 Scores

Scale 1 (poor) to 5 (strong). "Ease" scores are inverted: 5 means easy. Evidence references are in Part 1.

| Criterion | 68000 (Genesis, Neo Geo) | HuC6280 (PC Engine) | 6502 (NES) | 65C816 (SNES) |
|---|---|---|---|---|
| Assembler and object path | 5 (F-51, m68klink) | 3 (object tests, 3 refs; not deeply checked) | 5 (mature) | 2 (no object tests, F-51) |
| Packager and linker | 5 (genesis, neogeo, segacd, m68klink) | 5 (pcengine, pcengine_cd) | 4 (nes.rs) | 3 (snes.rs flat only) |
| Emulator execution | 5 (three machines, F-28) | 5 (two machines) | 1 (none for NES; C64 and Atari run the 6502 core) | 1 (none) |
| Source-level debugging | 3 (rcdbg works; RAM symbols above `$FFFF` blocked, F-36) | 4 (rcdbg works; symbols are 16-bit logical) | 2 (no NES machine) | 1 (no machine; 24-bit symbols blocked) |
| External validation oracle | 5 (SingleStepTests, differential) | 1 (none, F-48) | 5 (Klaus test, C64/Atari) | 3 (SingleStepTests, env-gated, not committed) |
| Codegen ease | 4 | 2 (banking, 8-bit, MPR) | 2 (8-bit, ZP pseudo-registers) | 1 (width state, 24-bit, bank) |
| ABI ease | 4 | 2 | 2 | 1 |
| Runtime ease | 4 | 2 (System Card or own boot, MPR setup) | 3 (mapper, PPU warm-up) | 2 |
| Value as IR stress test | 3 | 5 | 4 | 5 |
| Consoles and machines served | 5 (Genesis, Neo Geo, Mega-CD; then ST, Amiga, X68000) | 2 (PC Engine, PC Engine CD) | 4 (NES; then C64, Atari 8-bit) | 1 (SNES) |

### 5.2 Reading the matrix

- **68000 is the strongest first backend on evidence**, not only on ease. It is the only mandatory CPU with an emulator, a packager, an object path with tests, and a validation oracle at once, and it serves three consoles with one backend. Its weakness is the symbol-width defect, which is fixable (Part 16).
- **HuC6280 is the strongest IR stress test** and has an emulator, but has no validation oracle (F-48). Build it second, after the IR is designed against it (Part 5.4).
- **6502 has the best oracle** but no NES machine. It is a good third backend. Its 8-bit lowering is shared with HuC6280.
- **65C816 is last.** It has no emulator, no object tests and the most complex width model.

### 5.3 Recommended order

1. **68000** — Genesis first, then Neo Geo (same backend, different packager), then Sega CD (`segacd.rs` exists).
2. **HuC6280** — PC Engine and PC Engine CD.
3. **6502** — NES, reusing the 8-bit lowering from step 2.
4. **65C816** — SNES, after the SNES machine exists and the symbol table is 32-bit.

Z80 is not in this list. It is a secondary platform (Part 20) and does not displace any mandatory console.

### 5.4 IR validation before lock-in

The prompt requires validation across all four CPU families before the frontend and IR lock in. PROPOSED gate:

- **Design spike (before backend 1 code):** write the same four small test functions (add/sub with carry, 16-bit compare and branch, a far or indirect call, a struct copy) as hand-lowered assembly for each of the four CPUs. This costs little and tests the IR shape on paper.
- **IR freeze:** after backend 1 (68000) *and* a HuC6280 lowering prototype both pass the same test corpus. HuC6280 is the stress case; its prototype only needs to lower and run, not to be complete.

### 5.5 Options considered

| Option | Order | Assessment |
|---|---|---|
| A (recommended) | 68000, HuC6280, 6502, 65C816 | Evidence-led; validates IR with a stress target before freeze |
| B | HuC6280, 68000, 6502, 65C816 | Hardest ISA first; higher early risk because no oracle exists for HuC6280 |
| C | 6502 (NES), 65C816, HuC6280, 68000 (the owner's listed order) | Starts with a CPU whose console has no emulator; validation would rely on the C64/Atari 6502 machines and external tools |

---

## PART 6: Platform discovery architecture

### 6.1 Current state

| Target | rcld `Machine` | Packager module | rcb emulator id | Emulator | CPU in rcld |
|---|---|---|---|---|---|
| NES | `Nes` | `nes.rs` | none | **no** | 6502 |
| SNES | `Snes` | `snes.rs` | none | **no** | 65816 |
| PC Engine | `PcEngine` | `pcengine.rs` | `pcengine` | yes | HuC6280 |
| PC Engine CD | `PcEngineCd` | `pcengine_cd.rs` | `pcengine-cd` | yes | HuC6280 |
| Genesis | `Genesis` | `genesis.rs` | `genesis` | yes | 68000 |
| Neo Geo | `NeoGeo` | `neogeo.rs` | `neogeo` | yes | 68000 |
| Sega CD | `SegaCd` | `segacd.rs` | `segacd` | yes | 68000 |
| Atari ST | `AtariSt` | `atari.rs` | `atari-st` | yes | 68000 |
| Amiga | `Amiga` | `amiga.rs` | **`None`** (F-17) | yes (500, 1200) | 68000 |
| X68000 | `X68000` | `x68000.rs` | `None` | **no** | 68000 |
| C64 | `C64` | `emit.rs`, `basic.rs` | `c64` | yes | 6502 |
| Atari 8-bit | `Atari` | `xex.rs` | `atari-800xl` | yes | 6502 |
| Spectrum | `Spectrum` | `emit.rs`, `basic.rs` | `zx-spectrum` | yes | Z80 |
| CPC | `Cpc` | `emit.rs` | `cpc6128` | yes | Z80 |

### 6.2 Options

| Option | Description | Compatibility | Extensibility | Dependency direction | Runtime independence | Verdict |
|---|---|---|---|---|---|---|
| A: keep definitions as they are | Two lists (rcld, rcb) plus per-function matches | Works today | Poor: each new machine touches four places | Fine | Fine | Rejected: F-14, F-15, F-17 already disagree |
| B: consolidate in shared infrastructure | Move machine table to a new shared crate | Good | Good | Adds a crate both depend on | Fine | Viable, but adds a crate for one table |
| C: capability model | Table of capabilities per machine, including readiness | Good | Good | Inside rcld | Fine | **Recommended, inside rcld** |
| D: reuse retroclawd-core or emulator definitions | Read machine definitions from the emulator at build time | Good | Good | Tools would depend on emulator checkout | **Violates independence** (spec: the emulator "must not be needed to build") | Rejected, except as a test (below) |

### 6.3 Recommendation (PROPOSED)

- **Closed registry in rcld.** `rcld::layout::Machine` stays the single list of machines for the tools. Add a capability table beside `cpu_of` and `can_make`.
- **rcb keeps the one emulator-id map** (`rcb::machines()`), and gets a fix for Amiga (`None` today even though `amiga-500` and `amiga-1200` exist) and for the X68000 (no emulator machine, so keep `None` and say so).
- **Consistency test, not dependency.** A test that runs only when `RETROCLAWD` is set to a checkout and compares rcb's ids with the emulator's `machines/*/manifest` ids. It is skipped otherwise, like the existing emulator tests (F-53).
- **No runtime plugin discovery** in the tools.

### 6.4 Recognition versus readiness

The prompt requires the compiler to tell these apart. PROPOSED readiness levels, one per target, reported by `rcb targets`:

| Level | Meaning | Example today |
|---|---|---|
| Recognized | rcld knows the machine | all |
| Assembles | rcasm assembles the CPU | all five consoles |
| Packages | rcld packager produces an image | all five consoles |
| Compiles | rcc has a backend for the CPU and ABI | none yet |
| Emulated | rcb has an emulator id | NES and X68000 fail here |
| Verified | an emulator scenario test passes | to be built |
| Debuggable | `.rcdbg` lines reach the emulator | PC Engine, Genesis, Neo Geo, Sega CD |

---

## PART 7: C language compatibility strategy

### 7.1 Dialect baseline

PROPOSED: a documented C89 core plus a named subset of C99. Do not claim C99 compliance without a conformance run. The owner decides the integer width (Decision D3, Part 19).

### 7.2 Feature status

| Feature | Status | Notes |
|---|---|---|
| Integer types `char`, `short`, `int`, `long`, signed and unsigned | MVP | `int` width per target: decision D3 |
| Sized integer typedefs (`uint8_t`, `int16_t`, `uint32_t`) | MVP | Provided by an rcc-owned header |
| Pointers | MVP | Near pointers; far pointers after the bank model (Part 8) |
| Arrays | MVP | Fixed size; initialisers |
| Structures | MVP | Layout per target (Part 8) |
| Unions | MVP | Same layout rules |
| Enumerations | MVP | `int`-sized |
| Functions | MVP | Direct calls |
| Local variables | MVP | Frame layout per target |
| Global and static variables | MVP | Section placement (Part 10) |
| `const` data | MVP | Placed in a read-only section |
| `volatile` | MVP | Required for hardware registers; every access emitted |
| Control flow (`if`, `while`, `for`, `do`, `switch`, `goto`) | MVP | `switch` as compare chain first |
| Preprocessor (`#include`, `#define`, `#if` family) | MVP | In-tree; not `cpp` |
| Separate compilation | MVP | Via `obj` inputs (Part 11) |
| Bitwise operations, shifts | MVP | Shifts by a variable count cost time on 6502 (note in docs) |
| Declarations mixed with statements; `//` comments | MVP | C99 subset, low cost |
| Inline asm (`asm` block with clobber list) | MVP | Needed for hardware access and interrupt stubs |
| Hardware register access | MVP | `volatile` pointer to a fixed address |
| Fixed-point arithmetic | MVP (library) | Plain integer code in a runtime header; no compiler support needed |
| Function pointers | POST-MVP | Trivial on 68000; costly on 6502 (indirect jump plus trampoline) |
| Recursion | POST-MVP | Needs the C stack; the 6502 software stack must be sized |
| `static` local storage | MVP | Global section |
| Variable-length arrays | UNSUPPORTED | No stack allocation model for it |
| Floating point | UNSUPPORTED | No FPU on any mandatory CPU `[domain]` |
| `long long` | OPTIONAL | Multi-word helpers; not needed for the book's examples |
| Bit-fields | REQUIRES INVESTIGATION | Layout differs per big- and little-endian CPU |
| Standard library | Freestanding subset only | `memcpy`, `memset`, `strlen`; no hosted `stdio`. `printf`-like formatting is POST-MVP |
| `setjmp`/`longjmp` | UNSUPPORTED | |
| Interrupt-handler attribute | POST-MVP | Platform extension; MVP uses asm stubs |
| Address-space or far-pointer qualifiers | POST-MVP | Needs the bank model; reserve a name prefix `__rc_` |
| Digraphs, trigraphs, `_Pragma`, `_Bool`, `restrict` | OPTIONAL | Low value for the book |
| Variadic functions | POST-MVP | Needed for any `printf`-like helper |

### 7.3 Implementation-defined behaviour

Document these per target (PROPOSED list; each needs a value in the ABI document):

- Size and alignment of each integer type; `char` signedness (recommend unsigned).
- Pointer size per address space; null pointer value.
- Struct padding and alignment; bit-field layout (if supported).
- Byte order (68000 big-endian; others little).
- Shift by a count at or above the width; signed right shift.
- Integer division and remainder of negative values (C99 truncates toward zero; the runtime must match).
- Behaviour of signed overflow (wrap, by convention).
- Stack size and overflow behaviour (none detected in MVP).

---

## PART 8: ABI and memory-model architecture

### 8.1 Where ABIs live

PROPOSED: one ABI document per CPU family plus one memory-model document per platform, under `docs/rcc/abi/`. Each has a version number (`abi-68000-v1`, and so on). The compiler carries the version in its target table. The ABI version is **not** written into the object file (Part 10): the object `cpu` string stays the CPU name, and rcb's layout records the ABI.

ABIs are **proposed in-house**. None of the ABIs below is an existing standard. cc65 and GCC's m68k convention are behavioural references only, and their details were not checked in this review.

### 8.2 Requirements matrix

| Item | 6502 / NES | 65C816 / SNES | HuC6280 / PCE | 68000 / Genesis, Neo Geo |
|---|---|---|---|---|
| `char` / `short` / `int` / `long` | 8 / 16 / 16 / 32 (decision D3) | 8 / 16 / 16 / 32 | 8 / 16 / 16 / 32 | 8 / 16 / 16 (or 32) / 32 |
| Pointer, near | 16-bit | 16-bit (within DB) | 16-bit logical | 32-bit |
| Pointer, far | none (mapper windows, later) | 24-bit (bank byte) | 16-bit + MPR bank (later) | 32-bit flat |
| Alignment | 1 | 1 | 1 | 2 for `int`, pointers, `long` |
| Endianness | little | little | little | big |
| Struct layout | packed, field order | packed, field order | packed | word-aligned fields |
| Argument passing | first bytes in zero-page pseudo-registers, rest on C stack | on C stack | first bytes in zero page, rest on C stack | on C stack, pushed right to left |
| Return value | `A` (8-bit), `A:X` (16-bit), zero page for larger | `A` (16-bit), `A:X` for 32-bit | `A`, `A:X` | `D0` (32-bit) |
| Caller-saved | all pseudo-registers and `A`, `X`, `Y` | `A`, `X`, `Y`, pseudo-registers | same as 6502 | `D0`, `D1`, `A0`, `A1` |
| Callee-saved | none in MVP | none in MVP | none in MVP | `D2–D7`, `A2–A6` |
| Frame | software frame on C stack | software frame on C stack | software frame on C stack | `LINK A6` / `UNLK` |
| Stack | software C stack in RAM; hardware stack for return addresses | hardware stack, bank 0 `[domain]` | hardware stack at `$2100` (F-43) | `A7`, word-aligned |
| Function pointers | POST-MVP | POST-MVP | POST-MVP | MVP (`JSR (An)`) |
| Globals | fixed addresses in RAM sections | fixed addresses; bank chosen by data model | fixed logical addresses in a RAM bank | absolute long addresses |
| Static storage | `.bss` section | `.bss` | `.bss` | `.bss` |
| Interrupt handlers | asm stub saves every touched register | asm stub saves `A`, `X`, `Y`, `D`, `DB` | asm stub saves `A`, `X`, `Y`, pseudo-regs | asm stub uses `MOVEM` |
| Assembly interop | `cdecl`-like through pseudo-registers; documented table | width state restored on return | same as 6502 | `MOVEM` and `D0` convention |

### 8.3 Memory models

- **6502/NES (PROPOSED):** zero page split: `$00–$0F` reserved for rcc runtime and pseudo-registers; remainder for user variables by `zp` section rule. Software C stack at a RAM range chosen by the platform template (for example in the upper half of the 2 KB RAM, defined in `nes.rs`'s layout template). `[domain]` numbers to be confirmed against NES documentation.
- **65C816/SNES (PROPOSED):** data model to choose: (a) small model, all globals in one WRAM bank; (b) large model, far pointers. Start with (a). WRAM size and banks `[domain]`.
- **HuC6280/PCE (PROPOSED):** bank 0 fixed for code and the runtime; `$2000` page is RAM for zero page and stack; additional RAM and ROM banks through MPR windows.
- **68000 (PROPOSED):** flat 24-bit map as the Genesis and Neo Geo packagers already produce (`genesis.rs`, `neogeo.rs`); RAM symbols above `$FFFF` (Part 14).

### 8.4 Testing ABIs

- Each ABI has **conformance tests** that compile a fixed set of functions and run them on the CPU core (Part 18), checking argument placement, return values and preserved registers.
- Each platform has **scenario tests** in the emulator where one exists (PC Engine, Genesis, Neo Geo, Sega CD).
- ABI documents are versioned; a change bumps the version and the conformance tests must pass for the new version.

---

## PART 9: Intermediate representation design

### 9.1 Is one IR enough?

**Yes, with one machine-independent typed IR and per-target lowering passes.** Reasons:

- The 8-bit targets need byte operations and 16-bit synthesis; the 68000 needs 32-bit operations natively; 65C816 has width state. A single IR with explicit sized types can express all of these, with the width decided by the target parameter.
- A second generic IR adds a translation step without a benefit. A separate machine-level IR per target is the lowering pass itself, not a second IR.
- Multiple address spaces (far, bank window, I/O) are an attribute on memory operations.

**Rejected:** an LLVM-style SSA IR with a general register allocator. It is designed for register-rich CPUs; the 6502 needs pseudo-register lowering, which such an allocator handles badly.

### 9.2 Structure (PROPOSED)

| Level | Content | Target-dependent? |
|---|---|---|
| HIR (AST after sema) | Typed expressions, declarations, source positions | No |
| IR | Linear three-address code over typed virtual registers; memory ops with `(space, width, volatile)`; calls with an ABI id; branches; source-line markers; section assignments; initial data; inline asm blocks | Target **parameter** (pointer width, int width, endianness, address spaces) |
| LIR (after lowering) | Target-legal operations: 8-bit ops, 16-bit pairs, width-state changes, pseudo-register references, frame offsets | Yes |
| Emitted text | rcasm native syntax | Yes |

### 9.3 Types

- `i8`, `i16`, `i32`, `void`, `ptr<space, bits>`, arrays, structs and unions with target-computed layout.
- Address spaces: `default` (near), `far` (65C816 long, HuC6280 banked), `io` (hardware registers, always volatile), `zp` (6502/HuC6280 zero page, a constraint on storage not a pointer type).

### 9.4 Operations required

Arithmetic and logic; comparisons; branches; loads and stores with width, space and volatility; calls and returns with an ABI id; switch (compare chain in MVP); address-of and frame offsets; inline asm (raw text plus clobber list); source-line markers; section and data emission; interrupt-entry markers (POST-MVP attribute).

### 9.5 Lowering

- **8-bit targets:** `i16` and `i32` become byte pairs or quads with carry; comparisons on multi-byte values become byte chains.
- **68000:** native 32-bit; `i16` maps to word operations.
- **65C816:** `i16` native when `M = 0`; the emitter tracks width changes.
- **Banked or far pointers:** lowered to window-switch sequences (HuC6280) or 24-bit loads (65C816).

### 9.6 Optimisation

MVP: constant folding and peephole cleanup of emitted text only. No global optimiser. Optimised-code debugging is out of scope (Part 14, Level 4).

### 9.7 Limits this design accepts

- No general register allocator for the 6502 family (pseudo-registers only).
- Code size on the 6502 will be larger than hand-written assembly. This is a stated trade-off for a book that teaches both.

---

## PART 10: Object format compatibility assessment

| Need | RCO1 today | Evidence | Verdict |
|---|---|---|---|
| Sections: code, data, bss, zero page | Yes: `zeropage`, `bss`, `fixed` flags | `obj.rs:382-404` | Sufficient for MVP |
| Section bound to a PC Engine bank or 65816 bank | **No** | No section-to-bank field (`obj.rs`) | Needs format change, or rule-level placement (UNKNOWN which) |
| Symbols: local, global, import, zero-page flag, section index | Yes | `obj.rs:417-423` | Sufficient |
| Weak or common symbols (tentative definitions) | No | `obj.rs` | Avoid in C (require definitions); POST-MVP |
| Symbol size | No | `obj.rs` | Needed only for debug (Level 3) |
| Relocations: absolute and relative, width 1–4, big-endian flag | Yes | `obj.rs:467` | Sufficient for 6502 low and high bytes, 68000 longs, 65816 24-bit values (width 3) |
| Bank byte of a symbol (65816 `JSL`, HuC6280 MPR index) | **No** | No bank operator (F-11) | Needs an expression operator |
| Address width of a symbol value | Fine for MVP | Expression tree `i64` | Sufficient |
| Endianness | Per-relocation flag; section endianness implied by `cpu` | `obj.rs` | Sufficient |
| CPU identification | `cpu` free string | `obj.rs:133-135`, `link.rs:260` | Sufficient, but no ABI tag |
| ABI compatibility check | **No** | Linker compares only the `cpu` string | Gap; see Decision D6 |
| Archive (RCA1) | Index checked against members | `obj.rs:606-640` | Sufficient |
| Version | Magic only (`RCO1`) | `obj.rs:9` | Any new flag or operator is a breaking change |

### 10.1 Recommendation

- **MVP: keep RCO1.** The 68000 and 6502 need nothing beyond what exists. Put the ABI version in rcb's layout or the compiler's target table (documented, not enforced by the linker). Accept that objects built for different ABIs can link without an error; mitigate with a tested convention and a warning in `rcb check`.
- **Before the HuC6280 banking model or the 65C816 far model: RCO2** (or RCO1 with a new expression operator and a version byte). The reason is not the flags but the bank operator, which an old reader rejects (F-10, the unknown-operator error). A new operator and an ABI tag can share one version bump.
- **Do not** add weak, common or size records until a C feature needs them.

---

## PART 11: Assembler and linker integration

### 11.1 Constraints the emitter must respect (from Part 1)

- **Object mode:** no `.org` (F-05). Use `.segment "NAME"` and `.import` / `.export`.
- **`.dbyt` in object mode** drops relocations (F-07). The emitter uses `.word` for 16-bit data, not `.dbyt`, until the bug is fixed.
- **Forward references in 6502 code** default to absolute operands unless the operand width is decided in pass 1 (`CLAUDE.md` principle; not re-read in code). The emitter must always write explicit zero-page forms (`zp` operands) where it means them.
- **Identifiers:** C names can collide with mnemonics and directives. rcasm rejects names with leading digits (`valid_name`). PROPOSED: mangle every C symbol with a prefix (`_` plus the name, for example) and reserve `__rc_` for compiler-generated labels.
- **68000 uses a separate entry point** (`assemble_m68k_object_for`, F-02). rcc's 68000 emitter targets that API and must not assume `assemble_object` accepts 68000 text. This is a second assembly path to test.
- **65C816 directives** `.a16`, `.a8`, `.i16`, `.i8` (F-61) are required for width state; no object-mode test exists (F-51).

### 11.2 Gaps in rcasm and rcld

| ID | Gap | Affects | Fix location |
|---|---|---|---|
| G-A1 | `.dbyt` drops object relocations | Any object-mode `.dbyt` | rcasm `asm.rs:1254-1272` |
| G-A2 | No `.file` / `.line` directive | Level 2 debugging | rcasm (new directive, or line markers in `debug_info`) |
| G-A3 | No object-mode 65C816 tests | SNES | rcasm tests |
| G-A4 | 68000 has a separate object API | Consistency of rcc emitters | Documented; no change needed |
| G-O1 | No bank-byte operator | HuC6280 banks, 65C816 `JSL` | rc-common `obj` (format version) |
| G-O2 | No ABI tag | Cross-ABI link safety | Layout or format (Decision D6) |
| G-L1 | Section-to-bank binding in object mode | HuC6280 banks | UNKNOWN: rcld rules or format; not established |
| G-L2 | Zero-page segment rules must be explicit | 6502 and HuC6280 | rcld layout templates (`templates.rs`) |
| G-D1 | rcld crate doc says "no object files" | Documentation | `rcld/src/lib.rs:3` |

### 11.3 Assembler and linker responsibilities

- rcc produces text. It does not know addresses, sections or banks beyond the names it writes.
- rcld places sections by layout rules and checks overlaps (`place.rs`, Phase 1 Part 3).
- The C runtime is linked as `lib` or `src` inputs. No linker features are needed beyond those already used by the packagers.

---

## PART 12: Runtime architecture

### 12.1 Components per target

| Component | 6502 / NES | 65C816 / SNES | HuC6280 / PCE | 68000 / Genesis, Neo Geo |
|---|---|---|---|---|
| Reset and hardware init | Vectors, PPU warm-up, mapper init | Native-mode switch from emulation, `DB`/`DP` init, PPU | MPR setup, VDC init, System Card IPL handoff | Vector table, header, TMSS/Z80 bus `[domain]` |
| Stack init | C stack pointer in zero page | `S`, `DP` | `S`, `$2100` stack page | `A7` |
| `.data` copy and `.bss` zeroing | Yes | Yes | Yes | Yes |
| Multiply and divide 16-bit | Yes | Yes | Yes | Yes (32-bit too) |
| Shifts by variable count | Yes | Yes | Yes | Native |
| `memcpy`, `memset`, `strlen` | Yes | Yes | Yes | Yes |
| Interrupt stubs | Yes | Yes | Yes | Yes |
| Hardware access helpers | Platform header | Platform header | Platform header | Platform header |
| Platform libraries (sprites, tiles, sound) | Out of scope for the compiler; game-library layer | Same | Same | Same |

### 12.2 Sharing

- **Shared:** the header API (`rc_hw.h`-style declarations), runtime test vectors and expected results, the list of helpers each target must provide.
- **Not shared:** code. A multiply routine for the 6502 and one for the 68000 share a specification and a test vector set, not instructions.

### 12.3 Packaging

PROPOSED: runtime is rcasm native text in the rcc repository's `runtime/` tree. rcb assembles it as `src` inputs (no binary blobs checked in), or builds a `.rca` with `rcar` when a prebuilt archive is wanted. `rcar` is in the workspace and its format is RCA1 (F-08).

### 12.4 Startup checklist per platform

Not optional. The first release needs a reviewed reset sequence for each platform, because a wrong reset path cannot be debugged from C.

---

## PART 13: Build system integration

### 13.1 rcb commands

| Command | Today | With rcc |
|---|---|---|
| `rcb new` | Creates an assembly project | Add a C project template (layout plus one `.c` file); keep the assembly template |
| `rcb build` | Assembles `sources`, writes image, map and `.rcdbg` | Runs `rcc` for `*.c` in `sources`; writes generated `.s` under a `build/` directory; then links as today |
| `rcb check` | Parses the layout | Runs the `rcc` front end only (no codegen) |
| `rcb run` | Starts `rcd` with the image | Unchanged |
| `rcb debug` | Starts `rcdd` with `--symbols` and `--source-info` | Unchanged; line information comes from rcc's markers (Part 14) |
| `rcb clean` | Removes build outputs | Also removes generated `.s` |
| `rcb targets` | Lists machines | Shows the readiness levels of Part 6.4 |
| `rcb kits`, `rcb kit` | Hardware include files | Unchanged; the platform headers can be a kit |

### 13.2 Configuration

- `sources` already accepts globs (F-23). `sources = ["src/*.c", "src/*.asm"]` needs no new key.
- A `[c]` table is PROPOSED for rcc-specific options (dialect switch, optimisation level). It must not duplicate target information, which comes from the machine (Part 6).
- Mixed C and assembly coexist by listing both in `sources`; the `.s` from C and the hand-written `.asm` are both `src` inputs.
- Existing assembly projects keep working: no key is required.

### 13.3 Build steps

1. rcc turns each `.c` into a `.s` under `build/`.
2. rcb passes the `.s` files as `[[input]] asm` (linked as `src`), so rcld assembles them. No new linker code.
3. For separate compilation (`obj`), rcb calls `assemble_object` (or the 68000 variant) on each `.s` and writes `.rco`. This is a later step.
4. Output is deterministic: rcc writes LF line endings; `.gitattributes` keeps LF (CLAUDE.md principle).

### 13.4 Prerequisite

Fix `rcb build --force` (F-21) before the C step is added, so that a generated `.s` is never silently overwritten (CLAUDE.md principle: "never overwrite an existing output without `--force`").

---

## PART 14: Debugging strategy

### 14.1 Levels and status

| Level | Requirement | Status today | Work needed |
|---|---|---|---|
| 1: generated assembly and symbols | Step through `.s`; see symbols | Works for PC Engine and Genesis for symbols up to `$FFFF`. Genesis and Neo Geo RAM symbols above `$FFFF` stop the emulator at start-up (F-36, F-37) | Widen the symbol table to 32-bit (cross-repo) |
| 2: C source-line mapping | Breakpoints by `file:line`; step by C line | Emulator supports it (F-31–F-33). rcb wires it (F-19). **rcc has no way to say which C line made which bytes.** rcasm has no `.line` (F-06). | `.line` directive or line markers in rcasm; rcc emits them |
| 3: functions, locals, frames | Named functions, local variables, call stack | `.rcdbg` v1 has no records for these (F-12); emulator rejects unknown records | `.rcdbg` v2 writer (rc-common) and reader (emulator) |
| 4: optimised-code debugging | Variables in registers across optimised code | Out of scope | — |

### 14.2 Level 2 options (PROPOSED: option 1)

1. **`.line` directive in rcasm** (`.line "file.c" 12`), so `rcasm::debug_info` maps assembled addresses to C lines. rcc emits one per statement. This is a small change inside one crate and matches how the tools already work.
2. rcc writes `.rcdbg` itself, using addresses from `rcasm`'s `Assembly`. Works, but duplicates rcasm's address bookkeeping.

### 14.3 Level 3 design constraints

- Frame layout must be decided in the ABI now (Part 8): the 68000 `LINK A6` frame is walkable; the 6502 software stack needs a frame descriptor.
- `.rcdbg` v2 adds `func`, `local`, `type` records; the emulator reader must accept v2 in the same release, because v1 readers reject unknown records (F-12; `debug_source.rs:146`).

### 14.4 Architecture requirement

The architecture must support Level 3 without redesign. That is satisfied if the ABI records frame layout and the IR carries source-line markers from the start.

### 14.5 Required for the first release

Levels 1 and 2 (after the symbol fix). Level 3 is not required for the first working compiler, as the prompt states.

---

## PART 15: Book support requirements

### 15.1 Requirements

| Requirement | Met by |
|---|---|
| Portable C game logic | Shared `common/` source; platform-neutral IR |
| Platform hardware access | `platform/<machine>/` headers and small asm stubs |
| Mixed C and assembly | `sources` glob with both; ABI documented |
| Reproducible builds | rcb builds with fixed inputs; deterministic text (Part 13.3) |
| Deterministic output | Byte-identical `.s` and images; check with hashes in tests |
| ROM generation | rcld packagers (F-13) |
| Emulator execution | PC Engine, Genesis, Neo Geo, Sega CD (F-28); NES and SNES need machines (Part 16) |
| Debugging | Levels 1 and 2 (Part 14) |
| Performance measurement | Cycle counts from the cores (`mos6502/tests/cycle_hook.rs` shows a cycle hook) |
| Memory usage | rcld `.map` file (`place::map_text`, `emit.rs:512`) |

### 15.2 Example structure (PROPOSED)

```
examples/<concept>/
  common/            portable C game logic
  platform/
    nes/             hardware access, startup stubs, rcb.toml
    snes/
    pce/
    genesis/
    neogeo/
  expected/          expected results for tests (hashes, memory values)
```

- The same concept (for example, a sprite move loop) appears under each platform with the same `common/` source. Only `platform/` differs.
- Platform headers declare the same function names with different bodies, so the portable code compiles unchanged.
- Tests run each example on its CPU core (Part 18) and, where an emulator exists, through the emulator scenario runner in the emulator repository (CLAUDE.md note: `rc-scenarios` and `rc-suite` stay there).

### 15.3 Constraints

- No book-specific code in rcc or rcb (the prompt's explicit rule).
- Examples use `rcb` only; no example build steps that bypass it.

---

## PART 16: Implementation prerequisites

Classes: BLOCKING, SHOULD FIX BEFORE MVP, CAN FIX DURING MVP, POST-MVP, UNRELATED.

| # | Item | Class | Why | Evidence |
|---|---|---|---|---|
| P-01 | Non-goal "No C compiler" in the rcb spec | **BLOCKING** (governance) | rcc is out of scope while the spec says so | F-26; Decision D1 |
| P-02 | 32-bit `SymbolTable` in retroclawd-core, and parser accepting up to `$FFFFFF` (or `u32`) | **BLOCKING for symbol debugging on 68000 RAM and SNES**; not blocking compilation | Emulator refuses to start with such symbols | F-36, F-37, F-38 |
| P-03 | rcasm `.line` directive (or equivalent line markers) | SHOULD FIX BEFORE MVP | Level 2 debugging | F-06, Part 14 |
| P-04 | `.dbyt` relocation bug | SHOULD FIX BEFORE MVP | Silent wrong object output; emitter avoids `.dbyt` but other users may not | F-07 |
| P-05 | `rcb build --force` ignored | SHOULD FIX BEFORE MVP | Overwrites generated files; repo rule violated | F-21, Part 13.4 |
| P-06 | HuC6280 core has no external validation | SHOULD FIX BEFORE the PC Engine backend | Without an oracle, a backend bug can hide in the core | F-48 |
| P-07 | 65C816 object-mode tests | SHOULD FIX BEFORE the SNES backend | Object path unverified | F-51 |
| P-08 | Bank-byte operator and format version (RCO2 or versioned RCO1) | POST-MVP (needed for HuC6280 banks and 65C816 far calls) | Old readers reject new operators | F-10, F-11, Part 10 |
| P-09 | `.rcdbg` v2 (functions, locals) with emulator reader | POST-MVP (Level 3) | Not required for first release | F-12 |
| P-10 | NES emulator machine | BLOCKING for NES *release* (not for NES compilation) | Verification of NES output | F-29 |
| P-11 | SNES emulator machine | BLOCKING for SNES *release* | Verification of SNES output | F-29 |
| P-12 | Amiga id in rcb `machines()` | CAN FIX DURING MVP | `rcb run` refused for Amiga | F-17 |
| P-13 | Emulator `--show-overlay` alias `debug-info` | CAN FIX DURING MVP (emulator, before the spec's CLI names are published) | Collides with `rcdd --debug-info FILE` | F-35 |
| P-14 | Spec names `rcdd --debug-info`; emulator uses `--source-info` | CAN FIX DURING MVP (doc) | Spec drift | F-32, F-26 |
| P-15 | CI artifact list omits rcb, rcar, rcchd, rcasset | CAN FIX DURING MVP | Release artifacts incomplete | F-54 |
| P-16 | Emulator tests never run in CI | POST-MVP (needs ROMs; not in repo) | Verification gap for the emulator path | F-53 |
| P-17 | Stale docs: `rcld/src/lib.rs:3`, `obj.rs:133-135`, `docs/formats.md:11` | CAN FIX DURING MVP | Misleading contracts | F-55, F-56 |
| P-18 | `.cargo.off` points at another user's path | CAN FIX DURING MVP (developer environment) | Breaks local patching for others | F-57 |
| P-19 | Published `rc-*` crates vs local retroclawd-core checkout | UNKNOWN | Could change the 68000 and HuC6280 cores under the compiler | Part 2 |
| P-20 | Fuzz targets (`fuzz/`) not run in CI | POST-MVP | Object reader hardening is untested in CI | Phase 1 Part 1 (not re-read) |
| P-21 | Z80 and home-computer backends | POST-MVP | Secondary platforms | Part 20 |
| P-22 | Unrelated: rcchd, rcdisk, rctape, rcsnap feature gaps | UNRELATED | Not on the rcc path | — |

---

## PART 17: Architecture Decision Records

Status is PROPOSED unless marked decided by the owner.

**ADR-001: rcc emits rcasm native text, not objects.** Status: PROPOSED (owner: D4).
- Context: rcasm is the single encoder (F-02); `src` inputs are already supported (rcld `linked_items`).
- Decision: rcc's emitters write rcasm text; rcb assembles it.
- Consequences: reviewable output; Level 1 debugging for free; escaping and assembly time cost; a structured path can be added later behind the emitter boundary.

**ADR-002: one machine-independent typed IR with per-target lowering.** Status: PROPOSED.
- Context: 8-, 16- and 32-bit CPUs and banked memory (Part 9).
- Decision: one IR; target is a parameter; LIR per target.
- Consequences: no second IR; no general register allocator on 6502; IR must carry address spaces from day one.

**ADR-003: closed machine registry in rcld with a capability table; no runtime discovery.** Status: PROPOSED.
- Context: F-14, F-15, F-17 already disagree; spec forbids the tools depending on the emulator.
- Decision: Part 6.3.
- Consequences: one list to update; consistency checked by an optional test.

**ADR-004: RCO1 is kept for MVP.** Status: PROPOSED (owner: D6).
- Context: Part 10. The 68000 and 6502 need nothing beyond RCO1.
- Decision: no format change before the HuC6280 banking or 65C816 far model.
- Consequences: ABI mismatch is not detected by the linker in MVP.

**ADR-005: backend order 68000, HuC6280, 6502, 65C816.** Status: PROPOSED (owner: D2).
- Context: Part 5.
- Decision: Option A in Part 5.5.
- Consequences: IR freeze waits for a HuC6280 prototype.

**ADR-006: ABIs are documented per CPU family, versioned, and tested on the CPU cores.** Status: PROPOSED (owner: D6).
- Context: Part 8. None of the ABIs is an existing standard.
- Decision: `docs/rcc/abi/` documents with version numbers; conformance tests on the cores.
- Consequences: ABI changes are explicit version bumps.

**ADR-007: debugging Level 2 uses a `.line` directive in rcasm.** Status: PROPOSED.
- Context: F-06; F-31 to F-33.
- Decision: Part 14.2 option 1.
- Consequences: one small cross-crate change; the emulator already reads `.rcdbg` v1.

**ADR-008: rcc is a library plus a CLI; rcb uses the library.** Status: PROPOSED.
- Context: each tool is a library crate plus its binary (CLAUDE.md "Layout").
- Decision: as Part 3.2.
- Consequences: one more crate in the release order.

**ADR-009: validation on CPU cores first, emulators second, external oracles where available.** Status: PROPOSED.
- Context: F-47, F-48, F-53.
- Decision: Part 18.

**ADR-010: `int` is 16 bits on every target.** Status: PROPOSED (owner: D3).
- Context: C89 and C99 minimum; 6502, 65C816 and HuC6280 are natural 8/16-bit; the book needs one model across platforms.
- Decision: recommended; the 68000 is the one target where 32-bit `int` is cheaper and would differ from the others.

---

## PART 18: Risks and unresolved questions

### 18.1 Risks

| Risk | Severity | Evidence | Mitigation |
|---|---|---|---|
| IR designed around the 68000 and fails on 8-bit | High | Part 5 | IR freeze gate with HuC6280 prototype (Part 5.4) |
| HuC6280 backend without an oracle | High | F-48 | P-06 before the backend; external or differential tests |
| NES and SNES cannot be verified | High | F-29 | P-10, P-11; use 6502 oracle for CPU-level checks meanwhile |
| SNES debugging blocked by 16-bit symbols | High | F-37 | P-02 |
| 65C816 object path untested | Medium | F-51 | P-07 |
| Banked relocations not expressible | High for PCE and SNES far calls | F-11 | P-08; a bank-free MVP (single bank 0 plus windows) |
| Object format lock-in | Medium | F-08, F-10 | ADR-004; version byte before the first new operator |
| Two 68000 cores in the graph | Low | F-49 | Use `rc-m68k` for emitter validation (it is differential-tested against `rc-mc68000`) |
| The spec's "No C compiler" conflicts with this work | High (governance) | F-26 | D1 |
| Published `rc-*` crates differ from the local core | Unknown | P-19 | Pin and compare before backend 1 |
| The `rcdbg` v1 format cannot carry functions or locals | Medium | F-12 | v2 with emulator reader (P-09) |
| Runtime reset paths wrong on real hardware | High | Part 12 | Platform checklist; test in emulator |

### 18.2 Unresolved

- **Whether a HuC6280 external test suite exists** that the project may use. UNKNOWN. Not established in this review.
- **Object-mode bank placement** (G-L1). UNKNOWN; `.bank` is documented for the flat target only.
- **Forward-reference width behaviour** in rcasm 6502 code. Documented, not re-read in code.
- **Whether cc65, vbcc or GCC-m68k are installed** for black-box comparison. UNKNOWN; not checked.
- **Hardware facts marked `[domain]`** need checking against vendor documents before use in ABI or runtime code.

---

## PART 19: Recommended architecture

### 19.1 Summary

```
                 rcb (driver; library use of rcc)
                 |                 |
           rcc (C front end)     rcld (layout, packagers, emulator launch)
           pp -> parse -> sema        |
           -> IR -> lower -> emit     |  one packager per console
                 |                 |  (nes, snes, pcengine, genesis, neogeo, segacd, ...)
           rcasm native text (.s)  -->  rcasm (assembler, one encoder per CPU)
                                        |
                                 RCO1 / RCA1  (obj, lib inputs)
                                        |
                                 image + .map + symbols + .rcdbg
                                        |
                                 emulator: rcd / rcdd  (PC Engine, Genesis, Neo Geo, Sega CD now)
```

### 19.2 Components to build

1. **`rcc` library and CLI** (new crate): preprocessor, parser, sema, IR, lowering, four emitters.
2. **Target table** in `rcc` as data (CPU, widths, pointer sizes, endianness, ABI version), filled in by rcb from rcld's machine.
3. **Runtime sources** per target in `runtime/`.
4. **Platform headers and templates** (rcld templates for C projects).
5. **Tests:** host unit tests, IR corpus, CPU-core conformance tests, emulator scenario tests.

### 19.3 Changes to existing crates

| Crate | Change | Phase |
|---|---|---|
| rcasm | `.line` directive; `.dbyt` fix; 65C816 object tests | Before MVP |
| rc-common | Format version and bank operator (RCO2 or versioned RCO1) | Before banking |
| rcb | `--force` fix; C step; Amiga id; readiness output | Before MVP |
| rcld | Capability table; C project template; doc fixes | During MVP |
| retroclawd-core (`machine`) | 32-bit symbols | Before 68000 RAM debugging |
| retroclawd (emulator) | Alias fix; NES and SNES machines (decision); `.rcdbg` v2 reader | Per decision |

### 19.4 Validation plan

1. **Front end:** unit tests on tokens, parse trees and diagnostics; `file:line: text` messages (CLAUDE.md principle).
2. **IR corpus:** a fixed set of C test programs with expected results, run through a test-only reference interpreter for the IR. The interpreter defines semantics; it is ours, so it is a check on the lowering, not an independent oracle.
3. **CPU-core execution:** generated code runs on the cores (`mos6502`, `w65c816`, `huc6280`, `mc68000` or `m68k`) with a flat test bus; results are compared with the IR interpreter. This is available for all four CPUs without any machine.
4. **External references, where available:** Klaus Dormann's 6502 functional test (already in the core); SingleStepTests for 65C816 and 68000 (env-gated); any HuC6280 suite (UNKNOWN).
5. **Emulator scenarios:** PC Engine, Genesis, Neo Geo and Sega CD through their scenario runners.

---

## PART 20: Proposed console-focused implementation roadmap

Each phase ends with a gate. No phase starts its code until the gate before it is passed.

| Phase | Work | Exit gate |
|---|---|---|
| 0. Prerequisites | P-04 (`.dbyt`), P-05 (`--force`), P-12, P-15, P-17, P-18; P-02 (32-bit symbols, in retroclawd-core) | Tests pass; symbol file with `$FF0584` loads in the emulator |
| 1. Design | ABI documents (68000, HuC6280, 6502, 65C816) drafted; IR draft; four hand-lowered spike programs; test corpus; decisions D1–D6 answered | Owner approves ABI v1 for backend 1 and the IR draft |
| 2. Front end | Preprocessor, parser, sema for the MVP dialect; IR with address spaces; `rcc check` | Front-end corpus passes; diagnostics match the `file:line:` rule |
| 3. Backend 1: 68000 | Emitter, runtime, startup for Genesis; `rcb build` with `.c` sources; `.line` (P-03) | Genesis example runs in the emulator; conformance tests pass on `mc68000` and `m68k`; Level 2 breakpoints by C line |
| 4. Neo Geo and Sega CD | Packager integration; same backend | Neo Geo example runs in the emulator |
| 5. IR freeze | HuC6280 prototype passes the corpus (Part 5.4); IR frozen | Frozen IR version recorded in the architecture docs |
| 6. Backend 2: HuC6280 | PC Engine and PC Engine CD; banks through windows (P-06 done) | PC Engine example runs in the emulator; no bank operator needed for MVP |
| 7. Format bump (if needed) | RCO2 or versioned RCO1 with bank operator (P-08) | Old and new readers tested; `rcld` reads both |
| 8. Backend 3: 6502 | NES; shares 8-bit lowering from phase 6 | NES output verified (needs P-10 for emulator; otherwise CPU-core and C64/Atari oracle only, and this is reported) |
| 9. Backend 4: 65C816 | SNES; far calls with bank operator; object tests (P-07) | Needs P-11 for emulator verification |
| 10. Level 3 debugging | `.rcdbg` v2 and emulator reader (P-09) | Functions and locals shown in the debugger |
| 11. Secondary platforms (after consoles) | C64, Atari 8-bit (6502 backend); Atari ST, Amiga, X68000 (68000 backend); Spectrum, CPC (Z80 backend, secondary) | Each target reports its readiness level (Part 6.4) |

---

## Decisions requiring owner approval

Each decision is one that changes what gets built or who must act. Everything else in this review is either a fact or a recommendation that can be taken without approval.

### D1. Lift the "No C compiler" non-goal

- **Where:** `docs/superpowers/specs/2026-11-23-rcb-toolchain-design.md:36`.
- **Options:**
  - (a) Amend the 2026-11-23 spec in place with a dated amendment.
  - (b) Write a new rcc design spec that supersedes the non-goal, and add a supersession note to the old spec later.
  - (c) Keep rcc outside rcb's scope as a separate project.
- **Trade-offs:** (a) is the smallest edit but rewrites history; (b) keeps the record and needs one more document; (c) avoids the spec change but splits the toolchain, which the spec's own principles argue against.
- **Recommendation:** (b). The spec already says the formats "must not prevent adding a compiler front end later" (F-26), so the design fits the existing direction.
- **Evidence:** F-26; the spec was not modified in this review, as the prompt requires.

### D2. Backend order and the first target

- **Options:** Part 5.5 (A: 68000 first; B: HuC6280 first; C: the owner's listed order, NES first).
- **Trade-offs:** A has the most verified support and an oracle, and serves three consoles; B stresses the IR earliest but has no oracle; C has no emulator for NES.
- **Recommendation:** A, with the HuC6280 prototype before the IR freeze.
- **Evidence:** Part 5 matrix; F-28, F-47, F-48, F-29.

### D3. C dialect and `int` width

- **Options:**
  - (a) `int` 16-bit on every target (recommended; ADR-010).
  - (b) `int` 32-bit on the 68000 and 16-bit elsewhere (faster on 68000; the same C source behaves differently across consoles).
  - (c) `int` 32-bit everywhere (the 6502 pays heavily).
- **Dialect:** C89 plus `//`, mixed declarations, `<stdint>`-style typedefs, and `volatile`; nothing else from C99 until a conformance run.
- **Recommendation:** (a), with C89 plus the listed C99 subset. This keeps the book's examples identical across platforms.
- **Evidence:** Part 7; Part 8.2.

### D4. Output strategy: text first, objects later

- **Options:** (a) C to rcasm text, assembled by rcb (recommended); (b) C to objects directly through the assembler API; (c) own encoders.
- **Trade-offs:** (a) keeps rcasm as the single encoder and gives reviewable output; (b) removes text and escaping work but needs a structured API in rcasm; (c) duplicates the encoders and is rejected by the repo's principles.
- **Recommendation:** (a), with the emitter boundary kept so (b) can come later.
- **Evidence:** F-02, F-05, F-06; ADR-001.

### D5. Three cross-repository changes

- **32-bit symbol table** (retroclawd-core, P-02). Options: widen in place; add a new parser for 32-bit files. Recommendation: widen in place, since no 16-bit file would change meaning. Needed before 68000 RAM debugging and SNES.
- **Emulator flag alias** (P-13). Options: remove the `debug-info` alias from `--show-overlay`; keep it and document. Recommendation: remove it, since it sits next to the flag the spec names.
- **NES and SNES machines** (P-10, P-11). Options: add machines to the emulator (large, separate work); verify NES and SNES output only through CPU cores and external emulators; defer both. Recommendation: defer the decision per console until backend 3 and 4 are scheduled. Nothing before those phases depends on it.
- **`.rcdbg` v2 reader** (P-09). Recommendation: schedule with Phase 10.
- **Evidence:** F-35, F-36, F-37, F-29, F-12. All three repositories are under the same GitHub account (F-58 and remotes), so the owner can make these changes in one pass.

### D6. Object-format policy and ABI sign-off

- **Object format:** Options: (a) keep RCO1 for MVP and version the format before banks (recommended); (b) move to RCO2 now. Recommendation: (a). Changing the format is a breaking change for every reader (F-08, F-10), so it should happen once, when the bank operator is needed.
- **ABI sign-off:** Options: (a) owner signs each ABI document before its backend starts (recommended); (b) rcc defines ABIs and the owner reviews later. ABIs are hard to change once objects exist, and they are the main interface between rcc and hand-written assembly.
- **Evidence:** Part 8, Part 10, ADR-004, ADR-006.

---

## Limits of this review

- Nothing was built, run or tested. Findings are from reading source at the cited lines.
- Items marked `[domain]` are general hardware knowledge, not checked against a repository.
- The published `rc-*` crates were not compared with the local `retroclawd-core` checkout (P-19).
- Phase 1's "not re-checked" items are listed in Part 2 and were not all re-read.
- GitHub state was read at the time of this review.
