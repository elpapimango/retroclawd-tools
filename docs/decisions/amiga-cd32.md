# Amiga CD32 decisions

- **rcld writes no CD32 disc: missing.** Reason: the console boots an ISO 9660 volume whose application-use field points at Commodore's trademark file (`TM`, seen on the owner's Dangerous Streets and Alien Breed 3D discs); that file cannot be shipped, and no ISO 9660 writer exists here. An `amiga` layout's hunk executable is the program to put on such a disc with another tool (not tried).
- **No `rcb` template or emulator id: missing.** Reason: it would have to build the disc above; `rcb::machines()` runs what the build makes.
- **`rcasm` and `rcdis`: use `--cpu 68020`.** Reason: as for the Amiga 1200 (`amiga.md`), the 68EC020 differs only in its 24-bit address bus.
- **`rcdisk`: not applicable.** Reason: the console has no floppy drive, and the emulator gives it none.
- **`rcchd`: supported as it is.** Reason: the emulator reads what `createcd` writes (an audio disc plays the same from it as from its cue sheet); the owner's CD32 discs are CHDs and `extractcd` gives them back.
- **`rcc`: not started.** Reason: no machine's backend is; the ABI is `docs/rcc/abi/abi-68000.md`.
