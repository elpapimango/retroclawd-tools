; Commodore VIC-20 hardware kit: addresses and values for rcb projects. Values are the public VIC-20 programmer's
; reference ones, recalled (not checked against a machine here).
SCREEN_UNEXP = $1E00         ; 22x23 text screen, unexpanded (screen codes); with 8K or more it is at $1000
COLORRAM_UNEXP = $9600       ; colour nibbles, unexpanded; with 8K or more at $9400
VIC         = $9000
VIC_ORIGIN_X = $9000         ; bit 7 interlace, bits 0-6 horizontal origin
VIC_ORIGIN_Y = $9001
VIC_COLUMNS = $9002          ; bit 7 screen address bit 9, bits 0-6 columns
VIC_ROWS    = $9003          ; bits 1-6 rows, bit 0 tall characters; bit 7 raster bit 0
VIC_RASTER  = $9004          ; raster line / 2
VIC_MEMPTR  = $9005          ; screen and character memory base
VIC_BASS    = $900A          ; sound oscillators: bass, alto, soprano, noise (bit 7 = on)
VIC_ALTO    = $900B
VIC_SOPRANO = $900C
VIC_NOISE   = $900D
VIC_AUX_VOL = $900E          ; bits 4-7 auxiliary colour, bits 0-3 volume
VIC_COLOUR  = $900F          ; bits 4-7 background, 3 = normal (not reverse), bits 0-2 border
VIA1        = $9110          ; the user port / joystick / serial lines
VIA1_PRB    = $9110
VIA1_PRA    = $9111          ; joystick: bit 2 up, 3 down, 4 left, 5 fire (0 = pressed)
VIA1_DDRB   = $9112
VIA1_DDRA   = $9113
VIA2        = $9120          ; the keyboard matrix and joystick right
VIA2_PRB    = $9120          ; bit 7 = joystick right (0 = pressed; set VIA2_DDRB bit 7 to input first)
VIA2_PRA    = $9121
VIA2_DDRB   = $9122
VIA2_DDRA   = $9123
JOY_UP      = $04
JOY_DOWN    = $08
JOY_LEFT    = $10
JOY_FIRE    = $20
COL_BLACK   = 0
COL_WHITE   = 1
COL_RED     = 2
COL_CYAN    = 3
COL_PURPLE  = 4
COL_GREEN   = 5
COL_BLUE    = 6
COL_YELLOW  = 7
; KERNAL jump table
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
