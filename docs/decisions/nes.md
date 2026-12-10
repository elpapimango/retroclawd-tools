# NES decisions

- **The emulator has no NES machine; recorded, not built.** Reason: tracked separately by the owner. rcb, rcld, rcasm and rcasset already target the NES, so images build and can run elsewhere via `[run] args`.
- **rcsnap and rcdisk: not applicable.** Reason: the NES medium is the iNES ROM that rcld writes.
- **rcrom does not inspect iNES headers; recorded, not built.** Reason: rcld writes and tests the header, and rcrom covers Mega Drive and PC Engine images only (`docs/rcrom.md`); add it when an emulator NES machine exists.
