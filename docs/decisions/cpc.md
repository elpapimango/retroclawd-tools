# Amstrad CPC decisions

- **rctape `.cdt` is written by `rctape` (`add`, `convert`, `split`), not by rcld.** Reason: rcld's CPC target is `.dsk`, the medium the emulator and the template use; `rctape add game.cdt game.bin` puts its output on a tape with the firmware's records (2026-12-24, on the owner's wish).
- **`rctape add` writes the normal speed (`SPEED WRITE 0`), with no option for another.** Reason: it is what the firmware's `SAVE` was seen to write, and the most forgiving one on a real cassette.
- **rctape does not check `.cdt` CRCs.** Reason: a wrong CRC does not change what a list or round trip shows; checking is a later addition if `validate` is wanted for CPC.
- **rcld has no `.cpr` (CPC Plus / GX4000 cartridge) output.** Reason: rcsnap converts raw 16K pages to `.cpr`, which covers building one from a binary; no machine manifest or template for the Plus exists.
- **rcasset bitmap modes (mode 0/1/2, 27-colour palette): deferred.** Reason: listed as not done in `docs/rcasset.md`; no template uses them.
