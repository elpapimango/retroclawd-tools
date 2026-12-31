; Commodore PET: addresses for rcb projects (Commodore's memory maps)
SCREEN      = $8000          ; screen codes, 40 x 25 (80 x 25 on the 8032)
PIA1        = $E810          ; port A bits 0-3: the keyboard row
PIA1_PRB    = $E812          ; the row's keys (0 = pressed)
PIA2        = $E820          ; IEEE-488 data
VIA         = $E840
VIA_T2L     = $E848          ; sound: the length of a bit
VIA_SR      = $E84A          ; sound: the wave, 8 bits
VIA_ACR     = $E84B          ; sound: $10 plays, 0 stops
VIA_PCR     = $E84C          ; 12: capitals and graphics, 14: small letters
; KERNAL jump table
CHRIN       = $FFCF
CHROUT      = $FFD2
STOP        = $FFE1
GETIN       = $FFE4
