use std::collections::BTreeMap;
use std::fs;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use lzfse_rust::decode_bytes as lzfse_decode_bytes;
use prost::Message;
use snap::raw::Decoder;
use walkdir::WalkDir;
use zip::CompressionMethod;
use zip::ZipArchive;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

#[derive(Parser, Debug)]
#[command(name = "keynote_tool")]
#[command(about = "Rust PoC for Keynote package parsing", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Inspect .key/.iwa and report low-level IWA structure stats.
    Inspect {
        /// Input .key bundle, raw .iwa file, or directory containing .iwa files.
        input: PathBuf,
        /// Include per-file message type histogram.
        #[arg(short, long, default_value_t = false)]
        verbose: bool,
    },
    /// List files inside a .key bundle.
    Ls {
        /// Input .key file.
        input: PathBuf,
    },
    /// Unpack .key bundle into a directory.
    Unpack {
        /// Input .key file.
        input: PathBuf,
        /// Output directory (default: input without .key extension).
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Pack a directory back into a .key bundle.
    Pack {
        /// Input directory.
        input: PathBuf,
        /// Output .key file path.
        #[arg(short, long)]
        output: PathBuf,
    },
}

#[derive(Clone, PartialEq, Message)]
struct ArchiveInfo {
    #[prost(uint64, tag = "1")]
    identifier: u64,
    #[prost(message, repeated, tag = "2")]
    message_infos: Vec<MessageInfo>,
    #[prost(bool, tag = "3")]
    should_merge: bool,
}

#[derive(Clone, PartialEq, Message)]
struct MessageInfo {
    #[prost(uint32, tag = "1")]
    r#type: u32,
    #[prost(uint32, repeated, tag = "2")]
    version: Vec<u32>,
    #[prost(uint32, tag = "3")]
    length: u32,
}

#[derive(Default, Debug)]
struct IwaStats {
    compressed_bytes: usize,
    decompressed_bytes: usize,
    chunk_count: usize,
    archive_count: usize,
    message_count: usize,
    message_types: BTreeMap<u32, usize>,
}

fn read_varint_u64(buf: &[u8], offset: usize) -> Result<(u64, usize)> {
    let mut value: u64 = 0;
    let mut shift = 0u32;
    let mut idx = offset;
    while idx < buf.len() {
        let byte = buf[idx];
        idx += 1;
        value |= ((byte & 0x7f) as u64) << shift;
        if (byte & 0x80) == 0 {
            return Ok((value, idx - offset));
        }
        shift += 7;
        if shift >= 64 {
            bail!("varint overflow at offset {}", offset);
        }
    }
    bail!("unexpected EOF reading varint at offset {}", offset)
}

fn decompress_iwa(data: &[u8]) -> Result<IwaStats> {
    if data.starts_with(b"bvxn") {
        let mut decoded = Vec::new();
        lzfse_decode_bytes(data, &mut decoded).context("lzfse decode failed")?;
        let mut stats = IwaStats {
            compressed_bytes: data.len(),
            decompressed_bytes: decoded.len(),
            chunk_count: 1,
            ..IwaStats::default()
        };
        parse_archive_segments(&decoded, &mut stats)?;
        return Ok(stats);
    }

    let mut stats = IwaStats {
        compressed_bytes: data.len(),
        ..IwaStats::default()
    };

    let mut offset = 0usize;
    let mut uncompressed = Vec::new();
    while offset < data.len() {
        if offset + 4 > data.len() {
            bail!("truncated chunk header at byte {}", offset);
        }
        let header = &data[offset..offset + 4];
        if header[0] != 0x00 {
            bail!(
                "unexpected chunk header byte 0x{:02x} at byte {} (expected 0x00)",
                header[0],
                offset
            );
        }
        let payload_len =
            (header[1] as usize) | ((header[2] as usize) << 8) | ((header[3] as usize) << 16);
        offset += 4;
        if offset + payload_len > data.len() {
            bail!("truncated chunk payload at byte {}", offset);
        }
        let payload = &data[offset..offset + payload_len];
        offset += payload_len;
        stats.chunk_count += 1;

        let decompressed = match Decoder::new().decompress_vec(payload) {
            Ok(buf) => buf,
            Err(_) => payload.to_vec(),
        };
        uncompressed.extend_from_slice(&decompressed);
    }

    stats.decompressed_bytes = uncompressed.len();
    parse_archive_segments(&uncompressed, &mut stats)?;
    Ok(stats)
}

