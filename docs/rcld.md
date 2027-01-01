# rcld

```
rcld build     LAYOUT [-o OUTPUT] [--map FILE] [--symbols FILE] [-D NAME=VALUE]... [--force]
rcld inspect   IMAGE.xex
rcld template  c64|vic20|pet|c128|zx81|spectrum|cpc
```

`--json` works with every command: [ai-usage.md](ai-usage.md) describes the document and its codes.

`rcld` is the last step of the tool chain: it takes what `rcasm` makes (or raw binaries and `.prg` files), puts it in
memory, **checks** that nothing overlaps, leaves its region or sits on a reserved range, and writes the image the
output's extension asks for. There are no object files: the sources named in a layout are assembled together as one
program (one symbol space, so they can call each other freely), then placed.

A layout is a TOML file; every path in it is relative to the layout file, and `rcld template` prints a starting
point. Nothing overwrites an existing file without `--force`.

```toml
machine = "c64"                  # c64 | vic20 | pet | msx | colecovision | gameboy | gameboy-color | c128 | zx81 | spectrum | cpc | atari | atari-st | pcengine | generic (needs cpu = "6502", "z80", "sm83" or "huc6280")
name = "MYGAME"                  # program name on the medium (tape header, disk file, cartridge)
entry = "start"                  # a symbol of the inputs, or an address
output = "mygame.d64"            # the extension chooses the image; `rcld build -o` overrides
fill = 0                         # byte for holes that gaps = "fill" fills
gaps = "error"                   # or "fill": a hole inside a one-piece image
syntax = "native"                # the 8-bit sources: native, or vasm's "oldstyle" / "std" (see rcasm)

[[input]]
asm = ["main.asm", "player.asm"]     # assembled together, in this order

[[input]]
bin = "music.bin"                    # raw bytes ...
at = 0xC000                          # ... at this address

[[input]]
prg = "sprites.prg"                  # a .prg brings its own load address

[[input]]
symbols = "kernal.sym"               # names the sources can use: NAME = $1234, or VICE `al C:1234 .NAME`

[[region]]                           # with regions, every piece must lie wholly inside one
name = "ram"
start = 0x0801
end = 0x9FFF

[[reserve]]                          # nothing may touch this
start = 0xD000
end = 0xDFFF
why = "I/O"

[[file]]                             # an extra file for a disk image
path = "level1.bin"
name = "LEVEL1"
type = "seq"                         # C64: prg | seq | usr; CP/M: user = N

[define]                             # constants for the sources, like rcasm -D
LEVEL = 3

[options]                            # see the machines below
```

## Atari XEX

Use `machine = "atari"` and an `.xex` output to package the existing 6502
assembler output or addressed raw binaries as disjoint load segments:

```toml
machine = "atari"
output = "hello.xex"
entry = "start"

[[input]]
asm = "hello.asm"

[[input]]
bin = "data.bin"
at = 0x4000
```

`rcld build layout.toml` keeps gaps as separate segments rather than filling
them. Normal region/reserve/overlap checks apply. An explicit `entry` adds a
two-byte RUNAD segment at `$02E0`; without `entry`, no vector is invented.
If inputs already supply RUNAD, omit `entry`; defining both is an overlap error.
No BASIC stub or INITAD execution is involved. Assembler syntax is unchanged.
`rcld inspect hello.xex` reports each ordered segment's inclusive address range
and length, including repeats/overlaps in external files, without executing it.
Library APIs `atari::inspect` and `atari::create` use the published family
`atari-media` crate and preserve supplied segment order.

## Atari CAR

An Atari `.car` output packages a standard 8K cartridge at `$A000-$BFFF`,
or 16K when any input starts below `$A000` within `$8000-$BFFF`. The emitter
checks the ROM window, fills unused bytes with the layout's `fill` value,
and writes the typed CART header and checksum through `atari-media`.
Use `fill = 255` for unconnected ROM bytes.

Supply the native OS entry/init vectors and flags explicitly at `$BFFA-$BFFF`;
unlike `.xex`, the emitter inserts no RUNAD or startup code. XEGS banked
creation and CAS creation are not exposed by this linker.

