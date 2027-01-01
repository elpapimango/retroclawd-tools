# MSX and ColecoVision decisions (2026-12-31)

- **`rcld` writes cartridges of 16 and 32 KiB with a header it makes; no bank chips.** Reason: the emulator's own guess of the bank chip has no game to be checked with yet.
- **ColecoVision: the header starts the program at once (`55 AA`), its vectors return.** Reason: a program that wants the title screen or an interrupt writes its own 36 bytes at `$8000`.
- **rctape: MSX files on the host have the disk's first byte (`$FE` with three addresses, `$FF`).** Reason: a `.cas` cannot say how long a program is, and these headers are what MSX disks use.
- **rctape: a program's length on the tape is found by its line links.** Reason: the image pads every block to eight bytes with zeros, which cannot be told from the program's own.
- **rcdisk: not applicable to the MSX.** Reason: the emulator has no MSX disk drive.
- **rcrom, rcsnap: not applicable.** Reason: the images are plain ROM with no container; the headers are the program's own.
- **rcasset: missing.** Reason: the TMS9918A's patterns are not written yet for any of its machines (`docs/decisions/sega.md`).

Checked: tapes written by `rctape add` load in the emulator with the original BIOS by `BLOAD`, `CLOAD` and `LOAD`.
Both templates' programs run in the emulator, and their disassembly assembles to the same bytes.
