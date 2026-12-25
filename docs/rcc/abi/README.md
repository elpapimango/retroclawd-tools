# rcc ABI documents (planned)

rcc is planned and not built. These files record the ABI document each CPU family needs. All are **PLANNED**, none
is signed off, and no backend exists (`docs/rcc-architecture-review.md`, Parts 8 and 19).

| File | CPU | Machines | Backend order in the review |
|---|---|---|---|
| `abi-68000.md` | 68000 / 68020 | Genesis, Mega-CD, Neo Geo, Atari ST, Amiga, X68000 | 1 (Genesis and Neo Geo) |
| `abi-huc6280.md` | HuC6280 | PC Engine, PC Engine CD | 2 |
| `abi-6502.md` | 6502 / 8502 | NES, C64, VIC-20, C128, Atari 8-bit | 3 (NES) |
| `abi-65816.md` | 65C816 | SNES | 4 |
| `abi-sh2.md` | SH-2 | 32X (the two SH-2s; its 68000 uses `abi-68000.md`) | not in the review |
| `abi-z80.md` | Z80 | ZX81, Spectrum, CPC | not in the review |