## Checks

Every error names the pieces: `data.bin ($0810-$081F) overlaps assembled code ($080D-$0826)`, `... is outside every
region (ram $0801-$9FFF)`, `... is in the reserved range $D000-$DFFF (I/O)`. A hole in a one-piece image (a `.prg`,
a cartridge, a CP/M binary) is an error naming its addresses unless `gaps = "fill"`. `--map` writes every piece with
its range and size and how full each region is; `--symbols` writes the labels of the sources in the format
`retroclawd --symbols` reads.

## VIC-20, C128 and ZX81

| Machine | Outputs | What it is |
|---|---|---|
| `pet` | `.prg`, `.d64`, `.bin` | Like the C64, with the BASIC `SYS` line at `$0401`. |
| `msx` | `.rom`, `.bin` | A 16 or 32 KiB cartridge from `$4000`; the 16-byte header is made unless the code starts at `$4000`. |
| `colecovision` | `.col`, `.rom`, `.bin` | A 16 or 32 KiB cartridge from `$8000`; the 36-byte header is made unless the code starts at `$8000`. |
| `gameboy`, `gameboy-color` | `.gb` or `.gbc`, `.bin` | A 32 KiB cartridge. The header at `$0100` (jump to the entry, logo, title, both checksums) is made unless the program puts something in `$0100-$014F`. Options: `title`, `cart_type`, `ram_size`, `version`. |
| `vic20` | `.prg`, `.d64`, `.bin` | Like the C64, with the BASIC `SYS` line at where BASIC starts: `$1001` unexpanded (default), `$0401` with `memory = "3k"`, `$1201` with `memory = "8k"` or more. Code that sits at that address is left alone. |
| `c128` | `.prg`, `.d64`, `.d71`, `.d81`, `.bin` | C128 mode. BASIC 7 keeps its program at `$1C01`, where the `SYS` line goes. |
| `zx81` | `.p`, `.p81`, `.bin` | A program file as `SAVE` writes it: system variables from `$4009`, line 1 `REM` holding the code (so the code must start at 16514, `.org 16514`), line 2 `RAND USR <entry>`, a collapsed display file and the variables. `.p81` adds the program's name. `region = "ntsc"` sets MARGIN for 60 Hz (default PAL). A `$76` byte in the code does not stop it running but stops `LIST` at that byte. |

The BASIC layouts and the ZX81 system variable values are written from the published memory maps and ROM listings,
checked by reading the images back with `rcsnap` and `rctape`, and run in the emulator on 2026-12-10: the C128 `SYS 7181` line
and the C64's start the program under `--run`, the VIC-20 `.prg` runs from a `.d64` with `LOAD"T",8` and `RUN`, the ZX81 `.p`
prints its character and returns with report `0/2`.

## C64

| Output | What it is |
|---|---|
| `.prg` | load address and bytes. With `basic_stub` (default **on** when the code does not start at $0801 and there is an entry) a line `10 SYS <entry>` is put at $0801 so `RUN` starts the program; code that sits at $0801 is left alone, and a stub asked for on top of it is an overlap error. |
| `.d64`, `.d81` | a formatted disk (`disk_name`, `disk_id`) holding the `.prg` (`file_name`, default `name`) and the `[[file]]` entries |
| `.crt` | a plain 8K or 16K cartridge at $8000 (16K when something lies above $A000). With `cart_header` (default on) the cold and warm start vectors point at the entry and the `CBM80` signature is written at $8004; the code must leave $8000-$8008 free. Nothing may lie outside $8000-$BFFF. |
| `.bin` | the flat image from the lowest address |

## ZX Spectrum

| Output | What it is |
|---|---|
| `.tap`, `.tzx` | a **BASIC loader** (`10 CLEAR n`, one `LOAD ""CODE` per run of code, `RANDOMIZE USR entry`, with the hidden number forms the interpreter reads; header with autostart line 10) followed by the code blocks. `options.screen = "x.scr"` adds a `LOAD ""SCREEN$` (6912 bytes). `options.loader = false` gives bare header + code blocks. The loader needs the memory below $6000 for itself, so code starting lower is an error. `options.pause` is the pause after each block (default 1000 ms). |
| `.sna`, `.z80`, `.szx` | a 48K snapshot that starts at the entry; `options.sp` (default 0), `border`, `im` (default 1), `interrupts` (default off). The format's losses are noted as `rcsnap` does. |
| `.dsk` | a +3 disk with the program as one +3DOS binary file |
| `.bin` | flat image |

