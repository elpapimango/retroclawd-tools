# Sega (Genesis, Mega-CD) decisions

- **rcasset covers Genesis tiles (`md4`) and palettes; sprites and tile maps are deferred.** Reason: listed as not done in `docs/rcasset.md`.
- **Mega-CD discs are made by rcld (`.iso`) and packed by rcchd; there is no Mega-CD-specific check in rcchd.** Reason: the CD container is generic.
- **Master System and Game Gear cartridges are made without a mapper (32 or 48 KiB).** Reason: no project needs banking yet.
- **rcsnap has no Master System or Game Gear states.** Reason: the emulator reads no public state format for these machines.
- **The TMR SEGA header names 32 KiB even in a 48 KiB image.** Reason: the 48 KiB size code is listed as faulty in the BIOS (SMS Power, Development/ROMHeader).
- **No SG-1000 or SC-3000 target in rcb, rcld, rcasset, rcsnap or rcrom.** Reason: no project needs one; the cartridge is a plain Z80 image with no header, so `rcasm -f bin` makes one, and the Master System layout does not fit (its header, and mode 4 graphics the TMS9918A does not have).
