# ABI: SH-2

**Status: PLANNED. Not started. Needs owner sign-off before any backend uses it.**

No rcc backend exists. This file records which ABI document the backend needs. Nothing here is implemented or verified, and
the architecture review (`docs/rcc-architecture-review.md`) does not cover this processor. The ABI version string is `abi-sh2-v1`.

Machines this ABI serves: Sega 32X (master and slave SH-2)

## Proposed starting point

- 32-bit `int`, `long` and pointers; big endian; natural alignment (the processor raises an address error otherwise).
- The first four arguments in `r4-r7`, the rest on the stack; result in `r0`; `r8-r14` kept by the callee, `r15` the stack, `PR` the return address.
- Constants in literal pools behind each function (`mov.l label,rn` reaches 1020 bytes, `mov.w` 510).

## Still to be written before sign-off

- The exact register assignment, checked against the processor maker's compiler documentation.
- What `MACH`, `MACL` and `GBR` hold across a call; the delay slot rules the code generator keeps.
- The startup code of each processor, the interrupt entry, and which data is cached, cache-through or shared between the two.
- Conformance tests that compile a fixed set of functions and run them on `rc-sh2`.
