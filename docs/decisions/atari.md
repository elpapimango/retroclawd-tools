# Atari 8-bit decisions

- **rcdisk has no Atari DOS (DOS 2.x / MyDOS) file system; `.atr` is sector-level only (`add --sector`).** Reason: programs are built as `.xex` or `.car`, which the emulator loads directly; a DOS file system would be a new format with several incompatible variants.
- **rcsnap `.car` handles 8K and 16K cartridges only for raw to `.car`.** Reason: banked cartridge types need the type chosen by the user, and `parse_raw` offers no way to ask.
- **rctape `.cas` is read, validated and extracted, not written by rcld.** Reason: Atari programs are `.xex`; a tape needs a boot loader the owner has not specified.
- **rcasset bitmap/player-missile conversion: deferred.** Reason: listed as not done in `docs/rcasset.md`.
