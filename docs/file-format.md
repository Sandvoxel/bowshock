# The `.bowshock` and `.bowasm` container

Rocket (`.bowshock`) and assembly (`.bowasm`) files are one container: a fixed header, the metadata, an optional PNG thumbnail, then the document.

All numbers little-endian; the metadata and thumbnail sit at fixed offsets so a file browser can show them without inflating
the document (`peek`). The body is the CBOR map `{"rocket": <Rocket>, "materials": [<MaterialCopy>…]}` (an assembly: `"assembly"`).

| bytes  | content |
|--------|---------|
| 0..8   | the magic `BOWSHOCK` (an assembly: `BOWSHASM`) |
| 8..10  | major version (`u16`) of the writer's format (`FORMAT`) |
| 10..12 | minor version (`u16`) |
| 12..16 | the version a reader needs at least: major, minor (`u16`, `u16`, `Rocket::requires`) |
| 16..20 | length of the metadata (`u32`) |
| 20..24 | length of the thumbnail (`u32`, 0 = none) |
| 24..   | the metadata (`Meta`) as CBOR; then the thumbnail PNG; then the body: CBOR deflated |
