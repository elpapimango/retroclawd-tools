//! `rcb new`: a starting project per machine. Each builds as it is and shows that it runs in the smallest way the
//! machine allows (a border or background colour, a line of text) with the vectors and header the machine needs, so
//! there is a correct skeleton to grow. The 68000 ones follow the Chibi Akumas lessons (chibiakumas.com).

pub struct Template {
    /// The machine name as `rcb new --machine` takes it.
    pub machine: &'static str,
    /// The source file name under `src/`.
    pub source_name: &'static str,
    pub source: &'static str,
    /// The part of `rcb.toml` after `[project]`.
    pub layout: &'static str,
    /// More source files of the skeleton (name under `src/`, text), for machines with two programs.
    pub extra_sources: &'static [(&'static str, &'static str)],
}

pub const ALL: &[Template] = &[
    Template {
        machine: "c64",
        source_name: "main.asm",
        source: "* = $080D\nstart:  inc $d020          ; the border flashes\n        jmp start\n",
        layout: "machine = \"c64\"\nentry = \"start\"\n\n[options]\nbasic_stub = true     # `10 SYS 2061`: RUN starts the program\n",
        extra_sources: &[],
    },
    Template {
        machine: "vic20",
        source_name: "main.asm",
        // the code follows the 12-byte BASIC line `10 SYS 4109` at $1001
        source: "* = $100D\nstart:  inc $900F          ; the screen and border colour change\n        jmp start\n",
        layout: "machine = \"vic20\"\nentry = \"start\"\n\n[options]\nbasic_stub = true     # `10 SYS 4109`: RUN starts the program (unexpanded VIC-20)\n",
        extra_sources: &[],
    },
    Template {
        machine: "pet",
        source_name: "main.asm",
        // the code follows the 12-byte BASIC line `10 SYS 1037` at $0401
        source: "* = $040D\nstart:  inc SCREEN         ; the first character changes\n        jmp start\n",
        layout: "machine = \"pet\"\nentry = \"start\"\n\n[options]\nbasic_stub = true     # `10 SYS 1037`: RUN starts the program\n",
        extra_sources: &[],
    },
    Template {
        machine: "colecovision",
        source_name: "main.asm",
        source: ".org $8024                 ; behind the cartridge header, which rcld writes\nstart:  ld sp,STACK\n        ld a,COL_RED        ; register 7: the backdrop\n        out (VDP_CTRL),a\n        ld a,$87\n        out (VDP_CTRL),a\n        ld a,$80            ; register 1: display off, the screen shows the backdrop\n        out (VDP_CTRL),a\n        ld a,$81\n        out (VDP_CTRL),a\nforever: jr forever\n",
        layout: "machine = \"colecovision\"\nentry = \"start\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "msx",
        source_name: "main.asm",
        source: ".org $4010                 ; behind the cartridge header, which rcld writes\nstart:  ld a,COL_RED\n        ld (BAKCLR),a\n        ld (BDRCLR),a\n        call INIT32         ; screen 1 in these colours\n        ld hl,text\nprint:  ld a,(hl)\n        or a\nforever: jr z,forever\n        call CHPUT\n        inc hl\n        jr print\ntext:   .byte \"HELLO FROM RCB\",0\n",
        layout: "machine = \"msx\"\nentry = \"start\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "gameboy",
        source_name: "main.asm",
        source: ".org $0150                 ; behind the cartridge header, which rcld writes\nstart:  di\n        ld sp,STACK\nblank:  ldh a,(rLY)         ; the display may be switched off in the vertical blank only\n        cp 144\n        jr nz,blank\n        xor a\n        ldh (rLCDC),a\n        ld hl,VRAM          ; tile 0: stripes\n        ld b,8\nstripe: ld a,$F0\n        ld (hl+),a\n        ld (hl+),a\n        dec b\n        jr nz,stripe\n        ld hl,MAP0          ; the whole background is tile 0\n        ld bc,$0400\nclear:  xor a\n        ld (hl+),a\n        dec bc\n        ld a,b\n        or c\n        jr nz,clear\n        ld a,%11100100      ; colour 0 white to colour 3 black\n        ldh (rBGP),a\n        ld a,$91            ; display on, tiles at $8000, background on\n        ldh (rLCDC),a\nforever: jr forever\n",
        layout: "machine = \"gameboy\"\nentry = \"start\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "gameboy-color",
        source_name: "main.asm",
        source: ".org $0150                 ; behind the cartridge header, which rcld writes\nstart:  di\n        ld sp,STACK\nblank:  ldh a,(rLY)         ; the display may be switched off in the vertical blank only\n        cp 144\n        jr nz,blank\n        xor a\n        ldh (rLCDC),a\n        ld hl,VRAM          ; tile 0: stripes\n        ld b,8\nstripe: ld a,$F0\n        ld (hl+),a\n        ld (hl+),a\n        dec b\n        jr nz,stripe\n        ld hl,MAP0          ; the whole background is tile 0\n        ld bc,$0400\nclear:  xor a\n        ld (hl+),a\n        dec bc\n        ld a,b\n        or c\n        jr nz,clear\n        ld a,$80            ; palette 0 from its first byte\n        ldh (rBCPS),a\n        ld hl,palette\n        ld b,8\ncolour: ld a,(hl+)\n        ldh (rBCPD),a\n        dec b\n        jr nz,colour\n        ld a,$91            ; display on, tiles at $8000, background on\n        ldh (rLCDC),a\nforever: jr forever\npalette: .word RED,GREEN,WHITE,BLUE\n",
        layout: "machine = \"gameboy-color\"\nentry = \"start\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "c128",
        source_name: "main.asm",
        // the code follows the 12-byte BASIC line `10 SYS 7181` at $1C01
        source: "* = $1C0D\nstart:  inc $D020          ; the border flashes\n        jmp start\n",
        layout: "machine = \"c128\"\nentry = \"start\"\n\n[options]\nbasic_stub = true     # `10 SYS 7181`: RUN starts the program (BASIC 7)\n",
        extra_sources: &[],
    },
    Template {
        machine: "zx81",
        source_name: "main.asm",
        // the code lives in the REM of line 1, which starts at 16514; line 2 is `RAND USR 16514`
        source: ".org 16514\nstart:  ld a,0x26         ; the character \"A\"\n        rst 0x10           ; the ROM prints it\n        ret                ; back to BASIC\n",
        layout: "machine = \"zx81\"\nentry = \"start\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "spectrum",
        source_name: "main.asm",
        source: ".org 0x8000\nstart:  ld a,2\n        out (254),a        ; red border\nhere:   jr here\n",
        layout: "machine = \"spectrum\"\nentry = \"start\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "cpc",
        source_name: "main.asm",
        source: ".org 0x4000\nstart:  jp start\n",
        layout: "machine = \"cpc\"\nentry = \"start\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "atari",
        source_name: "main.asm",
        source: ".org $2000\nstart:  inc $d01a          ; the background colour changes\n        jmp start\n",
        layout: "machine = \"atari\"\nentry = \"start\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "atari-2600",
        source_name: "main.asm",
        source: ".org $F000\nstart:  sei\n        cld\n        ldx #$FF\n        txs\nframe:  lda #2\n        sta $00            ; VSYNC on\n        sta $02            ; WSYNC, three lines\n        sta $02\n        sta $02\n        lda #0\n        sta $00\n        lda #$44\n        sta $09            ; COLUBK: red\n        ldx #0             ; 256 lines\nline:   sta $02\n        dex\n        bne line\n        sta $02\n        sta $02\n        sta $02\n        jmp frame\n",
        layout: "machine = \"atari-2600\"\nentry = \"start\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "atari-5200",
        source_name: "main.asm",
        source: ".org $4000\nstart:  lda #$34\n        sta $14            ; the OS copies this to the background colour: red\n        sta $C01A\n        lda #0\n        sta $D400          ; no playfield DMA\nforever: jmp forever\n",
        layout: "machine = \"atari-5200\"\nentry = \"start\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "atari-7800",
        source_name: "main.asm",
        source: ".org $C000\nstart:  sei\n        cld\n        lda #7\n        sta $01            ; 7800 mode, the cartridge stays in\n        ldx #$FF\n        txs\n        lda #$7F\n        sta $3C            ; CTRL: MARIA's DMA off\n        lda #$44\n        sta $20            ; BACKGRND: red\nforever: jmp forever\n",
        layout: "machine = \"atari-7800\"\nentry = \"start\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "atari-lynx",
        source_name: "main.asm",
        source: ".org $0200\nstart:  sei\n        cld\n        ldx #$FF\n        txs\n        ldx #15            ; every pen red: what is in the picture does not matter\npens:   lda #$00\n        sta $FDA0,x        ; no green\n        lda #$0F\n        sta $FDB0,x        ; red\n        dex\n        bpl pens\n        lda #0\n        sta $FD94          ; the picture at $2000\n        lda #$20\n        sta $FD95\n        lda #158\n        sta $FD00          ; timer 0: a line every 159 microseconds\n        lda #$18\n        sta $FD01\n        lda #104\n        sta $FD08          ; timer 2 counts 105 lines\n        lda #$1F\n        sta $FD09\n        lda #9\n        sta $FD92          ; display DMA on\nforever: jmp forever\n",
        layout: "machine = \"atari-lynx\"\nentry = \"start\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "atari-st",
        source_name: "main.s",
        source: "        .text\nstart:  pea     message\n        move.w  #GEMDOS_CCONWS,-(sp)\n        trap    #1\n        addq.l  #6,sp\n        move.w  #GEMDOS_CCONIN,-(sp) ; wait for a key\n        trap    #1\n        addq.l  #2,sp\n        clr.w   -(sp)                ; Pterm0\n        trap    #1\n        .data\nmessage: dc.b   \"Hello from rcb!\",13,10,0\n",
        layout: "machine = \"atari-st\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "pcengine",
        source_name: "main.asm",
        source: ".bank 0\n.org $E000\nreset:  sei\n        csh                ; the fast clock\n        cld\n        ldx #$FF\n        txs\nforever: bra forever\nirq2:   rti\nirq1:   rti\ntimer:  rti\nnmi:    rti\n",
        layout: "machine = \"pcengine\"\nentry = \"reset\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "pcengine-cd",
        source_name: "main.asm",
        source: ".org $4000             ; RAM: the System Card loads the program here from the disc\nstart:  sei\n        st0 #VDC_CR        ; background and sprites off: the BIOS's picture goes\n        st1 #0\n        st2 #0\n        lda #RED\n        stz VCE_INDEX      ; colour 0: the picture turns red\n        stz VCE_INDEX+1\n        sta VCE_DATA\n        stz VCE_DATA+1\n        stz VCE_INDEX      ; colour 256: and the border\n        ldx #1\n        stx VCE_INDEX+1\n        sta VCE_DATA\n        stz VCE_DATA+1\nforever: bra forever\n",
        layout: "machine = \"pcengine-cd\"\nentry = \"start\"\n\n[options]\nsystem_card = \"syscard3.pce\"   # a System Card ROM of your own (1.0 to 3.0), next to this file or with a path: the BIOS\n                               # only boots a disc that carries the card's licence text, which is read from it\n",
        extra_sources: &[],
    },
    Template {
        machine: "nes",
        source_name: "main.asm",
        source: ".org $8000\nreset:  sei\n        cld\n        ldx #$FF\n        txs\nforever: jmp forever\nnmi:    rti\nirq:    rti\n",
        layout: "machine = \"nes\"\nentry = \"reset\"\n\n[options]\nmapper = 0\nmirroring = \"vertical\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "snes",
        source_name: "main.asm",
        source: ".org $808000\nreset:  sei\n        clc\n        xce                ; native mode\n        rep #$30           ; 16-bit registers\nforever: bra forever\nnmi:    rti\nirq:    rti\n",
        layout: "machine = \"snes\"\nentry = \"reset\"\n\n[options]\nmapping = \"lorom\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "genesis",
        source_name: "main.s",
        source: "        .org $200\nreset:  move.w  #$2700,sr\n        move.b  VERSION,d0      ; a console with a TMSS wants \"SEGA\" written first\n        andi.b  #$0F,d0\n        beq.s   notmss\n        move.l  #$53454741,TMSS\nnotmss: move.w  VDP_CTRL,d0     ; reading the status resets the control port\n        move.w  #$8004,VDP_CTRL ; register 0\n        move.w  #$8144,VDP_CTRL ; register 1: display on, mode 5\n        move.w  #$8700,VDP_CTRL ; register 7: the backdrop is palette 0 colour 0\n        move.l  #VDP_CRAM_WRITE,VDP_CTRL\n        move.w  #$000E,VDP_DATA ; colour 0 = red (----BBB-GGG-RRR-): the screen turns red\nforever: bra.s  forever\nvint:   rte\nhint:   rte\next:    rte\n",
        layout: "machine = \"genesis\"\nentry = \"reset\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "neogeo",
        source_name: "main.s",
        source: "        .org 0\n        dc.l    $10F300, $C00402 ; stack; reset: the BIOS starts and calls USER\n        dc.l    $C00408, $C0040E, $C00414 ; bus error, address error, illegal instruction: the BIOS's handlers\n        dc.l    none, none, none ; divide by zero, chk, trapv\n        dc.l    $C0041A, $C00420 ; privilege violation, trace\n        dc.l    none, none      ; line A, line F\n        dc.l    $C00426, $C00426, $C00426 ; reserved\n        dc.l    $C0042C         ; uninitialised interrupt\n        dc.l    $C00426, $C00426, $C00426, $C00426, $C00426, $C00426, $C00426, $C00426 ; reserved\n        dc.l    $C00432         ; spurious interrupt\n        dc.l    vblank          ; level 1: vertical blank\n        dc.l    timer           ; level 2: the timer\n        dc.l    reset_irq       ; level 3: the power-on interrupt\n        ds.b    $100-$70\n        dc.b    \"NEO-GEO\",0     ; $100: a cartridge, system version 0\n        dc.w    $0999           ; $108: the game number in BCD (options.ngh)\n        dc.l    $100000         ; $10A: the program ROM size\n        dc.l    $100000         ; $10E: the backup RAM block\n        dc.w    0               ; $112: its size\n        dc.b    2,0             ; $114: no eye catcher\n        dc.l    dips,dips,dips  ; $116: software DIPs (Japan, USA, Europe)\n        dc.w    $4EF9           ; $122: jmp USER\n        dc.l    user\n        dc.w    $4EF9           ; $128: jmp PLAYER_START\n        dc.l    player_start\n        dc.w    $4EF9           ; $12E: jmp DEMO_END\n        dc.l    demo_end\n        dc.w    $4EF9           ; $134: jmp COIN_SOUND\n        dc.l    coin_sound\n        ds.b    $182-$13A\n        dc.l    security        ; $182: SNK's security code, which the BIOS compares\ndips:   dc.b    \"RCB PROJECT     \" ; the game name, 16 characters\n        dc.b    $FF,$FF,$FF,$FF,$FF,$FF\n        dc.b    0,0,0,0,0,0,0,0,0,0\nsecurity:                       ; SNK's security code goes here: options.security in rcb.toml\n        ds.b    122\nuser:   move.b  d0,REG_DIPSW    ; kick the watchdog\n        move.b  BIOS_USER_REQUEST,d0\n        cmpi.b  #2,d0\n        bcc.s   game            ; 2 demo, 3 title: the program runs\n        jmp     SYSTEM_RETURN   ; 0 initialise, 1 eye catcher: nothing to do\ngame:   move.w  #$2000,sr\n        jsr     FIX_CLEAR       ; the BIOS's own screen goes\n        jsr     LSP_1ST\n        move.b  d0,REG_PALBANK0 ; show palette bank 0\n        move.w  #$4F00,PALETTE_BACKDROP ; the backdrop turns red\nforever: move.b d0,REG_DIPSW\n        bra.s   forever\nvblank: move.w  #4,REG_IRQACK   ; acknowledge first: the interrupt stays raised until then\n        move.b  d0,REG_DIPSW    ; kick the watchdog\n        btst    #7,BIOS_SYSTEM_MODE\n        bne.s   ours\n        jmp     SYSTEM_INT1     ; the BIOS's own frames\nours:   rte\ntimer:  move.w  #2,REG_IRQACK\n        rte\nreset_irq:\n        move.w  #1,REG_IRQACK\nnone:   rte\nplayer_start:\ndemo_end:\ncoin_sound:\n        rts\n",
        layout: "machine = \"neogeo\"\n\n[options]\nngh = 999\n# security = \"../roms/game-p1.p1\"  # SNK's security code, which the BIOS checks: the program file of a cartridge of your own\n",
        extra_sources: &[],
    },
    Template {
        machine: "amiga",
        source_name: "main.s",
        source: "        .text\nstart:  moveq   #0,d0         ; return code 0\n        rts\n",
        layout: "machine = \"amiga\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "x68000",
        source_name: "main.s",
        source: "        .text\nstart:  rts\n",
        layout: "machine = \"x68000\"\nentry = \"start\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "segacd",
        source_name: "ip.s",
        source: "        .org $FF0584       ; the main CPU starts here after the security code\nstart:  move.w  #$2700,sr\n        move.w  VDP_CTRL,d0     ; reading the status resets the control port\n        move.w  #$8144,VDP_CTRL ; register 1: display on, mode 5\n        move.w  #$8700,VDP_CTRL ; register 7: the backdrop is palette 0 colour 0\n        move.l  #VDP_CRAM_WRITE,VDP_CTRL\n        move.w  #$000E,VDP_DATA ; colour 0 = red: the backdrop behind the BIOS's licence screen turns red\nforever: bra.s  forever\n",
        layout: "machine = \"segacd\"\nname = \"MYGAME\"\n\n[options]\nregion = \"U\"\n# security = \"../discs/My Game (USA).bin\"   # Sega's region code: a disc of your own of the same region (.iso or the\n#                                            # track 1 .bin), or the 1412 bytes cut from one. The BIOS checks it.\n",
        extra_sources: &[(
            "sp.s",
            "        .org $6000         ; the sub CPU's module: header, then the entry table\n        dc.b    \"MAIN-RCB\",0,0,0,0 ; 11 characters and a zero\n        dc.b    0,1,0,0\n        dc.l    0,0,$20,0\nentries: dc.w   init-entries, main-entries, level2-entries, user-entries, 0\ninit:   rts\nmain:   bra.s   main\nlevel2: rts\nuser:   rts\n",
        )],
    },
    Template {
        machine: "sega32x",
        source_name: "main.s",
        source: "        .org $880800       ; the 68000 starts here after Sega's initial program\nstart:  move.w  #$2700,sr\n        cmpi.l  #$4D5F4F4B,MARS_COMM0 ; \"M_OK\": the master SH-2 is ready\n        bne.s   start\nslave_: cmpi.l  #$535F4F4B,MARS_COMM4 ; \"S_OK\"\n        bne.s   slave_\n        bset    #7,MARS_ADAPTER ; the SH-2s get the 32X's video\n        moveq   #0,d0\n        move.l  d0,MARS_COMM0   ; and may start\n        move.l  d0,MARS_COMM4\nforever: bra.s  forever\nvint:   rte\nhint:   rte\next:    rte\n",
        layout: "machine = \"sega32x\"\n\n[options]\n# security = \"../roms/My Game.32x\"   # Sega's initial program, which the console checks: a cartridge image of your own, or the\n#                                    # 1040 bytes at $3F0 of one. Without it the cartridge does not start.\n",
        extra_sources: &[(
            "sh2.asm",
            ".cpu sh2                    ; a source with this line is for the two SH-2s\n.include \"src/kit.inc\"\n        .org SH_SDRAM\n        .repeat 128             ; the vectors: every exception ends in a loop\n        .long   stop\n        .endrep\nstop:   bra     stop\n        nop\nslave:  bra     slave\n        nop\nmaster: mov.l   stack,r15\n        mov.l   comm,r1\nwait:   mov.l   @r1,r0          ; the 68000 clears \"M_OK\"\n        tst     r0,r0\n        bf      wait\n        mov.l   frame,r1        ; every line of the frame buffer shows the same 320 pixels, all of colour 0\n        mov.w   lines,r2\n        mov.w   first,r0\ntable:  mov.w   r0,@r1\n        dt      r2\n        bf/s    table\n        add     #2,r1\n        mov.l   pixels,r1\n        mov.w   words,r2\n        mov     #0,r0\nclear:  mov.w   r0,@r1\n        dt      r2\n        bf/s    clear\n        add     #2,r1\n        mov.l   vdp,r1\n        mov     #1,r0\n        mov.w   r0,@r1          ; packed pixels\n        mov.w   @($A,r1),r0     ; show the frame buffer written above\n        xor     #1,r0\n        mov.w   r0,@($A,r1)\n        mov.l   palette,r1\nblank:  mov.l   vdp,r2\n        mov.w   @($A,r2),r0     ; the palette is free in the blanks\n        shll16  r0\n        shll2   r0\n        shll    r0\n        bf      blank\n        mov     #$1F,r0\n        mov.w   r0,@r1          ; colour 0 = red: the screen turns red\nforever: bra    forever\n        nop\nlines:  .word   256\nfirst:  .word   256\nwords:  .word   160\n        .align 4\nstack:  .long   SH_SDRAM+$40000\ncomm:   .long   SH_COMM0\nframe:  .long   SH_FRAME\npixels: .long   SH_FRAME+$200\nvdp:    .long   SH_VDP_MODE\npalette: .long  SH_PALETTE\n",
        )],
    },
    Template {
        machine: "sms",
        source_name: "main.asm",
        source: ".org 0\n        jp start\n.org $38\n        reti                ; the video interrupt\n.org $66\n        retn                ; the pause button\n.org $80\nstart:  di\n        ld sp,STACK\n        ld hl,setup\n        ld b,setup_end-setup\n        ld c,VDP_CTRL\n        otir                ; display off: the screen shows the backdrop\n        ld a,$10            ; colour 16: the backdrop\n        out (VDP_CTRL),a\n        ld a,$C0\n        out (VDP_CTRL),a\n        ld a,RED\n        out (VDP_DATA),a\nforever: jr forever\nsetup:  .byte $04,$80, $80,$81, $00,$87\nsetup_end:\n",
        layout: "machine = \"sms\"\n",
        extra_sources: &[],
    },
    Template {
        machine: "gg",
        source_name: "main.asm",
        source: ".org 0\n        jp start\n.org $38\n        reti                ; the video interrupt\n.org $66\n        retn                ; the pause button\n.org $80\nstart:  di\n        ld sp,STACK\n        ld hl,setup\n        ld b,setup_end-setup\n        ld c,VDP_CTRL\n        otir                ; display off: the screen shows the backdrop\n        ld a,$20            ; colour 16: the backdrop (two bytes a colour)\n        out (VDP_CTRL),a\n        ld a,$C0\n        out (VDP_CTRL),a\n        ld a,RED & $FF\n        out (VDP_DATA),a\n        ld a,RED >> 8\n        out (VDP_DATA),a\nforever: jr forever\nsetup:  .byte $04,$80, $80,$81, $00,$87\nsetup_end:\n",
        layout: "machine = \"gg\"\n",
        extra_sources: &[],
    },
];

pub fn find(machine: &str) -> Option<&'static Template> {
    ALL.iter().find(|t| t.machine == machine)
}

/// The files of a new project: (path, text).
pub fn project(name: &str, t: &Template) -> Vec<(String, String)> {
    let sources = std::iter::once(t.source_name)
        .chain(t.extra_sources.iter().map(|(n, _)| *n))
        .map(|n| format!("\"src/{n}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let toml = format!(
        "# rcb project: `rcb build`, `rcb run`, `rcb debug`
{}
[project]
name = \"{name}\"
sources = [{}]
",
        t.layout, sources
    );
    let kit = crate::kits::find(t.machine).map_or("", |k| k.text);
    vec![
        ("rcb.toml".to_string(), toml),
        (
            format!("src/{}", t.source_name),
            format!(
                "; the machine's addresses and values: src/kit.inc (`rcb kit {}`)
.include \"src/kit.inc\"
{}",
                t.machine, t.source
            ),
        ),
        ("src/kit.inc".to_string(), kit.to_string()),
        (".gitignore".to_string(), "build/\n".to_string()),
    ]
    .into_iter()
    .chain(
        t.extra_sources
            .iter()
            .map(|(n, text)| (format!("src/{n}"), text.to_string())),
    )
    .collect()
}
