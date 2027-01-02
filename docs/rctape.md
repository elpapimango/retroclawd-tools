# rctape

```
rctape list      TAPE
rctape info      TAPE
rctape validate  TAPE                           exit status 1 when there are problems
rctape extract   TAPE [BLOCKS] [-d DIR | -o FILE] [--raw] [--force]
rctape cat       TAPE BLOCK [--hex | --basic]
rctape cut       TAPE BLOCKS -o OUT [--lossy] [--force]
rctape rm        TAPE BLOCKS [-o OUT] [--force]
rctape merge     TAPE TAPE... -o OUT [--lossy] [--force]
rctape split     TAPE [-d DIR] [--to tap|tzx] [--lossy] [--force]
rctape cleanup   TAPE [--strip-info] [--fix-checksums] [--pause MS] [--merge-pauses] [--drop-empty] [--all]
                      [-o OUT] [--force]
rctape add       TAPE FILES... [--type code|basic|data] [--name N] [--load A] [--entry A] [--line N] [--pause MS]
                      [-o OUT] [--force]
rctape convert   INPUT OUTPUT [--lossy] [--force]
rctape from-prg  INPUT.prg OUTPUT.tap [--region pal|ntsc] [--name NAME] [--force]
```

`--json` works with every command: [ai-usage.md](ai-usage.md) describes the document and its codes.

`rm`, `cleanup` and `add` change TAPE in place (the file is replaced atomically); `-o` writes a copy instead. Nothing
else overwrites an existing file without `--force`. Block numbers start at 1, as `list` prints them: `3`, `2-5`,
`4-` (to the end), `-3` (from the start), `1,4-6`, `all`.

## Formats

