; ZX81 hardware kit: addresses and values for rcb projects. Values are from the ZX81 manual's system variable table
; and the public ROM disassembly, recalled (not checked against a machine here).
ERR_NR      equ 0x4000       ; system variables; a program file starts at VERSN
FLAGS       equ 0x4001
RAMTOP      equ 0x4004
VERSN       equ 0x4009
E_PPC       equ 0x400A
D_FILE      equ 0x400C       ; the display file
DF_CC       equ 0x400E       ; the print position
VARS        equ 0x4010
E_LINE      equ 0x4014
CH_ADD      equ 0x4016
STKBOT      equ 0x401A
STKEND      equ 0x401C
MEM         equ 0x401F
DF_SZ       equ 0x4022
LAST_K      equ 0x4025       ; the last key pressed (2 bytes)
MARGIN      equ 0x4028       ; 55 for 50 Hz, 31 for 60 Hz
NXTLIN      equ 0x4029       ; the next line to run
FRAMES      equ 0x4034       ; frame counter in the slow mode
CDFLAG      equ 0x403B
PROGRAM     equ 0x407D       ; the first BASIC line
CODE_START  equ 0x4082       ; the first byte after `1 REM`: where rcld puts the code
ROW_CAPS_V  equ 0xFEFE       ; in a,(c) with bc = this: bits 0-4 = SHIFT Z X C V (0 = pressed)
ROW_A_G     equ 0xFDFE
ROW_Q_T     equ 0xFBFE
ROW_1_5     equ 0xF7FE
ROW_0_6     equ 0xEFFE
ROW_P_Y     equ 0xDFFE
ROW_ENTER_H equ 0xBFFE
ROW_SPACE_B equ 0x7FFE
; ROM routines
ROM_PRINT_A equ 0x0010       ; rst 0x10: print the character in A (ZX81 character code) at the print position
ROM_FAST    equ 0x0F23
ROM_SLOW    equ 0x0F2B
; the character codes: space 0, quote 0x0B, digits 0x1C-0x25, letters 0x26-0x3F, NEWLINE 0x76
CH_SPACE    equ 0x00
CH_0        equ 0x1C
CH_A        equ 0x26
CH_NEWLINE  equ 0x76
