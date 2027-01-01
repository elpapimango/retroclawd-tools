; MSX: BIOS calls, ports and colours (the MSX Technical Data Book)
CHPUT       = $00A2          ; print the character in A
CHGET       = $009F          ; wait for a key: A
CLS         = $00C3          ; with the zero flag set
GTSTCK      = $00D5          ; A: 0 cursor keys, 1-2 joystick; back: 0 or 1-8 clockwise from up
GTTRIG      = $00D8          ; A: 0 space bar, 1-4 triggers; back: $FF when pressed
CHGCLR      = $0062          ; colours from FORCLR, BAKCLR, BDRCLR
INIT32      = $006F          ; screen 1
FORCLR      = $F3E9
BAKCLR      = $F3EA
BDRCLR      = $F3EB
VDP_DATA    = $98
VDP_CTRL    = $99
PSG_ADDRESS = $A0
PSG_WRITE   = $A1
PSG_READ    = $A2
PPI_B       = $A9            ; read: the keyboard row chosen by PPI_C bits 0-3 (0 = pressed)
PPI_C       = $AA
; the TMS9918A: a command is two bytes to VDP_CTRL, low first: a value and $80 | register, or an address (| $4000 to write)
GRAPHICS1_R1 = $C0           ; register 1: 16 KB, display on (| $20: interrupt, | $02: 16 x 16 sprites)
COL_BLACK   = 1
COL_GREEN   = 2
COL_BLUE    = 4
COL_RED     = 8
COL_YELLOW  = 10
COL_WHITE   = 15
