# id_vdrv documentation

- [README](../README.md): what vdrv does, install, usage, exit codes, examples.
- [AGENTS.md](../AGENTS.md): layout, commands, rules, gotchas, releases.

## Design in short

- **One model** (`Derivation`, `DerivationOutput`): the ATerm (through id_vstore's `drv`)
  and every JSON form parse into it; an empty output hash is `None`.
- **Projection** (`project`, `project_map`): the fields a caller names, as a JSON object;
  unknown fields are left out, so a claim can ask for a field a form lacks.
- **Store paths** (`ca`): libstore's `makeStorePath` fingerprint
  (`type:sha256:<hex>:<storeDir>:<name>`), SHA-256, XOR-folded to 20 bytes, in Nix's base32.
  Fixed-output paths: recursive SHA-256 is `source`; flat is `output:out` over
  `fixed:out:sha256:<hex>:`. Text paths carry their references in the type.
- **Effects**: the input bytes come through `DrvSource` (id_vnixq's `JsonSource`: a file or
  stdin), commands return typed reports, `nixq::edge` maps failures to exit codes.
