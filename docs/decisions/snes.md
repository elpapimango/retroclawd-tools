# SNES decisions

- **`rcb run` starts `nintendo-snes`.** Reason: the emulator has the machine since 2026-12; the template's image runs there (checked 2026-12-24).
- **rcsnap and rcdisk: not applicable.** Reason: the SNES medium is the ROM that rcld writes.
- **rcrom shows the SNES header and does not repair it.** Reason: rcld writes and tests the header (`nes_snes.rs`) of what is made here, and nobody has asked for a repair of other images.
