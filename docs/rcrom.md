# rcrom

Look inside Mega Drive, PC Engine, Master System / Game Gear, NES, SNES, Game Boy and Atari console ROM images, and fix those with a checksum.

```
rcrom info game.md          # header: titles, serial, region, ranges, SRAM, checksum (ok / differs)
rcrom info game.smd         # an interleaved .smd is shown de-interleaved
rcrom fix game.md [-o out.md] [--rom-end] [--force]
rcrom convert game.smd game.md      # .smd -> plain ROM
rcrom convert game.md game.smd      # plain ROM -> .smd
rcrom info game.pce         # size, banks, copier header, reset vector
rcrom info game.nes         # iNES / NES 2.0: mapper, PRG and CHR sizes, mirroring, battery
rcrom info game.sfc         # SNES: title, mapping, sizes
rcrom strip game.pce out.pce        # remove a 512-byte copier header
```

`--json` works with every command: [ai-usage.md](ai-usage.md) describes the document and its codes.

The kind of a file is decided by its content (`SEGA` at `$100`, the `.smd` header bytes `$AA $BB`), then by its extension.

## Atari 2600, 5200, 7800 and Lynx

`info` shows an `.a78` or `.lnx` header, a `BS93` program's load address, or the size and start address of a bare
cartridge. `strip` removes an `.a78` or `.lnx` header; `wrap ROM OUT.a78|OUT.lnx` adds one, new (`--title`, `--pal`)
or copied from another file (`--header-from`). Nothing changes the ROM's bytes.

## Master System and Game Gear

`info` shows the `TMR SEGA` header (where it is, product code, version, region) and whether its checksum matches the data;
`fix` writes the right one. The export Master System BIOS refuses a cartridge whose checksum is wrong; Japanese releases,
many Brazilian ones and Game Gear cartridges often carry a wrong one and never meet a BIOS that looks.

## Game Boy and Game Boy Color

`info` shows the header (title, console, board, ROM and RAM size, version) and whether the logo and the two checksums are right; `fix` writes the
checksums. The console's boot ROM refuses a wrong logo or header checksum; nothing tests the checksum of the whole ROM.

## Mega Drive (and 32X)

A 32X cartridge has the same header; `info` also shows its second one at `$3C0` (the SH-2 program's place, length and starts).

The header is 256 bytes at `$100`. The checksum (`$18E`) is the sum modulo 65536 of the big-endian words from `$200` to the ROM end the header
gives (`$1A4`), or to the end of the file when that end is outside it. `fix` writes it (in place without `-o`, which keeps the file's name; a copy with
`-o`). `--rom-end` also sets the header's ROM end to the last byte of the file. An `.smd` input is fixed de-interleaved and written back interleaved.

A Super Magic Drive file is a 512-byte header (byte 1 `$03`, bytes 8-9 `$AA $BB`) and 16 KiB blocks, each holding the odd bytes of the block's ROM in its first
half and the even bytes in its second.

## PC Engine

A HuCard image is a multiple of 8 KiB; some dumps carry a 512-byte copier header in front, which `strip` removes. `info` shows the reset vector (the last two
bytes of the first bank, little endian, which must lie in `$E000-$FFFF`).

Layout facts are the public documentation recalled (`[H]`); nothing was read from another emulator's source.
