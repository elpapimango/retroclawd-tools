        .org $c000
        lda later       ; widened: LDA has a zero-page form
        sta later,x     ; widened
        lda later,y     ; LDA has no zero-page,Y form
        jmp later       ; JMP is always absolute
        lda #later      ; an immediate
        beq near        ; a branch
near:   lda far         ; does not fit zero page
        rts
later = $20
far = $1234