| Format | Handled how |
|---|---|
| ZX Spectrum `.tzx` | block by block: every block of revision 1.20 is kept as it is, so a file written back is byte-for-byte what was read |
| ZX Spectrum `.tap` | read as standard-speed blocks (pause 1000 ms); written back when the tape holds nothing else |
| Amstrad CPC `.cdt` | a `.tzx` whose data blocks are CPC header and data records: `list` shows them as the firmware wrote them (name, file type, load address, length, entry). CRCs are not checked. Written back byte for byte. `add` puts files on it (see below) |
| Atari 8-bit `.cas` | `FUJI` / `baud` / `data` chunks: `list` shows the records (boot, data, EOF), `validate` checks each SIO checksum, `extract` writes the record payloads as `<name>.boot` |
| ZX81 `.p`, `.81`, `.p81` | one program: `list` / `info` show the system variables and BASIC lines, `validate` checks that E_LINE matches the data, `extract` writes `<name>.p` (`/` and `:` in the name become `_`). No pulse-level tape image |
| Commodore `.t64` | `list`, `info`, `extract` (each program becomes a `.prg` with its load address) |
| Commodore `.tap` | `info` only: version, video standard, pulse count, playing time, pulse range. The recording is a stream of pulses, not blocks; decoding the bits needs the KERNAL's or a turbo loader's timing, and is not done |
| MSX `.cas` | `list` shows names and data, `extract` writes `.bin` (with `$FE` and the addresses, as `BSAVE` on a disk), `.bas` (tokenised, with the disk's `$FF`) and `.txt`; `add` writes all three |
| VIC-20 `.tap` v0/v1, platform 1 | `info`/`list` describe regional full pulses; `validate` checks structure; `convert` normalizes exact durations; `from-prg` creates a KERNAL cassette |
| C16/Plus4 `.tap` version 2 | `info` (also `list`) describes half-waves; `validate` checks structure; `convert INPUT OUTPUT.tap` writes a canonical version-2 copy without changing exact half-wave duration/order |

The kind is recognised from the content (`ZXTape!`, `C64-TAPE-RAW`, `C16-TAPE-RAW`), and a `.tap` that is none of these is read as a
Spectrum `.tap`. An Atari `.cas` is told by its `FUJI` chunk, any other is an MSX one, `.p`, `.81` and `.p81` by their extension.

### VIC-20 KERNAL recordings

`from-prg` reads the PRG's two-byte little-endian load address and encodes
the remaining bytes with the existing Commodore KERNAL header, duplicate
blocks, parity and checksums. It writes TAP v1, platform 1. Region defaults
to PAL; `--region ntsc` selects the NTSC timer clock. Pulse durations preserve
the standard protocol's real time at 1108405 Hz PAL or 1022727 Hz NTSC.
The name defaults to the upper-case file stem and must contain 1-16
ASCII/PETSCII characters from space through underscore.
Empty programs and end addresses above 65535 are rejected. Output must
have `.tap` extension and needs `--force` to replace an existing file.

```
rctape from-prg vic20-tape.prg pattern-pal.tap --region pal --name PATTERN
rctape from-prg vic20-tape.prg pattern-ntsc.tap --region ntsc --name PATTERN
rctape validate pattern-pal.tap
```

The shared `c64-tape::vic20` API owns parsing and exact-duration writing.
It checks TAP v0/v1, platform 1, PAL/NTSC, reserved byte, declared size,
complete escapes and positive durations, with a 32 MiB payload bound.
The result of `info --json` has the exact cycles/clock and rounded seconds.
Validation is **structural only**: it does not decode recorded files or check
their checksums. Normalization preserves pulse duration/order and region;
it does not convert C64 timing, another VIC region, or TED half-waves.
Block editing and extraction remain unsupported for these raw recordings.

The Family's real-ROM acceptance used tools-generated PAL/NTSC tapes in both
retroclawd execution modes and installed VICE 3.9 with fast tape traps disabled.
LOAD returned all 55 fixture bytes, and typed SYS executed the expected
pattern. Cassette image goldens match in all four combinations.
This proves the generated KERNAL fixture, not all commercial/custom loaders.
Use tape speed 1 with the stock ROM; pulse compression is not transparent acceleration.

### C16/Plus4 raw half-waves

Version-2 durations use the slow TED timer clock, 886724 Hz PAL or 894886 Hz
NTSC, not the CPU's switchable clock. `info --json` reports that clock, exact
total cycles, half-wave count/range and rounded seconds. The shared
`c64-tape::ted` parser owns header and pulse decoding; this tool does not
duplicate the format.

Validation checks the signature, version 2, platform 2, PAL/NTSC, zero reserved
byte, exact declared payload size, complete escapes and positive 24-bit
durations. Payloads above 32 MiB are refused. It does **not** decode program
blocks, check their checksums or prove a tape loads on hardware. Legacy
full-wave C16 captures and other header variants are not supported by this API.

Normalization requires an explicit `.tap` output and refuses an existing
output unless `--force` is given. It can change byte encoding, never timing.
There is no automatic writeback. Block editing, file extraction, TZX output
and C64/C16 waveform conversion are refused rather than guessed.

## Spectrum tapes

`list` prints one line per block: number, kind, data size, and what it is. A ROM header block reads as
`Program: NAME LINE 10 (1234 bytes)` or `Bytes: NAME start 32768, length 6912`, the data block after it as
`Data (N bytes)`, text and message blocks show their text, pauses their length (`Stop the tape` for 0 ms). A block
whose XOR checksum is wrong is flagged `BAD CHECKSUM`.

* `extract` writes the data of the chosen blocks as files. A header is not a file of its own: it names the data
  block after it (`NAME.bas` for a program, `NAME.bin` for bytes, `NAME.arr` for an array); a data block with no
  header becomes `NNN-data.bin`; repeated names get `-2`, `-3`. The flag byte and checksum are left off. `--raw`
  writes every data block whole (headers too) as `NNN-header.bin` / `NNN-data.bin`.
* `cat` prints one block's data: the bytes, a hexdump (`--hex`) or the program as BASIC text (`--basic`, tokens
  expanded, the hidden floating point forms skipped).
* `cut` keeps the chosen blocks in a new tape, `rm` deletes them, `merge` joins tapes in order (the newer format
  revision wins).
* `split` cuts at program boundaries: a header and the data block after it are one piece, information blocks in
  front go with the piece they precede, a pause or group end after it stays with it. Pieces are named
  `NN-NAME.tzx` / `.tap` after the header (`block01` ... for headerless ones).
