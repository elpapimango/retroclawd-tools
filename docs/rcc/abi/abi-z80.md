# ABI: Z80

**Status: PLANNED. Not started. Needs owner sign-off before any backend uses it.**

No rcc backend exists. This file records which ABI document the backend needs and the starting point proposed in
`docs/rcc-architecture-review.md` (Part 8). Nothing here is implemented or verified. The ABI version string is
`abi-z80-v1`; the compiler's target table would carry it, and the object file would not (review, 8.1).

Machines this ABI serves: ZX81, ZX Spectrum, Amstrad CPC; the Z80 sound CPUs of Genesis and Neo Geo

## Proposed starting point (from the architecture review, 8.2)

The architecture review proposes backends only for the 68000, HuC6280, 6502 and 65C816. A Z80 ABI is not proposed there; this file records that one would be needed if the owner adds Z80 targets. No starting values exist.

## Still to be written before sign-off

- The exact register and zero-page assignment, with the values checked against vendor documentation.
- The startup and interrupt-entry code each platform's packager would pair with it.
- Conformance tests that compile a fixed set of functions and run them on the CPU core, checking argument placement, return values and preserved registers (review, 8.4).
- The platform memory-model documents below, one per machine.

Platform memory-model documents needed (planned): `zx81.md`, `spectrum.md`, `cpc.md`.
