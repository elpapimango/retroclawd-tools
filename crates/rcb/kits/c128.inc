; Commodore 128 hardware kit (C128 mode): addresses and values for rcb projects. Values are the public C128 programmer's
; reference ones, recalled (not checked against a machine here).
SCREEN      = $0400          ; 40-column text screen (screen codes); the 80-column screen is in the VDC's own RAM
COLORRAM    = $D800          ; 40x25 colour nibbles
VIC_CTRL1   = $D011          ; bit 7 raster bit 8, 6 ECM, 5 bitmap, 4 screen on, 3 25 rows
VIC_RASTER  = $D012
VIC_CTRL2   = $D016          ; bit 4 multicolour, 3 40 columns
VIC_MEMPTR  = $D018          ; screen and character/bitmap base
VIC_KEYS    = $D02F          ; extra keyboard lines (the numeric pad and cursor keys)
VIC_CLOCK   = $D030          ; bit 0: 2 MHz in the border and with the screen blanked
BORDER      = $D020
BACKGROUND  = $D021
SID         = $D400
SID_V1_FREQ = $D400          ; low, high
SID_V1_CTRL = $D404          ; bit 0 gate, 4 triangle, 5 saw, 6 pulse, 7 noise
SID_V1_AD   = $D405
SID_V1_SR   = $D406
SID_VOLUME  = $D418          ; low nibble
CIA1_PRA    = $DC00          ; joystick 2 (active low) and keyboard columns
CIA1_PRB    = $DC01          ; joystick 1 (active low) and keyboard rows
CIA1_DDRA   = $DC02
CIA1_DDRB   = $DC03
CIA2_PRA    = $DD00          ; bits 0-1: VIC bank (inverted)
VDC_ADDR    = $D600          ; 80-column chip: write the register number here, then read the status ...
VDC_DATA    = $D601          ; ... and the register's value here
MMU_CR      = $D500          ; configuration register (also at $FF00)
MMU_CRA     = $FF01          ; preconfiguration registers A-D, loaded by a write to $FF01-$FF04
MMU_MCR     = $D505          ; mode: bit 0 = 0 for C128 mode, bit 6 = 40/80 column key
JOY_UP      = $01
JOY_DOWN    = $02
JOY_LEFT    = $04
JOY_RIGHT   = $08
JOY_FIRE    = $10
; KERNAL jump table (the C64 entries, at the same addresses)
SETLFS      = $FFBA
SETNAM      = $FFBD
OPEN        = $FFC0
CLOSE       = $FFC3
CHKIN       = $FFC6
CHKOUT      = $FFC9
CLRCHN      = $FFCC
CHRIN       = $FFCF
CHROUT      = $FFD2
LOAD        = $FFD5
SAVE        = $FFD8
STOP        = $FFE1
GETIN       = $FFE4
SCNKEY      = $FF9F
