; ColecoVision: ports, memory and colours (the machine's published technical notes)
VDP_DATA    = $BE            ; video RAM data
VDP_CTRL    = $BF            ; write: address and register commands; read: status (lets the next interrupt come)
PSG         = $FF            ; write: the SN76489
PAD_KEYS    = $80            ; write: the controllers show their keypads and right buttons
PAD_STICKS  = $C0            ; write: the controllers show their sticks and left buttons
PAD1        = $FC            ; read: controller 1 (0 = pressed)
PAD2        = $FF            ; read: controller 2
STICK_UP    = $01
STICK_RIGHT = $02
STICK_DOWN  = $04
STICK_LEFT  = $08
PAD_BUTTON  = $40
RAM         = $7000          ; 1 KB; the BIOS uses its top
STACK       = $73B9
; the TMS9918A: a command is two bytes to VDP_CTRL, low first: a value and $80 | register, or an address (| $4000 to write)
GRAPHICS1_R1 = $C0           ; register 1: 16 KB, display on (| $20: interrupt, | $02: 16 x 16 sprites)
COL_BLACK   = 1
COL_GREEN   = 2
COL_BLUE    = 4
COL_RED     = 8
COL_YELLOW  = 10
COL_WHITE   = 15
