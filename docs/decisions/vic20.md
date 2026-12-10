# VIC-20 decisions

- **rcsnap: raw cartridge blocks (`.20 .40 .60 .a0 .b0`) are not applicable.** Reason: they are plain ROM images with no container, so there is nothing to parse or convert (`vic20-cartridge` says it is not C64 CRT).
- **rcld writes `.prg`, `.d64` and `.bin`, not a cartridge image.** Reason: the template and the emulator media paths are program and disk; a raw cartridge is `.bin` at the block address.
- **rcasset bitmap/character conversion: deferred.** Reason: see `docs/decisions/commodore.md`.