fn parse_archive_segments(buf: &[u8], stats: &mut IwaStats) -> Result<()> {
    let mut offset = 0usize;
    while offset < buf.len() {
        let (header_len_u64, varint_len) = read_varint_u64(buf, offset)?;
        let header_len =
            usize::try_from(header_len_u64).context("archive header length overflow")?;
        offset += varint_len;

        if offset + header_len > buf.len() {
            bail!("truncated ArchiveInfo at byte {}", offset);
        }
        let header_bytes = &buf[offset..offset + header_len];
        offset += header_len;

        let archive = ArchiveInfo::decode(header_bytes)
            .with_context(|| format!("failed decoding ArchiveInfo at byte {}", offset))?;

        let payload_len: usize = archive
            .message_infos
            .iter()
            .map(|m| usize::try_from(m.length).unwrap_or(0))
            .sum();
        if offset + payload_len > buf.len() {
            bail!(
                "archive payload exceeds buffer: offset={}, payload_len={}",
                offset,
                payload_len
            );
        }
        offset += payload_len;

        stats.archive_count += 1;
        stats.message_count += archive.message_infos.len();
        for info in archive.message_infos {
            *stats.message_types.entry(info.r#type).or_insert(0) += 1;
        }
    }
    Ok(())
}

fn read_file_bytes(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    file.read_to_end(&mut bytes)
        .with_context(|| format!("read {}", path.display()))?;
    Ok(bytes)
}

fn inspect_key_bundle(path: &Path, verbose: bool) -> Result<()> {
    let file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut zip = ZipArchive::new(file).with_context(|| format!("open zip {}", path.display()))?;

    let mut totals = IwaStats::default();
    let mut files_seen = 0usize;

    for idx in 0..zip.len() {
        let mut entry = zip.by_index(idx)?;
        let name = entry.name().to_string();
        if !name.ends_with(".iwa") || !name.contains("Index/") {
            continue;
        }
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .with_context(|| format!("read zip entry {}", name))?;
        let stats = decompress_iwa(&bytes).with_context(|| format!("decode {}", name))?;
        print_file_stats(&name, &stats, verbose);
        accumulate(&mut totals, &stats);
        files_seen += 1;
    }

    if files_seen == 0 {
        bail!("no Index/*.iwa entries found in {}", path.display());
    }

    println!(
        "\nTOTAL files={} chunks={} archives={} messages={} compressed={}B decompressed={}B",
        files_seen,
        totals.chunk_count,
        totals.archive_count,
        totals.message_count,
        totals.compressed_bytes,
        totals.decompressed_bytes
    );
    Ok(())
}

fn list_key_bundle(path: &Path) -> Result<()> {
    let file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut zip = ZipArchive::new(file).with_context(|| format!("open zip {}", path.display()))?;
    for idx in 0..zip.len() {
        let entry = zip.by_index(idx)?;
        println!("{}", entry.name());
    }
    Ok(())
}

fn safe_join(base: &Path, zip_name: &str) -> Result<PathBuf> {
    let mut out = PathBuf::from(base);
    for component in Path::new(zip_name).components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::Normal(name) => out.push(name),
            _ => bail!("unsafe zip path component in {}", zip_name),
        }
    }
    Ok(out)
}

fn default_unpack_output(input: &Path) -> Result<PathBuf> {
    if input
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("key"))
    {
        Ok(input.with_extension(""))
    } else {
        bail!(
            "cannot infer output dir for {}; pass --output",
            input.display()
        )
    }
}

fn unpack_key_bundle(input: &Path, output: Option<&Path>) -> Result<()> {
    let out_dir = match output {
        Some(p) => p.to_path_buf(),
        None => default_unpack_output(input)?,
    };
    fs::create_dir_all(&out_dir).with_context(|| format!("create {}", out_dir.display()))?;

    let file = File::open(input).with_context(|| format!("open {}", input.display()))?;
    let mut zip = ZipArchive::new(file).with_context(|| format!("open zip {}", input.display()))?;

    for idx in 0..zip.len() {
        let mut entry = zip.by_index(idx)?;
        let name = entry.name().to_string();
        if name.ends_with('/') {
            continue;
        }
        let target = safe_join(&out_dir, &name)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
        }
        let mut out =
            File::create(&target).with_context(|| format!("create {}", target.display()))?;
        std::io::copy(&mut entry, &mut out)
            .with_context(|| format!("write extracted {}", target.display()))?;
    }

    println!("Unpacked {} -> {}", input.display(), out_dir.display());
    Ok(())
}

fn pack_directory(input: &Path, output: &Path) -> Result<()> {
    if !input.is_dir() {
        bail!("pack input must be a directory: {}", input.display());
    }
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
        }
    }

    let file = File::create(output).with_context(|| format!("create {}", output.display()))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for entry in WalkDir::new(input).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let rel = path
            .strip_prefix(input)
            .with_context(|| format!("strip prefix {}", path.display()))?;
        let name = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");

        let mut buf = Vec::new();
        File::open(path)
            .with_context(|| format!("open {}", path.display()))?
            .read_to_end(&mut buf)
            .with_context(|| format!("read {}", path.display()))?;

        zip.start_file(&name, options)
            .with_context(|| format!("zip start file {}", name))?;
        zip.write_all(&buf)
            .with_context(|| format!("zip write {}", name))?;
    }

    zip.finish().context("finalize zip")?;
    println!("Packed {} -> {}", input.display(), output.display());
    Ok(())
}

