; Sega Game Gear: ports, memory and colours (SMS Power documentation)
VDP_DATA    = $BE           ; video RAM and colour RAM data
VDP_CTRL    = $BF           ; write: address and register commands; read: status (clears the interrupt)
VDP_VCOUNT  = $7E           ; read: the line counter
PSG         = $7F           ; write: the sound generator
PORT_AB     = $DC           ; pad 1 and the up/down of pad 2 (0 = pressed)
PORT_B      = $DD           ; the rest of pad 2, reset
PAD_UP      = $01
PAD_DOWN    = $02
PAD_LEFT    = $04
PAD_RIGHT   = $08
PAD_1       = $10
PAD_2       = $20
RAM         = $C000         ; 8 KB, mirrored at $E000; $FFFC-$FFFF are the mapper's registers
STACK       = $DFF0
; a command is two bytes to VDP_CTRL, low first: $80 | register after the value; $40xx | address writes video RAM,
; $C0xx | byte writes colour RAM: two bytes a colour (GGGGRRRR, 0000BBBB), 16 background then 16 sprite colours.
GG_PORT     = $00           ; read: bit 7 is the Start button (0 = pressed)
GG_START    = $80
RED         = $000F         ; 0000BBBBGGGGRRRR
GREEN       = $00F0
BLUE        = $0F00
WHITE       = $0FFF
