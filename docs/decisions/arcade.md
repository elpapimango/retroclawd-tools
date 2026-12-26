# arcade: what the tools do not do

| Decision | Reason |
|---|---|
| No `rcb` template, no `rcld` target | an arcade board runs only its own ROMs; there is no program of the user's to build or load |
| No `rcdisk`, `rctape`, `rcsnap`, `rcchd` work | the media are zip sets of ROM chips, read by the emulator |
| No `rcasset` conversion yet | tile and sprite formats differ by board; decide with a second board |
