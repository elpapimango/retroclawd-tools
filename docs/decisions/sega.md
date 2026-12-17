# Sega (Genesis, Mega-CD) decisions

- **rcasset covers Genesis tiles (`md4`) and palettes; sprites and tile maps are deferred.** Reason: listed as not done in `docs/rcasset.md`.
- **Mega-CD discs are made by rcld (`.iso`) and packed by rcchd; there is no Mega-CD-specific check in rcchd.** Reason: the CD container is generic.
- **Master System and Game Gear cartridges are made without a mapper (32 or 48 KiB).** Reason: no project needs banking yet.
- **rcsnap has no Master System or Game Gear states.** Reason: the emulator reads no public state format for these machines.
- **The TMR SEGA header names 32 KiB even in a 48 KiB image.** Reason: the 48 KiB size code is listed as faulty in the BIOS (SMS Power, Development/ROMHeader).
