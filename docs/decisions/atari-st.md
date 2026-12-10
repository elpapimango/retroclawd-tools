# Atari ST decisions

- **rcsnap: the raw `.stc` cartridge is not handled.** Reason: it is a bare ROM image with no header to read or write.
- **rcasset: deferred.** Reason: ST low/medium/high resolution bitplane conversion is not specified and no template uses it.
- **rcdisk `.msa` write packs runs of four or more equal bytes and any `E5`.** Reason: this is the common rule from the public MSA description and was not checked against the original tool.
