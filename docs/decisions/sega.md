# Sega (Genesis, Mega-CD, 32X) decisions

- **rcasset covers Genesis tiles (`md4`) and palettes; sprites and tile maps are deferred.** Reason: listed as not done in `docs/rcasset.md`.
- **Mega-CD discs are made by rcld (`.iso`) and packed by rcchd; there is no Mega-CD-specific check in rcchd.** Reason: the CD container is generic.
- **Master System and Game Gear cartridges are made without a mapper (32 or 48 KiB).** Reason: no project needs banking yet.
- **rcsnap has no Master System or Game Gear states.** Reason: the emulator reads no public state format for these machines.
- **The TMR SEGA header names 32 KiB even in a 48 KiB image.** Reason: the 48 KiB size code is listed as faulty in the BIOS (SMS Power, Development/ROMHeader).
- **No SG-1000 or SC-3000 target in rcb, rcld, rcasset, rcsnap or rcrom.** Reason: no project needs one; the cartridge is a plain Z80 image with no header, so `rcasm -f bin` makes one, and the Master System layout does not fit (its header, and mode 4 graphics the TMS9918A does not have).
- **32X: an SH-2 source is one with a `.cpu sh2` line; there is no key for it in the layout.** Reason: a project's sources are one list (globs), and a file for one processor never makes sense for the other.
- **32X: the SH-2 has no object form (`rcasm -f obj`, rcld `src`).** Reason: branches and `mov.l label,rn` are PC-relative with 8 and 12 bits, which the object format has no relocation for; one program of all sources needs none.
- **32X: rcasset converts neither the packed-pixel and direct-colour pictures nor the BGR555 palette.** Reason: the frame buffer is bytes (or words) in reading order, which `.incbin` of raw pixels gives; no project needs more yet.
- **32X: Sega's initial program and security code (`$3F0-$7FF`) comes from a cartridge of the user's (`options.security`).** Reason: it is Sega's; the same rule as for the Mega-CD.
- **32X with a Mega-CD disc (a 32X CD game) has no target.** Reason: the emulator's `sega-32x` has no Mega-CD.
