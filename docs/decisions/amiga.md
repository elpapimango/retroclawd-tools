# Amiga decisions

- **rcdisk `.adf`: `rm` and `rename` are refused.** Reason: the `rc-amiga` format crate has no delete or rename; adding them belongs in retroclawd-core.
- **rcdisk `.adz` (gzip of `.adf`) is not handled.** Reason: the emulator reads it, but rcdisk has no decompression dependency; `gunzip` first.
- **Amiga 1200 (68EC020): use `--cpu 68020`.** Reason: rcasm and rcdis parse `68020` but not `68EC020`; the EC differs only in its 24-bit address bus.
- **rcasset: deferred.** Reason: planar bitmap, copper and sprite data formats are not specified.
