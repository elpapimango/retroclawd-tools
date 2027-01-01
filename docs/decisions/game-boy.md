# Game Boy decisions (2026-12-31)

- **`rcasm` builds its SM83 encoder from `rc-sm83`'s disassembler, as the Z80's.** Reason: one source of truth for instructions; the tests add opcodes from the published table, so the disassembler is not its own judge.
- **Both `(hl)` and RGBDS's `[hl]`, and `hli`/`hld`, are read.** Reason: most published Game Boy sources are written for RGBDS; its directives are not supported.
- **`ld a,($ff44)` stays the three-byte instruction; `ldh` is the short one.** Reason: an assembler that picks the form itself changes timings nobody asked for.
- **`rcld` writes 32 KiB cartridges without a bank chip.** Reason: as for the MSX, no larger program is at hand to check it with; `cart_type` and `ram_size` set the header for a board with RAM.
- **The header holds the logo.** Reason: the console's boot ROM starts no cartridge without it, and every Game Boy tool writes it.
- **`gameboy-color` sets the flag `$80` (runs on both consoles), not `$C0`.** Reason: the boot ROM treats them alike; a program that refuses the older console does so itself.
- **rcasset: missing.** Reason: the two-bit tiles are not written yet.
- **rcc: no backend planned.** Reason: the architecture review proposes none for the Z80's relatives.

Checked: both templates' programs run in the emulator and their disassembly assembles to the same bytes.