Nothing may lie below $4000 (the ROM). The tape name is cut to 10 characters, said in a note.

## Amstrad CPC

`.dsk` is an AMSDOS disk with the program as one binary file `NAME.BIN` (load address = lowest piece, entry from the
layout); `RUN"NAME` starts it. `.bin` is the flat image.

## Checked

`tests/build.rs` builds every output and reads it back with the other tools' libraries (disks with `rcdisk`, tapes with
`rctape`, snapshots and cartridges with `rcsnap`), and covers every check and error above. `tests/emulator.rs` (needs
`RETROCLAWD_BIN`, `RETROCLAWD_MACHINE_PLUGIN_DIRS`, `RC_ROMS`) runs a Spectrum snapshot in all three formats, lets the
Spectrum ROM's own `LD-BYTES` read the loader and the code from a tape `rcld` made, lets the C64 KERNAL load a `.prg`
from a `.d64`, and starts a `.crt`. The parts that need the BASIC interpreter and a keyboard were checked by hand in the
emulator window: a C64 `.prg` with `--run` ran its `SYS` line into the program, a Spectrum tape went through `LOAD ""`,
the loader's `CLEAR`, `LOAD ""CODE` and `RANDOMIZE USR` into the program, and a CPC disk started with `RUN"HELLO`
(each program wrote a marker byte and a string the check read back from memory).

## Not done

* No CPC tape (`.cdt`) output (see `docs/decisions/cpc.md`), no CPC Plus `.cpr` output; no 128K snapshots; no bank-switched C64 cartridges.
* Sources are assembled as one program, so there are no separately assembled modules to link; `asm` pieces are all
  named "assembled code" in messages and the map.
* A `.prg` input's BASIC stub is not parsed; a `.tap` on the Spectrum has one program.

## PC Engine / TurboGrafx-16 (`machine = "pcengine"`)

Writes a HuCard `.pce` (or `.tg16`) from HuC6280 sources and raw binaries. `.bank n` before an `.org` in the source puts the code in the
8 KB ROM bank `n`; bank 0 is what the CPU sees at `$E000-$FFFF` after reset, so bank 0 code is assembled there. A piece in bank `n` sits at file offset
`n * 8192 + (address & $1FFF)` and may run on into the next banks. A `bin` input takes `at` and `bank` (default 0).

```toml
machine = "pcengine"
entry = "start"
output = "game.pce"

[[input]]
asm = ["main.asm"]

[[input]]
bin = "graphics.bin"
bank = 1
at = 0x6000

[options]
size = 262144                    # default: the next power of two, at least 128 KB
```

The last ten bytes of bank 0 are the vectors (`$FFF6` IRQ2/BRK, `$FFF8` IRQ1, `$FFFA` timer, `$FFFC` NMI, `$FFFE` reset). Unless the
sources write them, they come from the labels `irq2`, `irq1`, `timer`, `nmi` and `reset` (or `entry`, or `start`); a vector without a label
points at the reset code and `rcld` says so. Sizes are a multiple of 8 KB that is a power of two, 384 KB or 2.5 MB (the card reader mirrors a
power of two and maps the others). Overlaps in the file are errors naming both pieces.


## Objects and libraries

Besides `asm` (one program assembled whole, as above), a layout can link separately assembled code:

```toml
machine = "c64"
entry = "start"

[[input]]
src = ["main.asm", "player.asm"]      # each assembled to its own object (rcasm object mode), then linked

[[input]]
obj = "music.rco"                      # an object made earlier with rcasm -f object

[[input]]
lib = "lib/c64.rca"                    # a library made with rcar: members are linked when a name they define is needed

[[segment]]
name = "CODE"
start = 0x0801                         # or: region = "ram"

[[segment]]
name = "BSS"
start = 0xC000

[[segment]]
name = "ZP"
start = 0x02
```

