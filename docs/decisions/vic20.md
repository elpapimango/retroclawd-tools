# VIC-20 decisions

- **rcsnap: raw cartridge blocks (`.20 .40 .60 .a0 .b0`) are not applicable.** Reason: they are plain ROM images with no container, so there is nothing to parse or convert (`vic20-cartridge` says it is not C64 CRT).
- **rcld writes `.prg`, `.d64` and `.bin`, not a cartridge image.** Reason: the template and the emulator media paths are program and disk; a raw cartridge is `.bin` at the block address.
- **rcasset bitmap/character conversion: deferred.** Reason: see `docs/decisions/commodore.md`.
- **`rcb run vic20` starts the program with `--run` (2026-12-11; needs a retroclawd with the VIC-20 `run` option).** The text below is why it was open on 2026-12-10, kept for the reason: **`rcb run vic20` did not start the program.** Reason: `rcb run` passes `--program`, and `rcd` jumps to the PRG's load address, which holds the BASIC `SYS` line, so the machine crashes into the KERNAL (black screen). The VIC-20 family has no `--run` option (the C64 and C128 do). The `.prg` itself is right: from a `.d64` with `--true-drive`, typed `LOAD"T",8` then `RUN` runs it. The fix belongs in retroclawd (a `run` option for `vic20-family`, `TODO.md`).
