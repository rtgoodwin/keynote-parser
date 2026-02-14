# `keynote_tool` Rust PoC

Rust proof-of-concept for core Keynote package operations: list, unpack, pack, and low-level IWA inspection.

## Current capability

- Read `.key` bundles and enumerate entries.
- Unpack `.key` bundles to a directory.
- Pack directories back into `.key` bundles.
- Inspect IWA streams from:
  - `.key` bundles (`Index/*.iwa`)
  - raw `.iwa` files
  - directories containing `.iwa` files
- Decode both common IWA framing variants:
  - chunked/snappy framing (`0x00 + 3-byte length`)
  - LZFSE streams (`bvxn`)
- Parse `TSP.ArchiveInfo` and `MessageInfo` metadata to report archive/message counts and message type histogram.

## Quick start

```bash
cd rust_poc/keynote_tool
cargo build
```

Show CLI help:

```bash
cargo run -- --help
```

## Commands

Inspect a `.key` bundle:

```bash
cargo run -- inspect /path/to/file.key
cargo run -- inspect /path/to/file.key --verbose
```

Inspect a raw `.iwa`:

```bash
cargo run -- inspect /path/to/Index/Slide-1234.iwa
```

Inspect all `.iwa` under a directory:

```bash
cargo run -- inspect /path/to/unpacked_bundle
```

List entries in a `.key`:

```bash
cargo run -- ls /path/to/file.key
```

Unpack a `.key`:

```bash
cargo run -- unpack /path/to/file.key --output /tmp/unpacked_key
```

Pack a directory:

```bash
cargo run -- pack /tmp/unpacked_key --output /tmp/repacked.key
```

## Verified in this repo

- Roundtrip (`unpack -> pack -> inspect`) works on `GRADIENT.key`.
- Repacked file produced the same aggregate inspect totals as original:
  - `files=25`
  - `chunks=29`
  - `archives=931`
  - `messages=937`
  - `compressed=117268B`
  - `decompressed=429905B`

## Limitations

- No semantic decode/edit of specific archive payload messages yet.
- No direct write-back of modified IWA payload structures yet.
- Zip output is functionally valid but not byte-identical to original bundles.
