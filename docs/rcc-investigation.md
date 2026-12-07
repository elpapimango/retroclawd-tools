# rcc investigation

Date: 2026-12-07. Status: investigation only. No source was changed, nothing was built or run.

Scope: the retroclawd-tools workspace (`retroclawd-tools`) and the emulator (`retroclawd`), read as local checkouts. `retroclawd-core` is not checked out under that name. Its sources are in the emulator's `shared/crates`, and the tools resolve the `rc-*` crates from crates.io (`Cargo.lock`).

Labels: **V** = verified by reading the source. **A** = reported by a read-only survey agent and not re-read. **I** = inferred. **U** = unknown.

## Part 1: Workspace inventory

- **V** Twelve workspace members (`Cargo.toml:3`): rc-common, rcasm, rcdis, rcdisk, rcchd, rctape, rcsnap, rcld, rcar, rcb, rcasset, rcrom. `CLAUDE.md` omits rcb, rcasset and rcrom.
- **V** Edition 2024, version 0.6.4, shared `workspace.package`.
- **V** Core crates are mapped by short name in `workspace.dependencies` (`Cargo.toml:9-40`) to `rc-*` crates.io packages.
- **V** `.cargo.off/config.toml` is a disabled `[patch]` that points at `C:/Users/matti/...`, another user's path. It cannot be used as-is.
- **V** `#![forbid(unsafe_code)]` appears only in `rcrom/src/lib.rs`. The design spec asks for it in new crates.
- **V** CI (`.github/workflows/ci.yml`) runs `fmt --check`, `clippy -D warnings`, `test --workspace`, and a release build on Ubuntu, Windows and macOS. Its artifact list omits rcb, rcar, rcchd and rcasset. The fuzz targets in `fuzz/` (`rco_decode`, `rca_decode`, `rcasm_object`, and others) are not run.
- **V** ROM-backed and emulator tests skip unless `RC_ROMS` is set, so CI never runs them.

## Part 2: Dependency diagram

```
rc-common        obj (RCO1/RCA1), dbg (.rcdbg), json, prg, Diag, write_file
 ├─ rcasm        ── rc-z80, rc-mos6502, rc-m68k, rc-mc68000, rc-huc6280, rc-w65c816, rc-spc700, rc-machine
 │   ├─ rcld     ── rcdisk, rctape, rcsnap, rc-atari-media, rc-c64-cartridge, rc-ines, rc-sfc, rc-amiga, rc-x68k
 │   │   └─ rcb  (also rc-common)
 │   └─ rcar     (A: consumes rcasm's API)
 ├─ rcdis        (disassemblers of the same cores)
 └─ rcdisk, rctape, rcsnap, rcchd (rc-chd), rcasset (png), rcrom
```

- **V** Core-crate usage counts from grep: rcasm uses `m68k::` 51 times and `mos6502::` 11 times; rcld uses `m68k::` 22 times.

## Part 3: Existing functionality rcc can reuse

- **V** `rc_common::obj::{Object, Archive}`: `encode` and `decode` for `.rco` and `.rca`. The readers are hardened against hostile input.
- **V** `rc_common::dbg::DebugInfo`: the `.rcdbg` text format, with `add_line`, `line_at` and `address_of`.
- **A** `rcasm::assemble`, `assemble_object` (returns `Object`), `flat_image`, `prg_image`, `symbols_text`, `listing_text`, `debug_info`.
- **A** `rcasm::Options` (cpu, defines, include dirs, syntax) and a `Files` trait, so in-memory runtime files are possible.
- **V** `rcld::link::link_with` with `Rule`, `RegionSpec` and `LinkOptions` (`track_addresses`).
- **V** `rcld::layout::Machine` and `layout::parse`.
- **V** `rcb::kits` (hardware include files) and `rcb::templates`.
- **V** `rc_common::{parse_number, Diag, write_file}`.

## Part 4: Existing functionality needing extension

- **A** rcasm has no `.file` or `.line` directives. It has no macros in the 68000 module. `.cpu 68000` is rejected, so the 68000 is reached through its own API.
- **V** rcasm `.dbyt` bug: the `"dbyt"` arm (`asm.rs:1255-1273`) calls `eval_data` and `emit` but never `object_data`. The `.byte` and `.word` arms do call it (`asm.rs:1230`, `1301`). A label operand in object mode gets no relocation.
- **V** rcld dispatch is hardcoded: `rcld::build` in `lib.rs`, `cpu_of` (`lib.rs:110`), and `emit` with `can_make` (`emit.rs:436`).
- **V** rcb `sources` globs match only assembly, and there is no compile step.
- **V** `rcb build --force` is ignored. `build()` ends with `let _ = force;` and always calls `write_file(..., true)`. This contradicts the repo's "never overwrite without `--force`" rule.
- **A** Emulator debugger and symbol limits: see Part 9.

