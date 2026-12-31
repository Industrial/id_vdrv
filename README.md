# id_vdrv

Crate `id_vdrv`, binary `vdrv`: Nix derivations parsed (the `.drv` ATerm and the JSON forms
`nix derivation show` and evaluation print), selected fields projected to JSON, and
content-addressed store paths computed, on [id_effect](https://crates.io/crates/id_effect)
0.13 and [id_vstore](https://github.com/Industrial/id_vstore). Formerly the `nixdrv` crate
of Industrial/assay (now [id_vassay](https://github.com/Industrial/id_vassay)), which uses
it for its derivation claims.

## What it does

A test of a Nix configuration often wants one thing from a derivation: its outputs, its
builder, an environment variable, the store path a fixed-output fetch will land at. `vdrv`
reads a derivation in whichever form it is given and prints the fields asked for as JSON,
and computes the store paths Nix computes, without Nix, a daemon or the store.

The ATerm parser, SHA-256 and Nix's base32 are id_vstore's, the store primitives the
Voltaic store tools share; the file/stdin source and the exit-code edge are
[id_vnixq](https://github.com/Industrial/id_vnixq)'s.

## Install

```sh
nix run github:Industrial/id_vdrv -- --help      # or as a flake input, tag-pinned
cargo install id_vdrv
```

As a library: `nixdrv = { package = "id_vdrv", version = "=0.1.0" }` keeps `nixdrv::…`
paths. Pin `id_effect = "=0.13.0"` too.

## Usage

```sh
vdrv parse [-f FILE]                       # a .drv or derivation JSON, as normalised JSON
vdrv project [-f FILE] --fields a,b,…      # only these fields
vdrv store-path parse PATH                 # hash, name and full path
vdrv store-path make-fixed --name N --method flat|recursive --hash-algo sha256 \
  --digest-hex HEX [--store-dir DIR]       # a fixed-output path, as Nix computes it
```

`-f`/`--file` defaults to `-` (stdin). The input is ATerm when it starts with `Derive`
(after whitespace), JSON otherwise. Fields for `project`: `name`, `outPath`, `outputs`,
`inputDrvs`, `inputSrcs`, `system` (or `platform`), `builder`, `args`, `env`, and `env.KEY`;
an unknown field is left out.

Exit codes: `0` ok; `1` a typed failure (unreadable input, not a derivation, an invalid
store path or argument); `2` usage errors; `101` a defect; `130` Ctrl-C.

## Configuration

None: everything is a flag. `--store-dir` defaults to `/nix/store`.

## Examples

```sh
$ vdrv store-path make-fixed --name foo --method flat --hash-algo sha256 \
    --digest-hex 0000000000000000000000000000000000000000000000000000000000000000
"/nix/store/a3qrxr9fv07qngjdfd543q16dz6907hh-foo"
$ vdrv project -f fixtures/simple.drv --fields outputs,system
{
  "outputs": {
    "out": "/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-simple-1.0"
  },
  "system": "x86_64-linux"
}
```

The first is the path `nix eval` gives the same fixed-output derivation.

## How it works

Pure derivation algebra (`parse_aterm` over id_vstore's `drv`, `parse_json`, `project`,
`ca`), the input bytes through the `DrvSource` capability (id_vnixq's `JsonSource`: a file
or stdin), each command an `Effect` returning a typed report rendered at the edge. See
[docs/README.md](docs/README.md).

## Development

`devenv shell -- check`, `bdd`, `lint`, `docs`, `coverage`, and `devenv test` (CI's gate).
The binary's behaviour is pinned in `tests/bin_contract.rs` against `tests/golden/`;
re-bless with `BLESS=1 cargo test --test bin_contract`.

The crate is Rust as it left assay; a port to Voltaic, and its tests to id_vbdd
scenarios, is the next step of the id_v* standard.
