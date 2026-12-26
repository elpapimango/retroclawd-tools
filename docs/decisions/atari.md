# Atari 8-bit and console decisions

- **rcdisk has no Atari DOS (DOS 2.x / MyDOS) file system; `.atr` is sector-level only (`add --sector`).** Reason: programs are built as `.xex` or `.car`, which the emulator loads directly; a DOS file system would be a new format with several incompatible variants.
- **rcsnap `.car` handles 8K and 16K cartridges only for raw to `.car`.** Reason: banked cartridge types need the type chosen by the user, and `parse_raw` offers no way to ask.
- **rctape `.cas` is read, validated and extracted, not written by rcld.** Reason: Atari programs are `.xex`; a tape needs a boot loader the owner has not specified.
- **rcasset bitmap/player-missile conversion: deferred.** Reason: listed as not done in `docs/rcasset.md`.

## 2600, 5200, 7800, Lynx

- **rcld writes unbanked 2600 (2/4 KiB), 5200 (32 KiB) and 7800 (16-48 KiB) cartridges only.** Reason: each bank-switching scheme needs its own layout rules; banked images are still read, inspected and disassembled.
- **rcld writes Lynx programs as `BS93` `.o`, not bootable `.lnx` cartridges.** Reason: blocked: the boot ROM only starts a cartridge with an encrypted, signed loader, and writing one here would mean copying somebody's loader. `rcrom wrap` puts an `.lnx` header on a ROM that has its loader.
- **rcdisk, rctape and rcsnap do not apply to the four consoles.** Reason: they take cartridges only; headers are `rcrom`'s.
- **rcasset graphics conversion for TIA, MARIA and Suzy formats: not done.** Reason: each is a different display-list or sprite format with no asset in hand to convert.
- **The Lynx CPU is `65sc02` in rcasm and rcdis, without the Rockwell bit instructions, `WAI` and `STP`.** Reason: the Lynx's 65SC02 lacks them.
