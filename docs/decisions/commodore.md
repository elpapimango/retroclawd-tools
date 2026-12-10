# Commodore (C64, VIC-20, C128) decisions

- **rcasset bitmap modes (hires/multicolour, character sets, sprites): deferred.** Reason: `docs/rcasset.md` lists them as not done; each needs a colour-clash and palette rule the owner has not specified, and no template uses them.
- **rctape `.tap` is not decoded into files for C64.** Reason: pulse timing depends on the loader; `info`, `validate` and `from-prg` are the supported scope (`docs/rctape.md`).
