# SNES decisions

- **The emulator has no SNES machine; recorded, not built.** Reason: tracked separately by the owner. rcb, rcld, rcasm (65816, SPC700) and rcasset already target it.
- **rcsnap and rcdisk: not applicable.** Reason: the SNES medium is the ROM that rcld writes.
- **rcrom does not inspect SNES headers; recorded, not built.** Reason: rcld writes and tests the header (`nes_snes.rs`), and rcrom covers Mega Drive and PC Engine images only (`docs/rcrom.md`).
