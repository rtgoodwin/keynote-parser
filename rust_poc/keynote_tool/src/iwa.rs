//! Native IWA (iWork Archive) parsing

use anyhow::{Context, Result, bail};
use lzfse_rust::decode_bytes as lzfse_decode;
use prost::Message;
use snap::raw::Decoder as SnappyDecoder;

use crate::generated::tsp;

/// Decompress IWA data (snappy or LZFSE)
pub fn decompress_iwa(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() >= 4 && &data[0..4] == b"bvxn" {
        let mut output = vec![0u8; data.len() * 10];
        let len =
            lzfse_decode(data, &mut output).map_err(|e| anyhow::anyhow!("LZFSE error: {:?}", e))?;
        output.truncate(len as usize);
        return Ok(output);
    }

    let mut result = Vec::new();
    let mut pos = 0;

    while pos < data.len() {
        if data[pos] != 0x00 {
            bail!("Invalid chunk header at {}", pos);
        }

        let len_bytes = [data[pos + 1], data[pos + 2], data[pos + 3], 0];
        let chunk_len = u32::from_le_bytes(len_bytes) as usize;
        pos += 4;

        if pos + chunk_len > data.len() {
            bail!("Chunk overflow");
        }

        let chunk = &data[pos..pos + chunk_len];
        pos += chunk_len;

        let mut decoder = SnappyDecoder::new();
        match decoder.decompress_vec(chunk) {
            Ok(d) => result.extend(d),
            Err(_) => result.extend_from_slice(chunk),
        }
    }

    Ok(result)
}

fn read_varint(data: &[u8]) -> Result<(u64, usize)> {
    let mut value: u64 = 0;
    let mut shift = 0;

    for (i, &byte) in data.iter().enumerate() {
        value |= ((byte & 0x7F) as u64) << shift;
        if byte & 0x80 == 0 {
            return Ok((value, i + 1));
        }
        shift += 7;
        if shift > 63 {
            bail!("Varint too long");
        }
    }
    bail!("Incomplete varint")
}

#[derive(Debug)]
pub struct Archive {
    pub identifier: u64,
    pub objects: Vec<ArchiveObject>,
}

#[derive(Debug)]
pub struct ArchiveObject {
    pub message_type: u32,
    pub data: Vec<u8>,
}

/// Parse archives from decompressed IWA data
pub fn parse_archives(data: &[u8]) -> Result<Vec<Archive>> {
    let mut archives = Vec::new();
    let mut pos = 0;

    while pos < data.len() {
        // Archive framing follows Python codec.py:
        //   varint(info_len) + ArchiveInfo(info_len bytes) + object payload bytes
        let (info_len, info_vlen) =
            read_varint(&data[pos..]).context("reading ArchiveInfo length")?;
        if info_len == 0 {
            bail!("zero ArchiveInfo length at position {}", pos);
        }

        let info_start = pos + info_vlen;
        let info_end = info_start + info_len as usize;
        if info_end > data.len() {
            bail!(
                "ArchiveInfo length {} exceeds data at pos {}",
                info_len,
                pos
            );
        }

        let info_data = &data[info_start..info_end];
        let info = tsp::ArchiveInfo::decode(info_data).context("decoding ArchiveInfo")?;

        let identifier = info.identifier.unwrap_or(0);

        // Objects are laid out immediately after ArchiveInfo in the same stream.
        let objects_data = &data[info_end..];

        let mut objects = Vec::new();
        let mut obj_pos = 0;

        for msg_info in &info.message_infos {
            let msg_len = msg_info.length as usize;
            if obj_pos + msg_len > objects_data.len() {
                break;
            }

            objects.push(ArchiveObject {
                message_type: msg_info.r#type,
                data: objects_data[obj_pos..obj_pos + msg_len].to_vec(),
            });
            obj_pos += msg_len;
        }

        archives.push(Archive {
            identifier,
            objects,
        });

        let next_pos = info_end + obj_pos;
        if next_pos <= pos {
            bail!("non-advancing archive parser at position {}", pos);
        }
        pos = next_pos;
    }

    Ok(archives)
}

// ============================================================
// IWA WRITING (pack direction)
// ============================================================

fn write_varint(value: u64) -> Vec<u8> {
    let mut result = Vec::new();
    let mut v = value;
    loop {
        let mut byte = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            byte |= 0x80;
        }
        result.push(byte);
        if v == 0 {
            break;
        }
    }
    result
}

