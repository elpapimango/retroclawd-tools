# MSX and ColecoVision decisions (2026-12-31)

- **`rcld` writes cartridges of 16 and 32 KiB with a header it makes; no bank chips.** Reason: the emulator's own guess of the bank chip has no game to be checked with yet.
- **ColecoVision: the header starts the program at once (`55 AA`), its vectors return.** Reason: a program that wants the title screen or an interrupt writes its own 36 bytes at `$8000`.
- **rctape: MSX `.cas` missing.** Reason: the format crate is in the emulator and not published (retroclawd issue 372).
- **rcdisk: not applicable to the MSX.** Reason: the emulator has no MSX disk drive.
- **rcrom, rcsnap: not applicable.** Reason: the images are plain ROM with no container; the headers are the program's own.
- **rcasset: missing.** Reason: the TMS9918A's patterns are not written yet for any of its machines (`docs/decisions/sega.md`).

Checked: both templates' programs run in the emulator, and their disassembly assembles to the same bytes.
