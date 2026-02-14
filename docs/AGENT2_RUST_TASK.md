# Agent2 Task: Fix Native Rust IWA Parsing

## Context
Protobuf types are generated and working (30K+ lines in `rust_poc/keynote_tool/src/generated/`).
IWA decompression works. Archive parsing fails.

## Location
`~/keynote-parser/rust_poc/keynote_tool/src/iwa.rs`

## The Problem
The `parse_archives()` function fails with "invalid wire type" when decoding ArchiveInfo.

**Current (wrong) approach:**
```rust
// Reads: varint(total_len) | varint(info_len) | ArchiveInfo | objects
let (archive_len, vlen) = read_varint(&data[pos..])?;
let (info_len, info_vlen) = read_varint(archive_data)?;
```

**Correct format (from Python keynote_parser/codec.py):**
```python
def get_archive_info_and_remainder(buf):
    msg_len, new_pos = _DecodeVarint32(buf, 0)  # ArchiveInfo length
    msg_buf = buf[new_pos : new_pos + msg_len]   # ArchiveInfo bytes
    return ArchiveInfo.FromString(msg_buf), buf[new_pos + msg_len:]
```

The format is simply:
```
varint(archiveinfo_len) | ArchiveInfo proto | object payloads...
```

Each archive follows immediately after the previous one's objects.

## Test Data
```bash
# Decompressed IWA data starts with:
# 0x39 (57) = varint for ArchiveInfo length
# Then 57 bytes of ArchiveInfo protobuf
# Then object payloads (lengths from message_infos)

# Python successfully parses this as 15 archives
python3 -c "
from keynote_parser.codec import IWAFile
iwa = IWAFile.from_buffer(open('/tmp/rust_raw_test/Index/Slide-4061487.iwa', 'rb').read())
print(f'{len(iwa.chunks[0].archives)} archives')
for a in iwa.chunks[0].archives[:3]:
    print(f'  id={a.header.identifier}, {len(a.objects)} objects')
"
# Output: 15 archives, first is id=4061487 (SlideArchive)
```

## Fix Required
Update `parse_archives()` in `src/iwa.rs`:

```rust
pub fn parse_archives(data: &[u8]) -> Result<Vec<Archive>> {
    let mut archives = Vec::new();
    let mut pos = 0;
    
    while pos < data.len() {
        // Read ArchiveInfo length
        let (info_len, vlen) = read_varint(&data[pos..])?;
        pos += vlen;
        
        if info_len == 0 || pos + info_len as usize > data.len() {
            break;
        }
        
        // Decode ArchiveInfo
        let info_data = &data[pos..pos + info_len as usize];
        let info = tsp::ArchiveInfo::decode(info_data)?;
        pos += info_len as usize;
        
        let identifier = info.identifier.unwrap_or(0);
        
        // Read objects based on message_infos
        let mut objects = Vec::new();
        for msg_info in &info.message_infos {
            let obj_len = msg_info.length as usize;
            if pos + obj_len > data.len() {
                break;
            }
            objects.push(ArchiveObject {
                message_type: msg_info.r#type,
                data: data[pos..pos + obj_len].to_vec(),
            });
            pos += obj_len;
        }
        
        archives.push(Archive { identifier, objects });
    }
    
    Ok(archives)
}
```

## Test Command
```bash
cd ~/keynote-parser/rust_poc/keynote_tool
cargo test iwa_tests -- --nocapture
```

## Success Criteria
- Test passes, finds 15 archives
- First archive has identifier 4061487
- Can decode SlideArchive from first object

## Bonus: Decode Actual Types
Once parsing works, try decoding the actual protobuf:
```rust
use crate::generated::kn::SlideArchive;
let slide = SlideArchive::decode(&archive.objects[0].data)?;
println!("Slide has {} drawables", slide.owned_drawables.len());
```