/// Serialize archives to uncompressed IWA format
pub fn serialize_archives(archives: &[Archive]) -> Result<Vec<u8>> {
    let mut result = Vec::new();
    
    for archive in archives {
        // Build ArchiveInfo
        let mut message_infos = Vec::new();
        let mut object_data: Vec<u8> = Vec::new();
        
        for obj in &archive.objects {
            message_infos.push(tsp::MessageInfo {
                r#type: obj.message_type,
                version: vec![],
                length: obj.data.len() as u32,
                field_infos: vec![],
                object_references: vec![],
                data_references: vec![],
                base_message_index: None,
                diff_merge_version: vec![],
                diff_field_path: None,
                fields_to_remove: vec![],
                diff_read_version: vec![],
            });
            object_data.extend(&obj.data);
        }
        
        let archive_info = tsp::ArchiveInfo {
            identifier: Some(archive.identifier),
            message_infos,
            should_merge: None,
        };
        
        // Encode ArchiveInfo
        let info_bytes = archive_info.encode_to_vec();
        
        // Write: varint(info_len) + info_bytes + object_data
        result.extend(write_varint(info_bytes.len() as u64));
        result.extend(info_bytes);
        result.extend(object_data);
    }
    
    Ok(result)
}

/// Compress data into IWA snappy chunks
pub fn compress_iwa(data: &[u8]) -> Result<Vec<u8>> {
    use snap::raw::Encoder;
    
    let mut result = Vec::new();
    let mut pos = 0;
    const CHUNK_SIZE: usize = 65536; // 64KB chunks
    
    while pos < data.len() {
        let end = (pos + CHUNK_SIZE).min(data.len());
        let chunk = &data[pos..end];
        
        // Snappy compress
        let mut encoder = Encoder::new();
        let compressed = encoder.compress_vec(chunk)
            .map_err(|e| anyhow::anyhow!("Snappy compression failed: {}", e))?;
        
        // Write chunk header: 0x00 + 3-byte LE length
        result.push(0x00);
        let len_bytes = (compressed.len() as u32).to_le_bytes();
        result.extend_from_slice(&len_bytes[0..3]);
        result.extend(compressed);
        
        pos = end;
    }
    
    Ok(result)
}

/// Full IWA pack: serialize archives + compress
pub fn pack_iwa(archives: &[Archive]) -> Result<Vec<u8>> {
    let uncompressed = serialize_archives(archives)?;
    compress_iwa(&uncompressed)
}

#[cfg(test)]
mod write_tests {
    use super::*;
    
    #[test]
    fn test_varint_encode() {
        assert_eq!(write_varint(1), vec![1]);
        assert_eq!(write_varint(127), vec![127]);
        assert_eq!(write_varint(128), vec![128, 1]);
        assert_eq!(write_varint(300), vec![0xAC, 0x02]);
    }
    
    #[test]
    fn test_roundtrip_simple() {
        let archives = vec![
            Archive {
                identifier: 12345,
                objects: vec![
                    ArchiveObject {
                        message_type: 1000,
                        data: vec![1, 2, 3, 4],
                    }
                ],
            }
        ];
        
        // Pack then unpack
        let packed = pack_iwa(&archives).unwrap();
        let decompressed = decompress_iwa(&packed).unwrap();
        let parsed = parse_archives(&decompressed).unwrap();
        
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].identifier, 12345);
        assert_eq!(parsed[0].objects.len(), 1);
        assert_eq!(parsed[0].objects[0].message_type, 1000);
        assert_eq!(parsed[0].objects[0].data, vec![1, 2, 3, 4]);
    }
}

#[cfg(test)]
mod real_file_tests {
    use super::*;
    use std::fs;
    
    #[test]
    fn test_roundtrip_real_metadata() {
        // Use a real IWA file
        let path = "/private/tmp/SINGLE_SLIDE_BLANK_v22_body_single_drop_layer.key.unpacked/Index/Metadata.iwa";
        if !std::path::Path::new(path).exists() {
            eprintln!("Skipping real file test - file not found");
            return;
        }
        
        let data = fs::read(path).unwrap();
        
        // Decompress and parse
        let decompressed = decompress_iwa(&data).unwrap();
        let archives = parse_archives(&decompressed).unwrap();
        
        println!("Parsed {} archives", archives.len());
        for (i, arch) in archives.iter().enumerate() {
            println!("  Archive {}: id={}, {} objects", i, arch.identifier, arch.objects.len());
        }
        
        // Re-serialize
        let repacked = pack_iwa(&archives).unwrap();
        
        // Re-parse
        let decompressed2 = decompress_iwa(&repacked).unwrap();
        let archives2 = parse_archives(&decompressed2).unwrap();
        
        // Compare
        assert_eq!(archives.len(), archives2.len(), "Archive count mismatch");
        for (a1, a2) in archives.iter().zip(archives2.iter()) {
            assert_eq!(a1.identifier, a2.identifier, "Identifier mismatch");
            assert_eq!(a1.objects.len(), a2.objects.len(), "Object count mismatch");
            for (o1, o2) in a1.objects.iter().zip(a2.objects.iter()) {
                assert_eq!(o1.message_type, o2.message_type, "Message type mismatch");
                assert_eq!(o1.data, o2.data, "Object data mismatch");
            }
        }
    }
}
