//! Native IWA (iWork Archive) parsing

use anyhow::{Result, bail, Context};
use prost::Message;
use snap::raw::Decoder as SnappyDecoder;
use lzfse_rust::decode_bytes as lzfse_decode;

use crate::generated::tsp;

/// Decompress IWA data (snappy or LZFSE)
pub fn decompress_iwa(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() >= 4 && &data[0..4] == b"bvxn" {
        let mut output = vec![0u8; data.len() * 10];
        let len = lzfse_decode(data, &mut output)
            .map_err(|e| anyhow::anyhow!("LZFSE error: {:?}", e))?;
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
        let (info_len, info_vlen) = read_varint(&data[pos..])
            .context("reading ArchiveInfo length")?;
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
        let info = tsp::ArchiveInfo::decode(info_data)
            .context("decoding ArchiveInfo")?;
        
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
        
        archives.push(Archive { identifier, objects });

        let next_pos = info_end + obj_pos;
        if next_pos <= pos {
            bail!("non-advancing archive parser at position {}", pos);
        }
        pos = next_pos;
    }
    
    Ok(archives)
}
