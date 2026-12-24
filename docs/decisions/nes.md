# NES decisions

- **`rcb run` starts `nintendo-nes`.** Reason: the emulator has the machine since 2026-12; the template's image runs there (checked 2026-12-24).
- **rcsnap and rcdisk: not applicable.** Reason: the NES medium is the iNES ROM that rcld writes.
- **rcrom shows iNES and NES 2.0 headers and does not change them.** Reason: the header has no checksum to repair.
