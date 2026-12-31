# PET decisions (2026-12-31)

- **One machine `pet` for the 40-column models and the 8032.** Reason: BASIC starts at `$0401` on all of them; only the screen's width differs.
- **rcsnap: not applicable.** Reason: the emulator takes no PET cartridge or snapshot format.
- **rcasset: missing.** Reason: see `docs/decisions/commodore.md`.

Checked: the template's program runs in `rcd commodore-pet` from BASIC's `RUN`, and its disassembly assembles to the same bytes.
