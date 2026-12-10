# ABI: HuC6280

**Status: PLANNED. Not started. Needs owner sign-off before any backend uses it.**

No rcc backend exists. This file records which ABI document the backend needs and the starting point proposed in
`docs/rcc-architecture-review.md` (Part 8). Nothing here is implemented or verified. The ABI version string is
`abi-huc6280-v1`; the compiler's target table would carry it, and the object file would not (review, 8.1).

Machines this ABI serves: PC Engine, PC Engine CD (second backend)

## Proposed starting point (from the architecture review, 8.2)

- 8/16/16/32; 16-bit logical pointers, MPR bank for far data later; little endian; no alignment.
- First argument bytes in zero-page pseudo-registers, the rest on a software C stack; result in `A` or `A:X`; hardware stack at `$2100`.
- Bank 0 fixed for code and runtime; the `$2000` page is RAM for zero page and stack. Banking needs the RCO2 object format or a new expression operator (review, 10).

## Still to be written before sign-off

- The exact register and zero-page assignment, with the values checked against vendor documentation.
- The startup and interrupt-entry code each platform's packager would pair with it.
- Conformance tests that compile a fixed set of functions and run them on the CPU core, checking argument placement, return values and preserved registers (review, 8.4).
- The platform memory-model documents below, one per machine.

Platform memory-model documents needed (planned): `pcengine.md`, `pcengine-cd.md`.