`rcld` takes the objects as given and pulls library members in for the names still undefined (repeatedly: a member that needs
another member works, in any order). Segments of one name are placed one after another in input order; a segment with no rule
continues after the previous one; the first needs a rule (`start`, or `region` with the layout's regions). A `region` that
a segment does not fit is an error naming both; so is a zero-page segment without a rule. Every relocation is evaluated with the
final addresses and checked for fit; the message names the source line, the expression, the value and the segment:

```
main.asm:12: far = branch distance 310 (the target is $1136) does not fit in 1 byte(s) (segment "CODE" of main.asm)
undefined symbol "putc" (wanted by main.asm)
"putc" is defined in both a.asm and lib.rca(lib.rco)
```

Inputs of the other kinds (`bin`, `prg`, `symbols`, `asm`) can be mixed in. Machines with their own writers (Atari ST, PC Engine)
do not take objects yet.

## NES (`machine = "nes"`)

6502 sources and an iNES file. `[options]`: `mapper`, `submapper`, `mirroring` (`horizontal`, `vertical`, `four`), `battery`, `chr = "tiles.chr"` (the CHR ROM; without it the cartridge has CHR RAM),
`prg_ram`, `nes2`, `banked`, `size`. Flat programs live in `$8000-$FFFF` (a 32 KB PRG; 16 KB when nothing is below `$C000`). With `.bank n` before an `.org` (or `banked = true`) the PRG is 16 KB banks,
bank `n` at file offset `n * 16384 + (address & $3FFF)`; the last bank is the one fixed at `$C000`. The vectors at `$FFFA-$FFFF` come from the labels `nmi`, `reset` (or `start`, or `entry`) and `irq` (or `brk`)
unless the sources write them. Output `.nes`; `rcld template nes`.

## Super Nintendo (`machine = "snes"`)

65816 sources placed by 24-bit `.org`, raw binaries at a 24-bit `at`, output `.sfc`/`.smc`. `[options]`: `mapping` (`lorom` default, `hirom`, `exhirom`), `fast`, `title`, `cart_type`, `ram_size`,
`country`, `version`, `size`, `fix_checksum`. Addresses map to ROM by the mapping (LoROM: `(bank & $7F) * $8000 + (address & $7FFF)` in the `$8000-$FFFF` window; HiROM: banks `$C0-$FF` as they are, or `$00-$3F`/`$80-$BF` upper halves;
ExHiROM as documented in `rcld::snes`); an address outside the ROM window, a piece that runs across the end of a bank window and overlaps are errors naming the piece. The internal header and the vectors
are generated from the labels `reset`, `nmi`, `irq`, `cop`, `brk`, `abort` and the options, and the checksum is computed. If the sources write the header themselves (at `$FFC0` of the mapping's first header bank), it is
kept and only the checksum is fixed. A missing vector label points at the reset code, with a note. `rcld template snes`.

## Amiga (`machine = "amiga"`)

A relocatable 68000 program (sections `.text`, `.data`, `.bss`, as for the Atari ST) written as a hunk executable (no extension or `.exe`) or on an ADF disk (`.adf`: the program, `s/startup-sequence`, the files of `[[file]]`,
a standard boot block). The text is the `CODE` hunk, the data the `DATA` hunk, the bss the `BSS` hunk; every address in the program points into its hunk and is listed in that hunk's `RELOC32`. `[options]`: `memory`
(`any`, `chip`, `fast`), `hunk_symbols`, `fs` (`ofs`/`ffs`), `bootable`, `disk_name`, `file_name`, `startup`. A program starts at the first byte of its first hunk, so `entry` must be the first label.
`cpu = "68020"` (also `68010`, `68030`, `68040`, `68000` by default) at the top of the layout assembles the sources for that processor (68020 addressing modes, bit fields, 64-bit multiply, FPU and 68030 PMMU mnemonics, the 68040's `move16`/`cinv`/`cpush`); the Atari ST, the X68000 (68000 or 68030) and `machine = "generic"` take it too, the Mega Drive, Neo Geo and Mega-CD boards have a 68000 and refuse the others.
Facts the Amiga machine has not confirmed yet (the boot block code, the hunk subset) are `[H?]` in `rc-amiga`. `rcld template amiga`.

## X68000 (`machine = "x68000"`)

The same relocatable 68000 program as a Human68k `.x` executable (`entry` is the execution address, default the first byte). With `-o demo.xdf` the program goes into a 2HD floppy image (77 x 2 x 8 sectors of 1024 bytes) with a Human68k FAT12 filesystem: the program as `NAME.X` (`name`, or `options.file_name`), the `[[file]]` entries (8.3 names), `options.disk_name` as the volume label and `options.ipl` (a file of up to 1024 bytes) as the boot sector's code. Without `ipl` the disk is a data disk: boot it with a Human68k system disk and run the program from it. The filesystem layout (BPB big endian, FAT and directory little endian, one sector per cluster) is that of 23 Human68k disks read 2026-12-24. The boot code and Human68k itself (`HUMAN.SYS`, `COMMAND.X`) are Sharp's: bring your own. `rcld template x68000`.

## Mega Drive / Genesis (`machine = "genesis"`)

68000 sources at absolute addresses (`.org`, the ROM starts at `$000000`; one `.org` per program: pad with `ds.b`) and raw binaries at `at`; output `.md`, `.bin` or `.gen`. When the sources put nothing in `$000000-$0001FF` the
vector table and the header are generated: the vectors from the labels `reset`/`start`/`entry`, `hint`, `vint`, `ext` and the exception names (`bus_error`, `address_error`, `illegal`, `div_zero`, `chk`, `trapv`,
`privilege`, `trace`, `line_a`, `line_f`), the rest pointing at `error` or the reset code; the header from `console`, `title`, `serial`, `copyright`, `region`, `devices`, `stack`. The ROM end and the checksum are always
written (`fix_checksum = false` stops that) and the image is padded to a power of two of at least 128 KB. Not done yet: the Neo Geo cartridge set and the Mega-CD disc.

## Atari 2600, 5200, 7800 and Lynx (`machine = "atari-2600"`, `"atari-5200"`, `"atari-7800"`, `"atari-lynx"`)

- **2600 `.a26`**: 6502 code placed in `$F000-$FFFF`; a 2 or 4 KiB ROM (the smallest that fits, or `options.size`). The
  entry becomes the reset vector at `$FFFC` unless the source places one.
- **5200 `.a52`**: a 32 KiB ROM at `$4000-$BFFF`. The entry becomes the start address at `$BFFE`; `$BFFD` is `$FF`
  (no BIOS title screen) unless the source writes there.
- **7800 `.a78`**: 16, 32 or 48 KiB ending at `$FFFF`, behind a header; `options.region` is `ntsc` or `pal`. The entry
  becomes the reset vector. The image has no signature, so it runs with the BIOS off (the emulator's default).
- **Lynx `.o`**: 65SC02 code loaded into RAM with a `BS93` header; the entry is the first byte.

Bank-switched cartridges and bootable `.lnx` images are not written (`docs/decisions/atari.md`).

## Master System and Game Gear (`machine = "sms"` / `"gg"`)

A cartridge without a mapper (`.sms` / `.gg`), Z80 code placed by address from `$0000`; 32 KiB, or 48 KiB when something lies
behind `$8000`. The `TMR SEGA` header at `$7FF0` is written with its checksum (the export Master System BIOS tests both), so
those 16 bytes are taken. Without code at `$0000` a `jp entry` is put there. `options.region` is `export` (default) or `japan`
(`gg`: also `international`); `options.version` is 0-15. The interrupt vectors `$38` and `$66` (pause) are the program's.

## Neo Geo (`machine = "neogeo"`)

68000 sources at absolute addresses (the image starts at `$000000`; pad with `ds.b`) and `bin` inputs at `at`, output `.zip`: a cartridge set with the names the emulator reads: `NNN-p1.p1` (a program above 1 MB continues in
`-p2.p2`), and from `[options]` files: `s` (fix layer, `-s1.s1`), `c` (the byte-interleaved sprite region, split into `-c1.c1` even bytes and `-c2.c2` odd bytes), `m` (Z80, `-m1.m1`), `v1`/`v2` (`-v1.v11`, `-v2.v21`);
`ngh` is `NNN` (default 999). The program files hold every 16-bit word byte-swapped, as cartridge dumps do (`NEO-GEO` reads `EN-OEG`). The header at `$100` (`NEO-GEO`, the jump table, the security pointer at `$182`) is the program's own to write; rcld notes when it is missing [H?]. Files are stored, not compressed.

The BIOS compares SNK's **security code** (61 words at the address in `$182`) with its own copy before it starts a cartridge, and shows its crosshatch without it. The code is SNK's and is not part of this tool: `[options] security = "file"` names either the 122 bytes or the program file (`.p1`) of a cartridge of your own, from which the code is copied (through that file's own `$182`). The bytes go where the program's `$182` points (it must be even and the program must reserve 122 bytes there, as `rcb new`'s skeleton does). Without the option a note says so. Checked 2026-11-26: the skeleton boots on the real BIOS in the emulator with the code taken from a cartridge.

## ld65 configuration files

`cfg = "c64.cfg"` (top level of the layout) reads an ld65 `.cfg`: each `MEMORY` area becomes a region (`start`, `size`), each `SEGMENTS` entry a placement rule (`load` the region, `start`, `align`). `file`, `fill`, `type`, `define`, `run`, `offset`, and the `FILES`, `FORMATS`, `SYMBOLS`, `FEATURES` blocks are accepted and ignored: the layout's `output`, `fill` and machine decide those. Values are numbers with `+ - *`; a linker symbol such as `__STACKSIZE__` is an error. Use it with `src = [...]` inputs (separate compilation): the sources' `.segment "CODE"` / `"RODATA"` / `"BSS"` ... land where the config says.

## 68000 objects and libraries

For the Atari ST, the Amiga, the X68000, the Mega Drive and the Neo Geo, `src`, `obj` and `lib` inputs go through the linker like the 8-bit machines' (see "Objects and libraries"), the sources assembled with `rcasm --cpu 68000 -f object`'s rules.
An `asm` input and these cannot be mixed in one layout. The sections are `TEXT`, `DATA` and `BSS`.

* **Atari ST, Amiga, X68000** (loaders that relocate the program): the sections are placed from 0 in the order TEXT, DATA, BSS, and every four-byte field that holds an address of the program goes in the loader's relocation
  table (the GEMDOS fixups, the hunk relocations). An address in a word or a byte, or an expression that is neither an address nor a constant, is an error that names the line. There are no regions.
* **Mega Drive**: `TEXT` at `$000200` (after the vectors and header the target generates; put `[[segment]] name = "TEXT" start = 0` to write your own), `DATA` after it in the ROM, `BSS` at `$FF0000` in the work RAM.
* **Neo Geo**: `TEXT` at `$000000`, `DATA` after it, `BSS` at `$100000`.

`[[segment]]` rules override these (`name`, `start`, `region`, `align`).

```
rcasm --cpu 68000 -f object main.s -o main.rco
rcasm --cpu 68000 -f object lib.s  -o lib.rco
rcar create libs.rca lib.rco
rcld build layout.toml -o game.prg        # [[input]] obj = ["main.rco"]  [[input]] lib = ["libs.rca"]
```

## PC Engine CD-ROM (`machine = "pcengine-cd"`)

A data track (`.iso`, 2048-byte records) that the System Card boots into a HuC6280 program. The program is flat RAM: assemble it with `.org` between `$4000` and `$DFFF`
(the System Card maps RAM banks `$80-$84` there; at most 40 KB), no `.bank`. The first piece sets the load address; `entry` (a label or an address, default the label `start`
or `reset`) is where the BIOS jumps.

```toml
machine = "pcengine-cd"
entry = "start"
[options]
system_card = "syscard3.pce"     # any System Card ROM, 1.0 to 3.0
[[input]]
asm = ["main.asm"]
```

`rcld build game.toml -o game.iso`, then run it with `rcd pcengine-cd --rom-syscard syscard3.pce --disc game.iso`.

The BIOS refuses a disc whose first two records do not carry its licence notice (1237 bytes of Shift-JIS text in record 0) and 74 bytes of licence text in the IPL record
(`$20-$69`); one changed byte fails it. Those texts are the last 1311 bytes of every System Card ROM, so `rcld` reads them from the card you name and embeds nothing itself.
Observed 2026-12-05: discs built this way boot on all five System Card ROMs (1.0, 2.0, 2.0 US, 3.0, 3.0 US) in retroclawd; a one-byte change in either record, or in the notice, does not.
The IPL record holds the first record of the program (2), its record count, the load and execute addresses, the banks `$80-$84` for MPR2-MPR6 and an opening mode of 0 (no picture,
no ADPCM). There is no audio track and no pregap: add them in a `.cue` of your own if the program plays CD audio. Not done: opening pictures and ADPCM, a program name in the IPL.

## Mega-CD (`machine = "segacd"`)

A data disc image, `.iso` (2048-byte sectors), that the Mega-CD BIOS boots. Each `[[input]] asm` is assembled on its own at absolute addresses (`.org`), `bin` inputs go at `at`:
a piece at `$FF0584` and up in the main CPU's work RAM is the **initial program** (IP: the BIOS runs its region security code first and jumps to `$FF0584`), a piece at `$006000` and up is the **sub program**
(SP: a module header "name, version, next, length, entry offset" and a table of entry offsets, as `rcb new --machine segacd` writes it). Sector 0 holds the header (`SEGADISCSYSTEM`, the volume name from `name`, the IP and SP offsets and sizes,
a Genesis-style header at `$100` from `[options] title serial copyright console region`), the IP and SP follow in the system area (sectors 0-15, 32 KB in all), and sector 16 starts an ISO 9660 volume with the `[[file]]` entries
(`path`, `name`: 8.3 upper-case names) that the sub program reads through the BIOS.

The security code at `$200-$783` is Sega's and is not part of this tool: `[options] security = "file"` names a file with it: 1412 or 1536 bytes, or a disc image you own of the same region (`.iso`, or the raw
`.bin` of track 1), from which `$200-$783` of the first sector is taken. Without it the area is zeros and a note says so: the BIOS then does not boot the disc (checked 2026-11-27 with the US BIOS 2.00 in
retroclawd: with the code from a US disc the initial program runs, without it the BIOS stays in its menu). The entry offset and work RAM size fields of the header are written as 0 `[H?]`. The ISO 9660 volume reads back in 7-Zip. Not done: audio tracks, CD-ROM XA sectors, a `.cue` or CHD
(`rcchd createcd` makes a CHD from a cue sheet), subdirectories.

## 32X (`machine = "sega32x"`)

A cartridge image, `.32x` or `.bin`. A source with a `.cpu sh2` line is for the SH-2s (all of them are assembled together), the others are the 68000's. Every piece stands at the address its processor sees (`.org`, or `at` for a `bin`):
`$880800-$8FFFFF` is the 68000's view of the cartridge, `$02000000-$023FFFFF` the SH-2s', and what stands in the SDRAM (`$06000000-$0603FFFF`) is put behind the rest and copied there by the 32X at the start.
The 68000 starts at `$880800`; the SH-2s at the labels `master` and `slave`, with the vectors at `master_vbr` and `slave_vbr` (default the start of the SDRAM piece).

The target writes the first 2 KB: the vectors, a jump per exception at `$200` to the labels `vint`, `hint`, `ext`, `bus_error` ... (`error`, or a loop, without one), the Mega Drive header (`[options] title serial copyright region devices stack size`),
the 32X header at `$3C0` and the checksum. `$3F0-$7FF` is Sega's initial program with the security code, the same in every cartridge, and is not part of this tool: `[options] security = "file"` names a cartridge image of your own (or
the 1040 bytes). Without it the area is zeros, a note says so, and the cartridge does not start. Checked 2026-12-24: the project of `rcb new --machine sega32x` with a cartridge's initial program turns the screen red in PicoDrive 2.05.
Not done: objects (`src`, `obj`) for either processor, SH-2 code in the frame buffer, a 32X program on a Mega-CD disc.