fn inspect_iwa_file(path: &Path, verbose: bool) -> Result<()> {
    let bytes = read_file_bytes(path)?;
    let stats = decompress_iwa(&bytes).with_context(|| format!("decode {}", path.display()))?;
    print_file_stats(&path.display().to_string(), &stats, verbose);
    Ok(())
}

fn inspect_directory(path: &Path, verbose: bool) -> Result<()> {
    let mut totals = IwaStats::default();
    let mut files_seen = 0usize;

    for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let p = entry.path();
        if p.extension().and_then(|s| s.to_str()) != Some("iwa") {
            continue;
        }
        let bytes = read_file_bytes(p)?;
        let stats = decompress_iwa(&bytes).with_context(|| format!("decode {}", p.display()))?;
        print_file_stats(&p.display().to_string(), &stats, verbose);
        accumulate(&mut totals, &stats);
        files_seen += 1;
    }

    if files_seen == 0 {
        bail!("no .iwa files found under {}", path.display());
    }

    println!(
        "\nTOTAL files={} chunks={} archives={} messages={} compressed={}B decompressed={}B",
        files_seen,
        totals.chunk_count,
        totals.archive_count,
        totals.message_count,
        totals.compressed_bytes,
        totals.decompressed_bytes
    );
    Ok(())
}

fn print_file_stats(name: &str, stats: &IwaStats, verbose: bool) {
    println!(
        "{}: chunks={} archives={} messages={} compressed={}B decompressed={}B",
        name,
        stats.chunk_count,
        stats.archive_count,
        stats.message_count,
        stats.compressed_bytes,
        stats.decompressed_bytes
    );
    if verbose {
        let top: Vec<String> = stats
            .message_types
            .iter()
            .map(|(k, v)| format!("{}:{}", k, v))
            .collect();
        println!("  message_types: {}", top.join(", "));
    }
}

fn accumulate(total: &mut IwaStats, stats: &IwaStats) {
    total.compressed_bytes += stats.compressed_bytes;
    total.decompressed_bytes += stats.decompressed_bytes;
    total.chunk_count += stats.chunk_count;
    total.archive_count += stats.archive_count;
    total.message_count += stats.message_count;
    for (k, v) in &stats.message_types {
        *total.message_types.entry(*k).or_insert(0) += v;
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Inspect { input, verbose } => {
            if input.is_file() {
                if input
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("key"))
                {
                    inspect_key_bundle(&input, verbose)?;
                } else if input
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("iwa"))
                {
                    inspect_iwa_file(&input, verbose)?;
                } else {
                    bail!(
                        "unsupported input file {} (expected .key or .iwa)",
                        input.display()
                    );
                }
            } else if input.is_dir() {
                inspect_directory(&input, verbose)?;
            } else {
                bail!("input path not found: {}", input.display());
            }
        }
        Commands::Ls { input } => {
            if !input.is_file() {
                bail!("input path not found: {}", input.display());
            }
            list_key_bundle(&input)?;
        }
        Commands::Unpack { input, output } => {
            if !input.is_file() {
                bail!("input path not found: {}", input.display());
            }
            unpack_key_bundle(&input, output.as_deref())?;
        }
        Commands::Pack { input, output } => {
            pack_directory(&input, &output)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_single_byte() {
        let buf = [0x7f_u8];
        let (value, used) = read_varint_u64(&buf, 0).expect("decode varint");
        assert_eq!(value, 127);
        assert_eq!(used, 1);
    }

    #[test]
    fn varint_multi_byte() {
        let buf = [0xac_u8, 0x02_u8];
        let (value, used) = read_varint_u64(&buf, 0).expect("decode varint");
        assert_eq!(value, 300);
        assert_eq!(used, 2);
    }

    #[test]
    fn safe_join_rejects_parent_escape() {
        let base = Path::new("/tmp/out");
        let err = safe_join(base, "../evil").expect_err("must reject parent traversal");
        assert!(err.to_string().contains("unsafe zip path component"));
    }

    #[test]
    fn safe_join_accepts_normal_path() {
        let base = Path::new("/tmp/out");
        let out = safe_join(base, "Index/Slide-1.iwa").expect("safe join");
        assert!(out.ends_with("Index/Slide-1.iwa"));
    }

    #[test]
    fn default_unpack_output_strips_key_extension() {
        let input = Path::new("/tmp/sample.key");
        let out = default_unpack_output(input).expect("infer output");
        assert_eq!(out, PathBuf::from("/tmp/sample"));
    }
}