## Part 5: New compiler functionality required

- A C front end: preprocessor, parser, type system with sized integers, and semantic checks.
- An IR and per-CPU code generation: a register or stack model, a calling convention, and zero-page allocation for the 6502.
- A runtime library: startup code per machine, multiply and divide, and I/O shims, built as `.rca`.
- Object conventions: section names that rcld's rules can place (`CODE`, `DATA`, `BSS`, zero page).
- Debug line emission to `.rcdbg`.
- rcb integration: `.c` sources and a build step.
- Tests: black-box or differential only. cc65 and vasm are references for behaviour, not sources of code.

## Part 6: Object format compatibility

**V** The format in `obj.rs` matches `docs/formats.md`:

- **Sections**: name, bss, zero page, fixed address, alignment, size, bytes.
- **Symbols**: label, constant or import; global and zero-page flags; a section index for labels.
- **Relocations**: absolute, or relative (the value minus the instruction address plus a bias). Width is 1 to 4 bytes, with a big-endian flag. The value is an expression tree over symbol indices, with `<` and `>` for low and high bytes.
- **Archives**: `RCA1`, with an index that the reader checks against its members.

**Assessment**: sufficient to start for 8-bit and 68000 code generation. Gaps:

1. **No version field** beyond the `RCO1` magic. Readers reject unknown flag bits (`obj.rs:382`, `416`, `466`), so any new flag is a breaking change. Adding one needs `RCO2`, or a version byte.
2. **No weak or common symbols** (needed for tentative definitions), no symbol size, no COMDAT groups.
3. **`cpu` is a free string** with no ABI or calling-convention tag. `link.rs:260` only checks that the strings match.
4. **Documentation gaps**: `formats.md` lists four CPU names, but `Cpu::name` also produces `65816` and `spc700` (`cpu.rs:45-53`). `obj.rs:135` repeats the four-name list.
5. **U** 65816 and SPC700 object output is untested. No test covers it.

## Part 7: Platform discovery

Tools-side machine list (**V**, `rcld/src/layout.rs:37`, `rcb/src/lib.rs:56-73`):

| Machine | rcb emulator id | Id in emulator | CPU (rcld) | Outputs (`can_make`) |
|---|---|---|---|---|
| C64 | c64 | yes (A) | 6502 | .prg .d64 .d81 .crt .bin |
| Atari | atari-800xl | yes (A) | 6502 | .xex .car .bin |
| Spectrum | zx-spectrum | yes (A) | Z80 | .tap .tzx .sna .z80 .szx .dsk .bin |
| Cpc | cpc6128 | yes (A) | Z80 | .dsk .bin |
| AtariSt | atari-st | yes (A) | 68000 | .prg |
| PcEngine | pcengine | **no** (V: no hits in the emulator) | HuC6280 | .pce |
| PcEngineCd | pcengine-cd | **no** (V) | HuC6280 | .iso |
| Nes | none | no | 6502 | .nes |
| Snes | none | no | 65816 | .sfc |
| Amiga | none | no | 68000 | .exe .adf |
| X68000 | none | no | 68000 | .x |
| Genesis, NeoGeo, SegaCd | genesis, neogeo, segacd | yes (A) | 68000 | various |

