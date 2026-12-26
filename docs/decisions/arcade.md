# Arcade decisions

- **No `rcb` template and no `rcld` target.** Reason: an arcade board runs only its own ROMs; there is no program of the user's to build or load.
- **`rcdisk`, `rctape`, `rcsnap`, `rcchd`: not applicable.** Reason: the media are zip sets of ROM chips, read by the emulator.
- **rcasset tile and sprite conversion: deferred.** Reason: the formats differ by board; decide with a second board.
