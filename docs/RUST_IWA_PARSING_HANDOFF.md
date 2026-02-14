# Rust IWA Parsing - Handoff

## Status
Native protobuf types generated and compiling. IWA decompression works. Archive parsing needs debugging.

## What's Done
1. **prost-build integration** - `build.rs` compiles 33 .proto files from `protos/versions/14.5/`
2. **Generated types** - `src/generated/*.rs` (30K+ lines) with all Keynote types
3. **IWA decompression** - `src/iwa.rs` handles snappy chunks correctly
4. **Test infrastructure** - Tests in `src/main.rs` (`iwa_tests`, `debug_tests`)

## Current Issue
Archive parsing fails with "invalid wire type" when decoding ArchiveInfo.

**Debug output shows:**
- Raw: 878 bytes, starts with `00 6a 03 00` (snappy header)
- Decompressed: 1612 bytes, starts with `39 08 af f2 f7 01 12 32...`

**Python parses this as:**
- 15 archives in the file
- First archive: id=4061487, 1 object (SlideArchive)

## The Format (from Python codec.py)
```
IWA file = snappy chunks (0x00 + 3-byte len + compressed data)
Decompressed = sequence of archives
Each archive = varint(length) + ArchiveInfo protobuf + objects
```

`get_archive_info_and_remainder()` in codec.py:
```python
msg_len, new_pos = _DecodeVarint32(buf, 0)  # First varint is ArchiveInfo length
msg_buf = buf[new_pos : new_pos + msg_len]   # That many bytes = ArchiveInfo
return ArchiveInfo.FromString(msg_buf), buf[new_pos + msg_len:]  # Rest = objects
```

## What Needs Fixing
The `parse_archives()` function in `src/iwa.rs` reads two varints (total len, then info len) but the format is:
- varint: ArchiveInfo length (NOT total length)
- ArchiveInfo protobuf bytes
- objects (lengths from message_infos)
- Next archive starts immediately after

## Files
- `rust_poc/keynote_tool/src/iwa.rs` - IWA parser (needs fix)
- `rust_poc/keynote_tool/src/generated/` - Proto types
- `rust_poc/keynote_tool/build.rs` - Proto compilation

## Test Command
```bash
cd ~/keynote-parser/rust_poc/keynote_tool
cargo test iwa_tests -- --nocapture
```