- **V** Readiness mismatch: `rcb` maps PC Engine to emulator id `pcengine`, which the emulator does not have. `rcb run` on a PC Engine project would fail at the emulator. The `rcb` tests cover build, not run.
- **V** Recognition is closed. Three hardcoded lists (rcld `Machine`, `rcb::machines()`, and rcld's `cpu_of` and `emit`) must agree.
- **A** Emulator side: plugins are discovered at runtime (`plugin_bridge.rs`), the registry is a `HashMap`, and `MachineProfile` and `CpuFamily` (protocol v11) describe each machine. There is no global enum, and the tools cannot read this without the emulator installed.
- **Recommendation**: keep the tools' closed list as the single registry. Add a CPU, ABI and readiness table beside `can_make`. Keep `rcb::machines()` as the only emulator-id map. Do not couple the tools to runtime plugin discovery, because the spec requires independence.

## Part 8: Assembler and linker integration

- **V** rcc can emit rcasm native-syntax text and call `assemble_object(name, text, &Options{cpu,..}, &files)?.encode()`. rcld consumes `src` inputs (assembled during link) or `obj` inputs (`rcld/src/lib.rs:199-301`).
- **A** In object mode use `.segment "CODE"`, `.import` and `.export`. Do not emit `.org`, which is an error there.
- **A** 6502 forward references default to 16-bit operands. Emit explicit zero-page forms.
- **A** Avoid C identifiers that collide with mnemonics or bare directives (`asm.rs:471-473`).
- **V** The linker pulls archive members in by undefined names. Zero-page segments need an explicit rule (`link.rs`).
- **V** The linker has no stack, heap or start-symbol concept. Those come from segment rules.
- The `.dbyt` bug (Part 4) must be fixed or avoided.

## Part 9: Debugging compatibility

- **V** The emulator debugger lives in `apps/retroclawd`, not `crates/plugins`. Its routes (`debuggers/ui.rs`) cover: pause, resume, step, step-over and backstep; address breakpoints with conditions; port breakpoints; watches; poke; memory and disassembly windows; assemble (no 68000 assembler, `debugger.rs:950`); and save and load state.
- **V** Symbols: `SymbolTable::parse` reads `NAME = $hex`, EQU, map files and VICE `al` lines. The table is `BTreeMap<u16, String>` and annotates disassembly. There is no symbol endpoint, and the expression evaluator does not resolve names.
- **V** 16-bit limit: `symbols.rs:289-291` rejects any address above `0xFFFF`. rcasm's 68000 symbol file writes `${:06X}` (`m68k.rs:2574`), so Atari ST, Genesis and Neo Geo symbol files with high addresses will not load. **A** The `Machine` trait uses `u64`, while `MemoryBus` uses `u16` (`memory.rs:11`).
- **V** No source-line support in the emulator. Searches for `rcdbg`, `source-info`, `source_line` and `file:line` find nothing.
- **V** `rcdd` is not in either repository. `rcb` only names it (`rcb/src/main.rs:90`).
- **V** Docs ahead of code: `docs/rcb.md:36-46` describes `rcdd --source-info`, `source_line`, `/api/breakpoint/source`, `/api/step-line`, and zrcp `step-line`. None of these exist in the emulator on the refs fetched. An unmerged "PR #4" may exist (**U**).
- **V** The `.rcdbg` format expresses file, line, symbol, base and anchor. It cannot express function extents, locals, types or scopes.
- **A** No frame or unwind information, so stack inspection is limited to registers.
- **Required extensions**: an emulator reader for `.rcdbg`; line-to-address and address-to-line endpoints; symbols wider than 16 bits; and function and local records. The last needs a format version bump, because the parser rejects unknown records and versions.

## Part 10: CPU backends

- **A** The cores are concrete structs with a bus trait: `mos6502::Cpu`, `z80::Cpu`, and the 68000 `Cpu` (`d`, `a`, `usp`, `ssp`, `pc`). They execute code and count cycles. They do not describe code generation.
- **A** Reusable metadata: 6502 `disassemble::{Mode, opcode_info, assemble_one}`; Z80 `disassemble_at` and `assemble_one_at` (its tables are private); the 68000 `OPCODES` public static pattern table (`opcodes.rs:222`) with `find`. rcasm already depends on these crates.
- **V** rcasm builds its Z80, HuC6280, 65816 and SPC700 encoders by enumerating the disassemblers (`cpu.rs:370-466`). The 6502 encoder comes from `assemble_one`. The 68000 encoder is hand-written and checked against the core's decoder (`m68k.rs:817-855`).
- **Conclusion**: reuse this metadata as a correctness oracle and for encoding. Do not treat the emulator cores as code-generation backends.

## Part 11: Architectural risks, ranked

1. **High**: The source-level debugging path described in the docs does not exist. rcc debugging needs an emulator-side reader, or it should be scoped to symbols until one exists. This is cross-repository work.
2. **High, for 68000 targets**: 16-bit symbols and memory bus. This blocks symbol-based debugging on ST, Genesis and Neo Geo.
3. **High, governance**: `docs/superpowers/specs/2026-11-23-rcb-toolchain-design.md` lists "No C compiler (decided: assembly only)" as a non-goal. The owner must reverse it before rcc is in scope.
4. **Medium**: Object format lock-in. Unknown flags are rejected, and the format has no ABI tag.
5. **Medium**: The platform lists already disagree (PC Engine).
6. **Medium**: 8-bit codegen depends on textual zero-page selection. 65816 and SPC700 object output is untested.
7. **Medium**: The rcasm `.dbyt` label relocation bug. Stale docs: `obj.rs:135`, and `rcld/src/lib.rs:3`, which says "There are no object files" and contradicts `link.rs`.
8. **Medium**: CI gaps. Emulator tests are skipped, rcb is not in the artifacts, and fuzzing is not run.
9. **Low to medium**: `rcb build --force` is ignored, against the stated overwrite rule.
10. **Low**: The dev environment is fragile. `.cargo.off` points at another user's path, and the local `shared/` sources may differ from the published `rc-*` versions (**U**).

## Part 12: Recommended architectural decisions

**D1. Architecture.** Options: (a) C to assembly text to rcasm; (b) C to IR to rcasm native text, assembled with `assemble_object`; (c) C to `obj::Object` directly; (d) own encoders.
- **Recommend (b)**: a new `rcc` library crate with a front end and IR. Backends emit native-syntax text, assembled through rcasm. rcasm stays the only encoder, which follows the repo's "extend the crates, not the tools" principle. The output is reviewable. The costs are slower output and careful identifier escaping. Option (c) can come later.

**D2. rcb integration.** Options: a library dependency, as rcb already uses for rcld, or a subprocess.
- **Recommend a library dependency**, with `.c` sources and a compile step in rcb.

**D3. Platform discovery.** Options: keep a closed list in the tools, or derive the list from runtime emulator plugins.
- **Recommend the closed list** in `rcld::layout::Machine`, with a CPU, ABI and readiness table beside `can_make`. `rcb::machines()` stays the only emulator-id map. Fix the PC Engine mismatch first. Runtime discovery would violate the spec's independence constraint.

**D4. First backend.** Options:
- **Z80** (Spectrum, CPC): both recognized and emulator-ready; rcasm object output verified; simplest register file and ABI.
- **6502** (C64, Atari): emulator-ready, but the zero-page ABI is hard.
- **68000** (Genesis, Neo Geo, Mega-CD, ST): the best fit for C (32-bit int, many registers), but blocked by the symbol-width and debugging issues in Part 9.
- **Recommend Z80 first**, then 68000 after the symbol widening.

**D5. Debug information.** Phase 1: emit `.rcdbg` lines (`file`, `line`, `sym`) from C sources. The format already supports them. Phase 2: an `rcdbg` version 2 with function, local and type records. This needs an emulator reader, which is the owner's decision.

**D6. Object format.** Keep `RCO1` for the first release. Any new flag (common, weak, size, ABI tag) requires `RCO2` or a version byte, because readers reject unknown bits.

**D7. Runtime library.** Write it as in-tree rcasm native assembly, built to `.rca` with rcar. Per-machine startup code goes in rcld templates.

**D8. Prerequisite fixes** before starting rcc: `rcb build --force`, the `.dbyt` relocation bug, the stale docs, and the CI artifact list.

## Part 13: Questions requiring owner input

1. Will the "No C compiler" non-goal in the design spec be reversed? Without that, rcc is out of scope.
2. First target: Z80 (Spectrum, CPC), 6502 (C64, Atari) or 68000 (Genesis, ST)? Recommendation: Z80.
3. C scope: which standard (a C89 subset or C99)? Integer widths on 8-bit targets (16-bit `int`?), floating point, structs and unions, and a preprocessor?
4. ABI and calling convention: who decides them per target, and where are they documented?
5. Emulator changes: are a 32-bit bus and symbols, an `.rcdbg` reader, and source-line endpoints in scope? Is the emulator owned by the same person? Does an unmerged "PR #4" exist?
6. Should `rcb build --force` be fixed as part of this work?
7. PC Engine: is `pcengine` meant to be in the emulator now? Right now rcb says it is.

## Limits

- Nothing was built or run, so there is no compile-level verification.
- `retroclawd-core` was inspected in the emulator's `shared/crates`, not in the crates.io versions the tools actually resolve.
- Items marked **A** were reported by survey agents. The key ones were re-checked by hand: the `.dbyt` bug, the 16-bit symbol limit, the missing PC Engine id, and the absence of `rcdd` and source-line support.
