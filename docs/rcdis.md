# rcdis

```
rcdis [options] <file>
  -c, --cpu <6502|65sc02|z80|huc6280|65816|spc700|sh2|v30|sm83|68000|68008|68010|68020|68030|68040>   required
      --org <addr>            address of the first byte (raw files; a .prg brings its own)
      --prg                   the first two bytes are the load address (implied by a .prg extension)
      --skip <n>, --length <n>   use part of the file
  -e, --entry <addr>          follow the flow of control from here (repeatable)
      --follow                follow the flow from the first address
      --data <start-end>      addresses that are data (repeatable)
  -s, --symbols <file>        name addresses (repeatable)
      --addresses             add `; ADDR: BYTES` to every line
  -o, --output <file>  --force
```

`--json` prints the outcome as one JSON document: [ai-usage.md](ai-usage.md).

The output is `rcasm` source -- assembling it reproduces the input bytes. rcdis checks each instruction, and
writes `.byte` where the assembler could not reproduce an encoding (the six implied `*NOP`s of the 6502, a Z80
`DD` prefix in front of an instruction that ignores it).

* **Linear** (no `--entry` / `--follow`): every byte is decoded in order. Fine for ROMs; data shows up as
  odd instructions.
* **Flow**: starting at the entry points, `JMP`/`JP`, `JSR`/`CALL`, `RST`, branches and `JR`/`DJNZ` are followed;
  execution stops at `RTS`/`RTI`/`BRK`/`JAM`, `RET`/`RETI`/`RETN`, unconditional jumps and `JP (HL)`. Bytes never
  reached are `.byte` lines. A target in the middle of another instruction gets no label.
* **Labels**: jump targets and memory operands inside the image become `L_xxxx` / `D_xxxx`; symbol files give
  names (inside the image) and are used for operands outside it, which then appear as `NAME = $ADDR` lines at
  the top. A 6502 absolute operand with a value below 256 keeps its digits (naming it could turn it into zero
  page).
* Undocumented 6502 opcodes print with a `*` and a `.illegal` line is added.
* Input: raw binaries and `.prg`. Tape, disk and snapshot input will come with `rctape` / `rcdisk` / `rcsnap`.

## 65816 and SPC700

`rcdis --cpu spc700 --org 0x0200 file.bin` works like the 6502 (linear, or `--entry` flow mode). `rcdis --cpu 65816 --org 0x808000 [--m16] [--x16] file.bin` is a linear sweep with
24-bit addresses that follows `REP` and `SEP` (the starting widths are the options); branch, jump and call targets inside the image get `L_XXXXXX` labels; every instruction is
assembled again before it is trusted, and one that would not come back identical is written as `.byte`. `--entry`, `--follow`, `--data` and `--symbols` are not available for the 65816 yet.

## SH-2

`rcdis --cpu sh2 --org 0x06000000 file.bin` is a linear sweep with 32-bit addresses. What a `mov.w label,rn` or `mov.l label,rn` before it loads is written as `.word` or `.long`; branch targets and constants get `L_XXXXXXXX`
labels. Every instruction is assembled again before it is trusted; one that would not come back identical is a `.word`. `--entry`, `--follow`, `--data` and `--symbols` are not available.

## SM83 (Game Boy)

A 32 KiB cartridge is `rcdis --cpu sm83 --org 0 --entry 0x100 game.gb`. In a banked one, take a bank with `--skip` and `--length` (bank 1 and up at `--org 0x4000`).

## V30 and V35

`rcdis --cpu v30 --org 0xF0000 file.bin` is a linear sweep with 20-bit addresses, in NEC's syntax. Branch targets inside the image get `L_XXXXX` labels. Every instruction is assembled again before it is trusted; one that would not
come back identical (a prefix without effect, an undefined opcode) is a `.byte`. `--entry`, `--follow`, `--data` and `--symbols` are not available.

## The 68000 family

`--cpu 68000` (also `68008`, `68010`, `68020`, `68030`, `68040`; `m68020` and `mc68020` work too) is a linear sweep. The 68000 and 68008 are decoded by the 68000 table of `rc-m68k`, the 68010 to 68040 by the family core's
disassembler (`rc-m68k`: full-format addressing, bit fields, `CAS`/`CAS2`, `CHK2`/`CMP2`, `PACK`/`UNPK`, the 68881/68882 and 68040 FPU, the 68030 PMMU and the 68040's `MOVE16`, `CINV`/`CPUSH`, `PFLUSH`/`PTEST`
and MMU registers). Every instruction is checked by assembling it again with `rcasm --cpu` for the same processor; a word that is no instruction, or that assembles differently, stays `dc.w`.
The 68000 and 68008 images are limited to 24 address bits, the later models take 32.
