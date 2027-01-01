early = $20
        .org $c000
        lda early
        lda $0020       ; a literal that asks for the absolute form
        sta early,x
        jmp $c000
