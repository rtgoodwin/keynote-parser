# `keynote_tool` Rust PoC

Rust proof-of-concept for Keynote package operations plus a high-level deck DSL.

## Current capability

- Noun-first CLI structure:
  - `pkg ...`
  - `deck ...`
  - `shape ...`
  - `text ...`
  - `image ...`
  - `object ...`
  - `slide ...`
- Package I/O:
  - list/unpack/pack `.key`
  - inspect `.key`, `.iwa`, or unpacked dir
  - IWA decode: snappy-chunked and LZFSE (`bvxn`)
- Deck DSL:
  - `deck apply` (`deck.yaml` -> `.key`)
  - `deck export` (`.key` -> `deck.yaml`)
  - `deck validate`
- Unpacked-edit operations wired via existing Python tools:
  - shape add
  - text add/find-replace/export
  - image add
  - object bounds/delete/move/resize/reorder
  - slide inspect

## Quick start

```bash
cd rust_poc/keynote_tool
cargo build
```

Show CLI help:

```bash
cargo run -- --help
```

## Command groups

Package operations:

```bash
cargo run -- pkg inspect /path/to/file.key
cargo run -- pkg inspect /path/to/file.key --verbose
cargo run -- pkg ls /path/to/file.key
cargo run -- pkg unpack /path/to/file.key --output /tmp/unpacked_key
cargo run -- pkg pack /tmp/unpacked_key --output /tmp/repacked.key
```

Deck DSL:

```bash
cargo run -- deck validate examples/deck.yaml
cargo run -- deck apply examples/deck.yaml --output /tmp/dsl_output.key
cargo run -- deck export /path/to/file.key --output /tmp/deck.yaml
```

Shape:

```bash
cargo run -- shape add /tmp/unpacked_key --type rect --x 100 --y 120 --width 220 --height 100 --color "#33AAFF"
```

Text:

```bash
cargo run -- text add /tmp/unpacked_key --text "Hello" --style body --x 150 --y 240
cargo run -- text find-replace /tmp/unpacked_key --find "Draft" --replace "Final"
cargo run -- text export /tmp/unpacked_key --format json --output /tmp/text.json
```

Image:

```bash
cargo run -- image add /tmp/unpacked_key --image ./logo.png --x 80 --y 80 --width 120
```

Object/slide utilities:

```bash
cargo run -- object bounds /tmp/unpacked_key --output /tmp/bounds.json
cargo run -- object move /tmp/unpacked_key --id 4061497 --dx 10 --dy 5
cargo run -- object resize /tmp/unpacked_key --id 4061497 --scale 1.1
cargo run -- object reorder /tmp/unpacked_key --id 4061497 --to-front
cargo run -- object delete /tmp/unpacked_key --id 4061497
cargo run -- slide inspect /tmp/unpacked_key --verbose
```

## Compatibility aliases

Legacy verb-first commands are still accepted as hidden aliases:
`inspect`, `ls`, `unpack`, `pack`, `apply`, `export`, `validate`.

## Deck DSL (current)

```yaml
template: /absolute/or/relative/template.key
slides:
  - objects:
      - type: shape
        shape: rect
        x: 100
        y: 100
        width: 200
        height: 120
        fill: "#FF0000"
```

## Verified in this repo

- Package roundtrip (`pkg unpack -> pkg pack -> pkg inspect`) works on `GRADIENT.key`.
- Repacked aggregate inspect totals match original:
  - `files=25`
  - `chunks=29`
  - `archives=931`
  - `messages=937`
  - `compressed=117268B`
  - `decompressed=429905B`
- `deck apply` shape workflow validated:
  - `deck validate /tmp/deck_apply_shape.yaml` passes
  - `deck apply /tmp/deck_apply_shape.yaml -o /tmp/deck_apply_shape.key` succeeds
  - unpacked output contains newly added `TSD.ShapeArchive` + `TSD.ShapeStyleArchive`
- New noun commands validated in one flow on a fresh unpacked deck:
  - `shape add`, `text add`, `text find-replace`, `text export`
  - `object bounds`, `object move`, `object resize`, `object reorder`
  - `image add`, `slide inspect`

## Limitations

- Deck DSL `deck apply` currently supports shape objects only.
- Deck DSL `deck apply` currently targets first slide only (multi-slide placement pending).
- `deck apply/export` currently shell out to `keynote-parser`.
- Object-edit command groups shell out to existing scripts in `tools/`.
- Python tool execution requires an interpreter with `PyYAML`:
  - `keynote-parser` must be in `PATH`
  - `KEYNOTE_TOOL_PYTHON` can override interpreter selection
