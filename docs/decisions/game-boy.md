# Game Boy decisions (2026-12-31)

- **No tool handles the Game Boy yet.** Reason: the tools build their encoders from the published processor crates, and `sm83` is in the emulator only.
  retroclawd issue 372 moves it and adds the assembler, disassembler, `.gb` target, template and header info.
