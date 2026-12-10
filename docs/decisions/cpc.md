# Amstrad CPC decisions

- **rctape `.cdt` is written only by `rctape convert`/`split`, not by rcld.** Reason: rcld's CPC target is `.dsk`, the medium the emulator and the template use; a tape output needs the CPC firmware's loader headers and the owner's wish.
- **rctape does not check `.cdt` CRCs.** Reason: a wrong CRC does not change what a list or round trip shows; checking is a later addition if `validate` is wanted for CPC.
- **rcld has no `.cpr` (CPC Plus / GX4000 cartridge) output.** Reason: rcsnap converts raw 16K pages to `.cpr`, which covers building one from a binary; no machine manifest or template for the Plus exists.
- **rcasset bitmap modes (mode 0/1/2, 27-colour palette): deferred.** Reason: listed as not done in `docs/rcasset.md`; no template uses them.
