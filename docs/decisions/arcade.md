# Arcade decisions

- **No `rcb` template and no `rcld` target.** Reason: an arcade board runs only its own ROMs; there is no program of the user's to build or load.
- **`rcdisk`, `rctape`, `rcsnap`, `rcchd`: not applicable.** Reason: the media are zip sets of ROM chips, read by the emulator.
- **rcasset tile and sprite conversion: deferred.** Reason: the formats differ by board; decide with a second board.
- **V30: NEC's mnemonics only.** Reason: `mul` and `div` are signed in NEC's syntax and unsigned in Intel's, so one source could not take both.
- **V30: a suffix tells the second encoding of an instruction (`.s`, and `.l` for the accumulator).** Reason: a disassembly has to assemble back to the same bytes.
- **V30: labels are 20-bit addresses, without segments.** Reason: a ROM is written from one address on; branches go by distance, and an offset is `label & $FFFF`.
- **V30: no object form.** Reason: the only V30 machine runs its own ROMs; `rcld` has nothing to link for it.
