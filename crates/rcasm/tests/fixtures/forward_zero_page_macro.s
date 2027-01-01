        .org $c000
        .macro get
        lda later       ; reported once although it runs twice
        .endm
        get
        get
later = $20