* `cleanup` does what it is asked, nothing else, and says what it changed: `--strip-info` removes text, message,
  archive, hardware and custom info blocks and glue; `--fix-checksums` recomputes wrong checksums of ROM blocks;
  `--pause MS` sets every pause (a pause of 0, the "stop the tape" marker, stays); `--merge-pauses` joins
  consecutive pause blocks; `--drop-empty` removes data blocks with no data; `--all` is the four without `--pause`.
* `add` appends host files as a header and a data block (`--type code`, the default, with `--load`, or `--type
  basic` with `--line` for the autostart line, the file being a tokenised program; `--type data` writes one block
  with no header). The tape is created if it does not exist. A file is one block, 65533 bytes at most.
  On a `.cdt` the same command writes Amstrad CPC files, below.
* `validate` checks the checksums and that every header is followed by a data block of the length it announces.
* `convert` goes between `.tap` and `.tzx` by the output's extension. A `.tap` can hold standard-speed blocks only:
  anything else is an error naming the block, and with `--lossy` the blocks that carry no data (pauses, text,
  groups) are dropped, said in a note.
* `info` also estimates the playing time from the pulse timings (3.5 MHz T-states, as the TZX document counts); with
  loops, jumps or recordings in the tape it says "at least".

## Checked

`rctape/tests/blocks.rs` writes and reads back one block of every kind the format defines, byte for byte, and checks
the playing time against the emulator's own tape player (`zx-tape`). `tests/emulator.rs` makes a `.tzx` and a `.tap`
(through a `.tzx` and back) and has the Spectrum's ROM loader (`LD-BYTES`) load them in the emulator; it runs when
`RETROCLAWD_BIN`, `RETROCLAWD_MACHINE_PLUGIN_DIRS` and `RC_ROMS` are set (see `CLAUDE.md`) and takes about 40 s,
because the tape plays in real time.

The C16 CLI regression uses synthetic half-waves to check content detection,
both timer clocks, exact-cycle reporting, structural validation, canonical
output, overwrite refusal and rejected block edits without source mutation.
The shared parser tests malformed/truncated input and duration round trips.
No C16/Plus4 reference emulator, real tape or firmware-backed load was run.

## Not done

* Block-level editing of the contents of a block (re-timing, turbo-block conversion), loops/jumps are kept but not
  followed by `split`, and no `.wav`, `.csw`, `.pzx` or `.voc` input or output.
* A decoder for Commodore `.tap` (KERNAL file headers and data, turbo loaders), and `.t64` writing.
* BASIC tokenizing for `add --type basic` (the file must already be tokenised).

### Files on a CPC tape

`rctape add TAPE.cdt FILE` writes what the CPC firmware's `SAVE` writes: a header record and a data record for every 2048
bytes, at the normal speed (`SPEED WRITE 0`). The name is the file name in upper case, 16 characters at most.

* `--type code` (the default) is a binary: `--load` is its address (default 32768), `--entry` where `RUN"` starts it (default:
  the load address). `--type basic` is a tokenised program; it loads at `$0170`.
* A file with an AMSDOS header (`rcdisk extract --keep-header`, most `.bin` files from a disk) brings its own type and
  addresses. The header is not put on the tape. `--load` and `--entry` replace what it says.
* `--type data` and `--line` are refused: a CPC tape has no block without a header and no start line.

Checked on 2026-12-24 with the original CPC 464 and CPC 6128 ROMs in the emulator: the records are those `SAVE` wrote there, byte for
byte, and both machines load and run a program of three blocks (`tests/emulator.rs`). Not tried on a real CPC.

## MSX tapes

```
rctape add game.cas game.bin --load 0xC000 --entry 0xC010     # BLOAD"CAS:",R
rctape add game.cas loader.bas --type basic                   # tokenised; CLOAD
rctape add game.cas listing.txt --type ascii                  # LOAD"CAS:",R
```

The tape is made if it does not exist, and added to if it does. A `.bin` that starts with `$FE` and a `.bas` that starts with `$FF` (the headers MSX
disks use) bring their own type and addresses. The name is the file name in upper case, 6 characters at most, or `--name`.
