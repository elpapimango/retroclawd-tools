# Input mapping

What a PC keyboard and gamepad do on each machine of the emulator with no configuration (2026-12-24). The emulator is the source:
`assets/controllers/layouts.toml` holds the gamepad layouts and the extra keys, the end of its `retroclawd.example.toml` lists them machine by
machine, and `cargo test -p retroclawd machine_tests` there fails when a machine has a control nothing presses.

| Machines | Gamepads | Keys no PC key is named after | Left out, and why |
|---|---|---|---|
| ZX81 | none: no joystick | none | |
| ZX Spectrum | pad 1 | none | `<=` `<>` `>=`: right Shift with Q, W, E |
| CPC 464, 664, 6128 | pads 1-2, two buttons | none | analogue stick: only a Plus has the port |
| CPC Plus, GX4000 | pads 1-2, three buttons; the stick also moves the analogue joystick | none | |
| C64 | pads 1-2 | none (Escape is Run/Stop, Alt the Commodore key) | paddles: the host mouse, option `mouse`. The emulated machine has no Restore key |
| C128 | pads 1-2 | Alt, 40/80 Display | the emulated machine has no Restore key |
| VIC-20 | pad 1 | Run/Stop, Commodore, Restore | |
| Atari 800 | pads 1-4; Start, Select and Option too | Start, Select, Option, Break, Inverse | |
| Atari 800XL, 65XE, 130XE | pads 1-2; Start, Select and Option too | the same and Help | |
| Atari ST, Mega ST | pads 1-2 | Help, Undo, numeric `(` `)` | |
| Atari STE | pads 1-2, on the joystick and the enhanced port | the same | |
| Atari 2600 | joystick ports 1-2; Select, Reset and the two difficulty and TV switches | the switches | no keypads, driving controller or light gun |
| Atari 5200 | pads 1-4, Start, Pause, Reset and the keypad | keypad keys for pad 1 | keys 4-9 of pads 2-4 are not on any key |
| Atari 7800 | two joysticks with two buttons; Select, Pause, Reset and difficulty | the console switches | no light gun |
| Atari Lynx | pad, A, B, Option 1, Option 2, Pause | Option 1, Option 2, Pause | one player: the machine |
| Amiga 500, 500+, 1200 | pads 1-2, two buttons | Help, numeric `(` `)`, the European key, both Amiga keys | |
| X68000, X68030 | pads 1-2, two buttons | with Ctrl: F1-F5 are XF1-XF5, F6-F8 Kana, Romaji and Code Input, Home Help, End Break, Insert Copy, Delete Register, Backspace Symbol, Page Up and Page Down Hiragana and Full Width, numeric Enter and `.` its `=` and `,`, Num Lock the front INTERRUPT switch; Shift+End `_`; both Alts are Opt.1 and Opt.2 | |
| Amiga CD32 | pads 1-2, all seven buttons (red, blue, yellow, green, reverse, forward, play); pad 1 also on the keyboard | - | no keyboard on the machine |
| PC Engine, PC Engine CD | pads 1-2 | none | |
| Mega Drive, Mega-CD, 32X | pads 1-4, six buttons | none | |
| Master System, Game Gear, SG-1000 | pads 1-2 | none | |
| SC-3000 | pads 1-2 | both buttons, Reset, cursor keys, Func, Graph, Eng, pi, `@` `^` yen `:` `[` `]` | typing by character (`--layout symbolic`, paste): the adapter does not say what its keys type |
| Neo Geo | pads 1-2, with Start, Select and coin | none | |
| NES, SNES | pads 1-2 | none | |
| Game Boy, Game Boy Color | pad 1, with Start and Select | none | one player: the machine |
| arcade | pads 1-2, two buttons; Select is the coin | none (5, 6 coins, 9 service) | |

Punctuation has no key of its own on many of these machines; the symbolic layout (`--layout symbolic`, or a keymap such as `us-c64`)
presses it by the character typed.
