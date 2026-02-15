use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
mod generated;
mod iwa;
use std::fs;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use clap::{Args, Parser, Subcommand};
use image::ImageReader;
use serde::{Deserialize, Serialize};
use serde_json::json;
use serde_yaml::Value;
use sha1::{Digest, Sha1};
use tempfile::TempDir;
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
    /// Package-level operations (.key/.iwa I/O).
    Pkg {
        #[command(subcommand)]
        command: PkgCommand,
    },
    /// Deck DSL operations.
    Deck {
        #[command(subcommand)]
        command: DeckCommand,
    },
    /// Shape operations on unpacked decks.
    Shape {
        #[command(subcommand)]
        command: ShapeCommand,
    },
    /// Text operations on unpacked decks.
    Text {
        #[command(subcommand)]
        command: TextCommand,
    },
    /// Image operations on unpacked decks.
    Image {
        #[command(subcommand)]
        command: ImageCommand,
    },
    /// Generic object operations on unpacked decks.
    Object {
        #[command(subcommand)]
        command: ObjectCommand,
    },
    /// Slide-level inspection operations.
    Slide {
        #[command(subcommand)]
        command: SlideCommand,
    },

    // Compatibility aliases (kept for existing scripts/workflows).
    #[command(name = "inspect", hide = true)]
    InspectCompat(PkgInspectArgs),
    #[command(name = "ls", hide = true)]
    LsCompat(PkgLsArgs),
    #[command(name = "unpack", hide = true)]
    UnpackCompat(PkgUnpackArgs),
    #[command(name = "pack", hide = true)]
    PackCompat(PkgPackArgs),
    #[command(name = "apply", hide = true)]
    ApplyCompat(DeckApplyArgs),
    #[command(name = "export", hide = true)]
    ExportCompat(DeckExportArgs),
    #[command(name = "validate", hide = true)]
    ValidateCompat(DeckValidateArgs),
}

#[derive(Subcommand, Debug)]
enum PkgCommand {
    /// Inspect .key/.iwa and report low-level IWA structure stats.
    Inspect(PkgInspectArgs),
    /// List files inside a .key bundle.
    Ls(PkgLsArgs),
    /// Unpack .key bundle into a directory.
    Unpack(PkgUnpackArgs),
    /// Pack a directory back into a .key bundle.
    Pack(PkgPackArgs),
}

#[derive(Subcommand, Debug)]
enum DeckCommand {
    /// Apply high-level deck spec (YAML/JSON) to a template .key file.
    Apply(DeckApplyArgs),
    /// Export a .key file to high-level deck spec (YAML/JSON).
    Export(DeckExportArgs),
    /// Validate deck spec schema/rules without applying.
    Validate(DeckValidateArgs),
}

#[derive(Subcommand, Debug)]
enum ShapeCommand {
    /// Add shape object to first slide in unpacked deck.
    Add(ShapeAddArgs),
    /// Custom path shape operations.
    Path {
        #[command(subcommand)]
        command: ShapePathCommand,
    },
}

#[derive(Subcommand, Debug)]
enum ShapePathCommand {
    /// Add a shape from custom path elements JSON.
    Add(ShapePathAddArgs),
}

#[derive(Subcommand, Debug)]
enum TextCommand {
    /// Add text box to first slide in unpacked deck.
    Add(TextAddArgs),
    /// Find and replace text across StorageArchives.
    FindReplace(TextFindReplaceArgs),
    /// Export text content from StorageArchives.
    Export(TextExportArgs),
}

#[derive(Subcommand, Debug)]
enum ImageCommand {
    /// Add image object to first slide in unpacked deck.
    Add(ImageAddArgs),
}

#[derive(Subcommand, Debug)]
enum ObjectCommand {
    /// Output drawable bounds on a slide.
    Bounds(ObjectBoundsArgs),
    /// Delete object by archive ID.
    Delete(ObjectDeleteArgs),
    /// Move object by absolute or relative coordinates.
    Move(ObjectMoveArgs),
    /// Resize object by size or scale.
    Resize(ObjectResizeArgs),
    /// Reorder objects in z-order.
    Reorder(ObjectReorderArgs),
}

#[derive(Subcommand, Debug)]
enum SlideCommand {
    /// List slide archive IDs and drawable counts.
    List(SlideListArgs),
    /// Inspect unpacked slide contents.
    Inspect(SlideInspectArgs),
    /// Duplicate a slide with full metadata registration.
    Duplicate(SlideDuplicateArgs),
    /// Reorder slides in ShowArchive.slideTree.
    Reorder(SlideReorderArgs),
    /// Delete a slide and associated metadata registrations.
    Delete(SlideDeleteArgs),
}

#[derive(Args, Debug, Clone)]
struct PkgInspectArgs {
    /// Input .key bundle, raw .iwa file, or directory containing .iwa files.
    input: PathBuf,
    /// Include per-file message type histogram.
    #[arg(short, long, default_value_t = false)]
    verbose: bool,
}

#[derive(Args, Debug, Clone)]
struct PkgLsArgs {
    /// Input .key file.
    input: PathBuf,
}

#[derive(Args, Debug, Clone)]
struct PkgUnpackArgs {
    /// Input .key file.
    input: PathBuf,
    /// Output directory (default: input without .key extension).
    #[arg(short, long)]
    output: Option<PathBuf>,
}

#[derive(Args, Debug, Clone)]
struct PkgPackArgs {
    /// Input directory.
    input: PathBuf,
    /// Output .key file path.
    #[arg(short, long)]
    output: PathBuf,
}

#[derive(Args, Debug, Clone)]
struct DeckApplyArgs {
    /// Path to deck spec (deck.yaml/deck.json).
    spec: PathBuf,
    /// Output .key file path.
    #[arg(short, long)]
    output: PathBuf,
}

#[derive(Args, Debug, Clone)]
struct DeckExportArgs {
    /// Input .key file.
    input: PathBuf,
    /// Output deck spec path (.yaml/.yml/.json).
    #[arg(short, long)]
    output: PathBuf,
}

#[derive(Args, Debug, Clone)]
struct DeckValidateArgs {
    /// Path to deck spec (deck.yaml/deck.json).
    spec: PathBuf,
}

#[derive(Args, Debug, Clone)]
#[command(
    after_help = "Examples:\n  keynote_tool shape add ./deck --type rect --x 120 --y 120 --width 640 --height 280 --color \"#0F172A\"\n  keynote_tool shape add ./deck --type rect --x 120 --y 120 --width 640 --height 280 --gradient \"#FF6B6B,#4ECDC4\" --gradient-type radial\n  keynote_tool shape add ./deck --type rect --x 120 --y 120 --width 640 --height 280 --gradient \"#F97316,#FACC15,#60A5FA\" --gradient-type linear --gradient-angle 35\n\nColor syntax:\n  - Hex must include '#': \"#RRGGBB\"\n  - Named colors: red, blue, green, orange, gray, etc.\n  - RGB floats in 0..1: \"1,0,0\""
)]
struct ShapeAddArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    /// Shape kind: rect, oval, circle, line, roundrect, triangle, star, arrow.
    #[arg(long = "type", default_value = "rect")]
    shape_type: String,
    #[arg(long, default_value_t = 100.0)]
    x: f64,
    #[arg(long, default_value_t = 100.0)]
    y: f64,
    #[arg(long, short = 'w', default_value_t = 200.0)]
    width: f64,
    #[arg(long, short = 'H', default_value_t = 100.0)]
    height: f64,
    #[arg(long)]
    x2: Option<f64>,
    #[arg(long)]
    y2: Option<f64>,
    #[arg(long, short = 'r', default_value_t = 20.0)]
    radius: f64,
    /// Solid fill color. Hex must include '#', e.g. '#FF6B6B'. Use 'transparent' or 'none' for stroke-only.
    #[arg(long, short = 'c', default_value = "blue")]
    color: String,
    /// Comma-separated gradient stops, e.g. '#FF6B6B,#4ECDC4' or 'red,orange,yellow'.
    #[arg(long)]
    gradient: Option<String>,
    /// Gradient type: linear or radial.
    #[arg(long = "gradient-type", default_value = "linear")]
    gradient_type: String,
    /// Gradient angle in degrees (linear gradients only).
    #[arg(long = "gradient-angle", default_value_t = 0.0)]
    gradient_angle: f64,
    #[arg(long = "stroke-width", default_value_t = 0.0)]
    stroke_width: f64,
    /// Stroke color. Hex must include '#', e.g. '#111827'.
    #[arg(long = "stroke-color", default_value = "black")]
    stroke_color: String,
    #[arg(long, default_value_t = 1.0)]
    opacity: f64,
    #[arg(long, default_value_t = 0.0)]
    angle: f64,
}

#[derive(Args, Debug, Clone)]
#[command(
    after_help = "Examples:\n  keynote_tool shape path add ./deck --path-file ./bolt_path.json --x 300 --y 220 --width 520 --height 520 --gradient \"#00E5FF,#8B5CF6\"\n  keynote_tool shape path add ./deck --path-json '[{\"type\":\"moveTo\",\"points\":[{\"x\":0,\"y\":0}]},{\"type\":\"lineTo\",\"points\":[{\"x\":100,\"y\":40}]},{\"type\":\"lineTo\",\"points\":[{\"x\":40,\"y\":120}]},{\"type\":\"closeSubpath\"}]' --x 200 --y 200 --width 400 --height 400 --color \"#22D3EE\"\n\nPath JSON format:\n  - Array of elements, or object with \"elements\" array\n  - Each element requires \"type\": moveTo | lineTo | curveTo | closeSubpath\n  - \"points\" is required for moveTo/lineTo/curveTo; omitted for closeSubpath"
)]
struct ShapePathAddArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    /// JSON file containing path elements (array or {\"elements\":[...]}).
    #[arg(long = "path-file")]
    path_file: Option<PathBuf>,
    /// Inline JSON path elements.
    #[arg(long = "path-json")]
    path_json: Option<String>,
    #[arg(long, default_value_t = 100.0)]
    x: f64,
    #[arg(long, default_value_t = 100.0)]
    y: f64,
    #[arg(long, short = 'w', default_value_t = 200.0)]
    width: f64,
    #[arg(long, short = 'H', default_value_t = 200.0)]
    height: f64,
    /// Solid fill color. Hex must include '#', e.g. '#FF6B6B'. Use 'transparent' or 'none' for stroke-only.
    #[arg(long, short = 'c', default_value = "blue")]
    color: String,
    /// Comma-separated gradient stops, e.g. '#FF6B6B,#4ECDC4' or 'red,orange,yellow'.
    #[arg(long)]
    gradient: Option<String>,
    /// Gradient type: linear or radial.
    #[arg(long = "gradient-type", default_value = "linear")]
    gradient_type: String,
    /// Gradient angle in degrees (linear gradients only).
    #[arg(long = "gradient-angle", default_value_t = 0.0)]
    gradient_angle: f64,
    #[arg(long = "stroke-width", default_value_t = 0.0)]
    stroke_width: f64,
    /// Stroke color. Hex must include '#', e.g. '#111827'.
    #[arg(long = "stroke-color", default_value = "black")]
    stroke_color: String,
    #[arg(long, default_value_t = 1.0)]
    opacity: f64,
    #[arg(long, default_value_t = 0.0)]
    angle: f64,
}

#[derive(Args, Debug, Clone)]
struct TextAddArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    #[arg(long)]
    text: Option<String>,
    #[arg(long, default_value_t = 200.0)]
    x: f64,
    #[arg(long, default_value_t = 300.0)]
    y: f64,
    #[arg(long, default_value_t = 400.0)]
    width: f64,
    #[arg(long, default_value_t = 100.0)]
    height: f64,
    #[arg(long, default_value = "body")]
    style: String,
    #[arg(long, default_value_t = 1.0)]
    opacity: f64,
    #[arg(long, default_value_t = 0.0)]
    angle: f64,
    #[arg(long = "list-styles", default_value_t = false)]
    list_styles: bool,
}

#[derive(Args, Debug, Clone)]
struct TextFindReplaceArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    #[arg(long)]
    find: String,
    #[arg(long)]
    replace: String,
    #[arg(long)]
    slide: Option<String>,
}

#[derive(Args, Debug, Clone)]
struct TextExportArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    #[arg(long, default_value = "json", value_parser = ["json", "csv"])]
    format: String,
    #[arg(long)]
    output: Option<PathBuf>,
}

#[derive(Args, Debug, Clone)]
struct ImageAddArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    #[arg(long)]
    image: PathBuf,
    #[arg(long, default_value_t = 200.0)]
    x: f64,
    #[arg(long, default_value_t = 200.0)]
    y: f64,
    #[arg(long)]
    width: Option<f64>,
    #[arg(long)]
    height: Option<f64>,
    #[arg(long, default_value_t = 1.0)]
    opacity: f64,
    #[arg(long, default_value_t = 0.0)]
    angle: f64,
}

#[derive(Args, Debug, Clone)]
struct ObjectBoundsArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    #[arg(long)]
    slide: Option<String>,
    #[arg(long)]
    output: Option<PathBuf>,
}

#[derive(Args, Debug, Clone)]
struct ObjectDeleteArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    #[arg(long = "id")]
    object_id: String,
}

#[derive(Args, Debug, Clone)]
struct ObjectMoveArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    #[arg(long = "id")]
    object_id: String,
    #[arg(long)]
    x: Option<f64>,
    #[arg(long)]
    y: Option<f64>,
    #[arg(long)]
    dx: Option<f64>,
    #[arg(long)]
    dy: Option<f64>,
}

#[derive(Args, Debug, Clone)]
struct ObjectResizeArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    #[arg(long = "id")]
    object_id: String,
    #[arg(long, short = 'w')]
    width: Option<f64>,
    #[arg(long, short = 'H')]
    height: Option<f64>,
    #[arg(long, short = 's')]
    scale: Option<f64>,
}

#[derive(Args, Debug, Clone)]
struct ObjectReorderArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    #[arg(long = "list", short = 'l', default_value_t = false)]
    list: bool,
    #[arg(long = "id")]
    object_id: Option<String>,
    #[arg(long = "to-front", default_value_t = false)]
    to_front: bool,
    #[arg(long = "to-back", default_value_t = false)]
    to_back: bool,
    #[arg(long = "index")]
    index: Option<i32>,
    #[arg(long = "swap", num_args = 2, value_names = ["ID1", "ID2"])]
    swap: Option<Vec<String>>,
}

#[derive(Args, Debug, Clone)]
struct SlideInspectArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    #[arg(short = 'v', long, default_value_t = false)]
    verbose: bool,
}

#[derive(Args, Debug, Clone)]
struct SlideListArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
}

#[derive(Args, Debug, Clone)]
struct SlideDuplicateArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    /// 1-based source slide index from ShowArchive.slideTree.slides.
    #[arg(long, short = 's')]
    source: usize,
    /// Optional 1-based insertion position (defaults to directly after source).
    #[arg(long, short = 'p')]
    position: Option<usize>,
}

#[derive(Args, Debug, Clone)]
struct SlideReorderArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    /// 1-based source slide index.
    #[arg(long, short = 's')]
    source: usize,
    /// 1-based target slide index.
    #[arg(long, short = 't')]
    target: usize,
}

#[derive(Args, Debug, Clone)]
struct SlideDeleteArgs {
    /// Path to unpacked Keynote directory.
    unpacked_dir: PathBuf,
    /// 1-based source slide index to delete.
    #[arg(long, short = 's')]
    source: usize,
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

static UUID_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Deserialize, Serialize)]
struct DeckSpec {
    template: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    slides: Vec<SlideSpec>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
struct SlideSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(default)]
    objects: Vec<ObjectSpec>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum ObjectSpec {
    Shape(ShapeObject),
    Text(TextObject),
    Image(ImageObject),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct ShapeObject {
    #[serde(
        default = "default_shape_kind",
        skip_serializing_if = "is_default_shape_kind"
    )]
    shape: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fill: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stroke: Option<StrokeSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    opacity: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    angle: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gradient: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gradient_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gradient_angle: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<Vec<PathElementSpec>>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct StrokeSpec {
    width: f64,
    color: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct PathPointSpec {
    x: f64,
    y: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct PathElementSpec {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    points: Vec<PathPointSpec>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct TextObject {
    content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    opacity: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    angle: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct ImageObject {
    path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    opacity: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    angle: Option<f64>,
}

#[derive(Debug)]
struct ShapeRecord {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    angle: Option<f64>,
    style_id: Option<String>,
}

// Native get_bounds implementation
#[derive(Debug, Serialize)]
struct BoundsEntry {
    id: String,
    #[serde(rename = "type")]
    obj_type: String,
    x: Option<f64>,
    y: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
}

fn find_slide_yaml(unpacked_dir: &Path) -> Result<PathBuf> {
    let index_dir = unpacked_dir.join("Index");
    if !index_dir.exists() {
        bail!("Missing Index directory: {}", index_dir.display());
    }

    let mut slides: Vec<PathBuf> = std::fs::read_dir(&index_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("Slide-") && n.ends_with(".yaml"))
                .unwrap_or(false)
        })
        .collect();

    slides.sort();
    slides
        .into_iter()
        .next()
        .ok_or_else(|| anyhow::anyhow!("No slide files found in {}", index_dir.display()))
}

fn extract_geometry(obj: &Value) -> (Option<f64>, Option<f64>, Option<f64>, Option<f64>) {
    // Try various paths to find geometry
    let paths: &[&[&str]] = &[
        &["super", "super", "super", "geometry"],
        &["super", "super", "geometry"],
        &["super", "geometry"],
        &["geometry"],
    ];

    for path in paths {
        let mut current = obj;
        let mut found = true;
        for &key in *path {
            if let Some(next) = current.get(key) {
                current = next;
            } else {
                found = false;
                break;
            }
        }

        if found {
            if let (Some(pos), Some(size)) = (current.get("position"), current.get("size")) {
                let x = pos.get("x").and_then(|v| v.as_f64());
                let y = pos.get("y").and_then(|v| v.as_f64());
                let w = size.get("width").and_then(|v| v.as_f64());
                let h = size.get("height").and_then(|v| v.as_f64());
                if x.is_some() || y.is_some() {
                    return (x, y, w, h);
                }
            }
        }
    }
    (None, None, None, None)
}

fn classify_drawable(obj: &Value) -> &'static str {
    let pbtype = obj.get("_pbtype").and_then(|v| v.as_str()).unwrap_or("");

    if pbtype.contains("ImageArchive") || pbtype.contains("MovieArchive") {
        return "image";
    }
    if pbtype == "TSWP.ShapeInfoArchive" {
        if obj
            .get("isTextBox")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            return "text";
        }
        return "shape";
    }
    if pbtype == "KN.PlaceholderArchive" {
        if obj
            .get("super")
            .and_then(|s| s.get("isTextBox"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            return "text";
        }
        return "shape";
    }
    "shape"
}

fn native_get_bounds(unpacked_dir: &Path) -> Result<Vec<BoundsEntry>> {
    let slide_path = find_slide_yaml(unpacked_dir)?;
    let slide_content = std::fs::read_to_string(&slide_path)?;
    let slide_data: Value = serde_yaml::from_str(&slide_content)?;

    // Build archive index from all YAML files
    let mut archive_index: HashMap<String, Value> = HashMap::new();
    let index_dir = unpacked_dir.join("Index");

    for entry in std::fs::read_dir(&index_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("yaml") {
            continue;
        }

        let content = std::fs::read_to_string(&path)?;
        let data: Value = serde_yaml::from_str(&content).unwrap_or(Value::Null);

        if let Some(chunks) = data.get("chunks").and_then(|c| c.as_sequence()) {
            for chunk in chunks {
                if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                    for archive in archives {
                        let id_str = archive
                            .get("header")
                            .and_then(|h| h.get("identifier"))
                            .map(|i| match i {
                                Value::Number(n) => n.to_string(),
                                Value::String(s) => s.clone(),
                                _ => String::new(),
                            })
                            .unwrap_or_default();

                        if !id_str.is_empty() {
                            if let Some(objs) = archive.get("objects").and_then(|o| o.as_sequence())
                            {
                                if let Some(first_obj) = objs.first() {
                                    archive_index.insert(id_str, first_obj.clone());
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Find slide archive and drawable IDs
    let mut drawable_ids: Vec<String> = Vec::new();

    if let Some(chunks) = slide_data.get("chunks").and_then(|c| c.as_sequence()) {
        for chunk in chunks {
            if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                for archive in archives {
                    if let Some(objs) = archive.get("objects").and_then(|o| o.as_sequence()) {
                        for obj in objs {
                            if obj.get("_pbtype").and_then(|p| p.as_str())
                                == Some("KN.SlideArchive")
                            {
                                // Extract drawable IDs from drawablesZOrder
                                if let Some(z_order) =
                                    obj.get("drawablesZOrder").and_then(|z| z.as_sequence())
                                {
                                    for entry in z_order {
                                        if let Some(id) = entry.get("identifier") {
                                            let id_str = match id {
                                                Value::Number(n) => n.to_string(),
                                                Value::String(s) => s.clone(),
                                                _ => continue,
                                            };
                                            drawable_ids.push(id_str);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Build output
    let mut results: Vec<BoundsEntry> = Vec::new();
    for id in drawable_ids {
        let mut entry = BoundsEntry {
            id: id.clone(),
            obj_type: "shape".to_string(),
            x: None,
            y: None,
            width: None,
            height: None,
        };

        if let Some(obj) = archive_index.get(&id) {
            entry.obj_type = classify_drawable(obj).to_string();
            let (x, y, w, h) = extract_geometry(obj);
            entry.x = x;
            entry.y = y;
            entry.width = w;
            entry.height = h;
        }

        results.push(entry);
    }

    Ok(results)
}

fn default_shape_kind() -> String {
    "rect".to_string()
}

fn is_default_shape_kind(value: &String) -> bool {
    value == "rect"
}

fn count_snappy_chunks(data: &[u8]) -> Result<usize> {
    if data.starts_with(b"bvxn") {
        return Ok(1);
    }

    let mut chunks = 0usize;
    let mut offset = 0usize;
    while offset < data.len() {
        if offset + 4 > data.len() {
            bail!("truncated chunk header at byte {}", offset);
        }
        if data[offset] != 0x00 {
            bail!(
                "unexpected chunk header byte 0x{:02x} at byte {} (expected 0x00)",
                data[offset],
                offset
            );
        }
        let payload_len = (data[offset + 1] as usize)
            | ((data[offset + 2] as usize) << 8)
            | ((data[offset + 3] as usize) << 16);
        offset += 4;
        if offset + payload_len > data.len() {
            bail!("truncated chunk payload at byte {}", offset);
        }
        offset += payload_len;
        chunks += 1;
    }

    Ok(chunks)
}

fn decompress_iwa(data: &[u8]) -> Result<IwaStats> {
    let decompressed = iwa::decompress_iwa(data).context("decompress iwa payload")?;
    let archives = iwa::parse_archives(&decompressed).context("parse decompressed archives")?;

    let mut stats = IwaStats {
        compressed_bytes: data.len(),
        decompressed_bytes: decompressed.len(),
        chunk_count: count_snappy_chunks(data)?,
        ..IwaStats::default()
    };

    for archive in archives {
        let _archive_id = archive.identifier;
        stats.archive_count += 1;
        stats.message_count += archive.objects.len();
        for object in archive.objects {
            let _payload_len = object.data.len();
            *stats.message_types.entry(object.message_type).or_insert(0) += 1;
        }
    }

    Ok(stats)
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
    if let Some(parent) = output.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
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

fn has_yaml_archives(input: &Path) -> bool {
    if !input.is_dir() {
        return false;
    }
    WalkDir::new(input)
        .max_depth(4)
        .into_iter()
        .filter_map(|e| e.ok())
        .any(|entry| {
            entry.file_type().is_file()
                && entry
                    .path()
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.ends_with(".iwa.yaml"))
        })
}

fn run_keynote_parser_pack(input: &Path, output: &Path) -> Result<()> {
    let mut cmd = Command::new("keynote-parser");
    cmd.arg("pack").arg(input).arg("-o").arg(output);
    run_command(cmd, "keynote-parser pack")
}

fn run_keynote_parser_unpack(input: &Path, output: Option<&Path>) -> Result<()> {
    let mut cmd = Command::new("keynote-parser");
    cmd.arg("unpack").arg(input);
    if let Some(out) = output {
        cmd.arg("-o").arg(out);
    }
    run_command(cmd, "keynote-parser unpack")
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

fn run_command(mut command: Command, label: &str) -> Result<()> {
    let output = command
        .output()
        .with_context(|| format!("failed to spawn command for {}", label))?;
    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!(
            "command failed for {} (status: {}):\nstdout:\n{}\nstderr:\n{}",
            label,
            output
                .status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "signal".to_string()),
            stdout,
            stderr
        );
    }
    Ok(())
}

fn load_deck_spec(path: &Path) -> Result<DeckSpec> {
    let raw = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    if path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
    {
        return serde_json::from_str(&raw)
            .with_context(|| format!("parse JSON spec {}", path.display()));
    }

    match serde_yaml::from_str::<DeckSpec>(&raw) {
        Ok(spec) => Ok(spec),
        Err(yaml_err) => match serde_json::from_str::<DeckSpec>(&raw) {
            Ok(spec) => Ok(spec),
            Err(json_err) => bail!(
                "failed to parse spec {} as YAML ({}) or JSON ({})",
                path.display(),
                yaml_err,
                json_err
            ),
        },
    }
}

fn write_deck_spec(path: &Path, spec: &DeckSpec) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }

    let serialized = if path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
    {
        serde_json::to_string_pretty(spec).context("serialize deck spec as JSON")?
    } else {
        serde_yaml::to_string(spec).context("serialize deck spec as YAML")?
    };

    fs::write(path, serialized).with_context(|| format!("write {}", path.display()))?;
    Ok(())
}

fn validate_deck_spec(spec: &DeckSpec) -> Result<()> {
    if spec.template.trim().is_empty() {
        bail!("deck spec requires a non-empty template path");
    }
    if spec.slides.is_empty() {
        bail!("deck spec requires at least one slide");
    }

    let valid_shapes = [
        "rect",
        "rectangle",
        "oval",
        "ellipse",
        "circle",
        "line",
        "roundrect",
        "roundedrect",
        "triangle",
        "star",
        "arrow",
        "path",
    ];

    for (slide_idx, slide) in spec.slides.iter().enumerate() {
        for (obj_idx, obj) in slide.objects.iter().enumerate() {
            match obj {
                ObjectSpec::Shape(shape) => {
                    let shape_name = shape.shape.to_lowercase();
                    if !valid_shapes.contains(&shape_name.as_str()) {
                        bail!(
                            "slide {} object {}: unsupported shape '{}'",
                            slide_idx,
                            obj_idx,
                            shape.shape
                        );
                    }
                    if shape.width <= 0.0 || shape.height <= 0.0 {
                        bail!(
                            "slide {} object {}: width/height must be > 0",
                            slide_idx,
                            obj_idx
                        );
                    }
                    if let Some(opacity) = shape.opacity
                        && !(0.0..=1.0).contains(&opacity)
                    {
                        bail!(
                            "slide {} object {}: opacity must be between 0.0 and 1.0",
                            slide_idx,
                            obj_idx
                        );
                    }
                    if let Some(stroke) = &shape.stroke
                        && stroke.width < 0.0
                    {
                        bail!(
                            "slide {} object {}: stroke.width must be >= 0",
                            slide_idx,
                            obj_idx
                        );
                    }
                    if shape_name == "path" {
                        let path = shape.path.as_ref().ok_or_else(|| {
                            anyhow::anyhow!(
                                "slide {} object {}: shape 'path' requires non-empty 'path' elements",
                                slide_idx,
                                obj_idx
                            )
                        })?;
                        if path.is_empty() {
                            bail!(
                                "slide {} object {}: shape 'path' requires non-empty 'path' elements",
                                slide_idx,
                                obj_idx
                            );
                        }
                        for (elem_idx, elem) in path.iter().enumerate() {
                            let kind = elem.kind.trim();
                            match kind {
                                "moveTo" | "lineTo" => {
                                    if elem.points.is_empty() {
                                        bail!(
                                            "slide {} object {} path element {} ('{}') requires at least 1 point",
                                            slide_idx,
                                            obj_idx,
                                            elem_idx,
                                            kind
                                        );
                                    }
                                }
                                "curveTo" => {
                                    if elem.points.len() < 3 {
                                        bail!(
                                            "slide {} object {} path element {} ('curveTo') requires at least 3 points",
                                            slide_idx,
                                            obj_idx,
                                            elem_idx
                                        );
                                    }
                                }
                                "closeSubpath" => {}
                                _ => {
                                    bail!(
                                        "slide {} object {} path element {} has unsupported type '{}'",
                                        slide_idx,
                                        obj_idx,
                                        elem_idx,
                                        kind
                                    );
                                }
                            }
                        }
                    }
                }
                ObjectSpec::Text(text) => {
                    if text.content.trim().is_empty() {
                        bail!(
                            "slide {} object {}: text content must be non-empty",
                            slide_idx,
                            obj_idx
                        );
                    }
                    if let Some(opacity) = text.opacity
                        && !(0.0..=1.0).contains(&opacity)
                    {
                        bail!(
                            "slide {} object {}: text opacity must be between 0.0 and 1.0",
                            slide_idx,
                            obj_idx
                        );
                    }
                }
                ObjectSpec::Image(image) => {
                    if image.path.trim().is_empty() {
                        bail!(
                            "slide {} object {}: image path must be non-empty",
                            slide_idx,
                            obj_idx
                        );
                    }
                    if let Some(opacity) = image.opacity
                        && !(0.0..=1.0).contains(&opacity)
                    {
                        bail!(
                            "slide {} object {}: image opacity must be between 0.0 and 1.0",
                            slide_idx,
                            obj_idx
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

fn resolve_template_path(spec_file: &Path, template: &str) -> PathBuf {
    let p = PathBuf::from(template);
    if p.is_absolute() {
        p
    } else {
        spec_file.parent().unwrap_or_else(|| Path::new(".")).join(p)
    }
}

fn find_tool_script(script_name: &str) -> Result<PathBuf> {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let candidates = [
        manifest.join("../../tools").join(script_name),
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("tools")
            .join(script_name),
    ];

    for candidate in candidates {
        if candidate.exists() {
            return Ok(candidate);
        }
    }
    bail!(
        "could not find tools/{} relative to current workspace",
        script_name
    )
}

fn python_from_keynote_parser_shebang() -> Option<String> {
    let which_output = Command::new("which").arg("keynote-parser").output().ok()?;
    if !which_output.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&which_output.stdout)
        .lines()
        .next()?
        .trim()
        .to_string();
    if path.is_empty() {
        return None;
    }
    let first_line = fs::read_to_string(path)
        .ok()?
        .lines()
        .next()?
        .trim()
        .to_string();
    if first_line.starts_with("#!") {
        let python = first_line.trim_start_matches("#!").trim().to_string();
        if !python.is_empty() {
            return Some(python);
        }
    }
    None
}

fn python_supports_yaml(exe: &str) -> bool {
    Command::new(exe)
        .arg("-c")
        .arg("import yaml")
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

fn select_python_executable() -> Result<String> {
    let mut candidates = Vec::new();
    if let Ok(overridden) = std::env::var("KEYNOTE_TOOL_PYTHON")
        && !overridden.trim().is_empty()
    {
        candidates.push(overridden);
    }
    if let Some(from_keynote_parser) = python_from_keynote_parser_shebang() {
        candidates.push(from_keynote_parser);
    }
    candidates.push("python3".to_string());
    candidates.push("python".to_string());

    for exe in candidates {
        if python_supports_yaml(&exe) {
            return Ok(exe);
        }
    }

    bail!(
        "could not find a Python interpreter with PyYAML; set KEYNOTE_TOOL_PYTHON or install pyyaml"
    )
}

fn run_python_tool(script_name: &str, args: &[String]) -> Result<()> {
    let script_path = find_tool_script(script_name)?;
    let python_exe = select_python_executable()?;
    let mut cmd = Command::new(&python_exe);
    cmd.arg(script_path);
    for arg in args {
        cmd.arg(arg);
    }
    run_command(cmd, &format!("python tool {}", script_name))
}

fn collect_slide_ids_in_show_order(unpacked_dir: &Path) -> Result<Vec<String>> {
    let doc_path = unpacked_dir.join("Index/Document.iwa.yaml");
    let content = std::fs::read_to_string(&doc_path)?;
    let doc_data: Value = serde_yaml::from_str(&content)?;

    let mut slide_ids = Vec::new();
    if let Some(chunks) = doc_data.get("chunks").and_then(|c| c.as_sequence()) {
        for chunk in chunks {
            if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                for archive in archives {
                    if let Some(objects) = archive.get("objects").and_then(|o| o.as_sequence()) {
                        for obj in objects {
                            if obj.get("_pbtype").and_then(|p| p.as_str()) == Some("KN.ShowArchive")
                                && let Some(slides) = obj
                                    .get("slideTree")
                                    .and_then(|s| s.get("slides"))
                                    .and_then(|s| s.as_sequence())
                            {
                                for slide in slides {
                                    if let Some(node_id) =
                                        slide.get("identifier").and_then(value_id_string)
                                        && let Ok(slide_id) =
                                            get_slide_id_from_node_id(&doc_data, &node_id)
                                    {
                                        slide_ids.push(slide_id);
                                    }
                                }
                                return Ok(slide_ids);
                            }
                        }
                    }
                }
            }
        }
    }
    bail!("Could not find ShowArchive slide list in Document.iwa.yaml");
}

fn get_slide_id_by_index(unpacked_dir: &Path, index: usize) -> Result<String> {
    let slide_ids = collect_slide_ids_in_show_order(unpacked_dir)?;
    if index >= slide_ids.len() {
        bail!(
            "Could not find slide at index {} (slide count={})",
            index,
            slide_ids.len()
        );
    }
    Ok(slide_ids[index].clone())
}

fn get_slide_id_from_node_id(doc_data: &Value, node_id: &str) -> Result<String> {
    if let Some(chunks) = doc_data.get("chunks").and_then(|c| c.as_sequence()) {
        for chunk in chunks {
            if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                for archive in archives {
                    if archive_id(archive).as_deref() == Some(node_id) {
                        if let Some(objects) = archive.get("objects").and_then(|o| o.as_sequence()) {
                            if let Some(node_obj) = objects.first() {
                                if let Some(id) = node_obj.get("slide").and_then(|s| s.get("identifier")).and_then(value_id_string) {
                                    return Ok(id);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    bail!("Could not resolve slide ID for node {}", node_id);
}

fn load_slide_by_id(unpacked_dir: &Path, slide_id: &str) -> Result<(PathBuf, Value)> {
    let slide_path = unpacked_dir.join(format!("Index/Slide-{}.iwa.yaml", slide_id));
    if !slide_path.exists() {
        bail!("Slide file not found: {}", slide_path.display());
    }
    let content = std::fs::read_to_string(&slide_path)?;
    let data: Value = serde_yaml::from_str(&content)?;
    Ok((slide_path, data))
}

fn apply_shape_object(unpacked_dir: &Path, shape: &ShapeObject, slide_id: &str) -> Result<()> {
    if shape.shape.eq_ignore_ascii_case("path") {
        let path_spec = shape.path.as_ref().ok_or_else(|| {
            anyhow::anyhow!("shape 'path' requires 'path' elements in deck spec")
        })?;
        let path_elements: Vec<serde_json::Value> = path_spec
            .iter()
            .map(|elem| {
                let mut points = Vec::new();
                for p in &elem.points {
                    points.push(json!({"x": p.x, "y": p.y}));
                }
                if points.is_empty() {
                    json!({"type": elem.kind})
                } else {
                    json!({"type": elem.kind, "points": points})
                }
            })
            .collect();

        let (color_str, gradient_opt) = if let Some(gradient) = &shape.gradient {
            ("black".to_string(), Some(gradient.as_str()))
        } else if let Some(fill) = &shape.fill {
            if fill.contains(',') {
                ("black".to_string(), Some(fill.as_str()))
            } else {
                (fill.clone(), None)
            }
        } else {
            ("black".to_string(), None)
        };

        let (stroke_width, stroke_color) = if let Some(stroke) = &shape.stroke {
            (stroke.width, stroke.color.clone())
        } else {
            (0.0, "black".to_string())
        };

        return native_add_custom_path_shape(
            unpacked_dir,
            shape.x,
            shape.y,
            shape.width,
            shape.height,
            &color_str,
            gradient_opt,
            shape.gradient_type.as_deref().unwrap_or("linear"),
            shape.gradient_angle.unwrap_or(0.0),
            stroke_width,
            &stroke_color,
            shape.opacity.unwrap_or(1.0),
            shape.angle.unwrap_or(0.0),
            path_elements,
            Some(slide_id),
        );
    }

    // Determine color and gradient
    let (color_str, gradient_opt) = if let Some(gradient) = &shape.gradient {
        ("black".to_string(), Some(gradient.as_str()))
    } else if let Some(fill) = &shape.fill {
        if fill.contains(',') {
            // Gradient specified as fill
            ("black".to_string(), Some(fill.as_str()))
        } else {
            (fill.clone(), None)
        }
    } else {
        ("black".to_string(), None)
    };

    let gradient_type = shape.gradient_type.as_deref().unwrap_or("linear");
    let gradient_angle = shape.gradient_angle.unwrap_or(0.0);

    let (stroke_width, stroke_color) = if let Some(stroke) = &shape.stroke {
        (stroke.width, stroke.color.clone())
    } else {
        (0.0, "black".to_string())
    };

    let opacity = shape.opacity.unwrap_or(1.0);
    let angle = shape.angle.unwrap_or(0.0);

    // Call native implementation directly (no Python!)
    native_add_shape(
        unpacked_dir,
        &shape.shape,
        shape.x,
        shape.y,
        shape.width,
        shape.height,
        &color_str,
        gradient_opt,
        gradient_type,
        gradient_angle,
        None, // x2 (for lines)
        None, // y2 (for lines)
        0.0,  // radius
        stroke_width,
        &stroke_color,
        opacity,
        angle,
        Some(slide_id),
    )
}

fn apply_text_object(unpacked_dir: &Path, text: &TextObject, slide_id: &str) -> Result<()> {
    let style = text.style.as_deref().unwrap_or("body");
    let opacity = text.opacity.unwrap_or(1.0);
    let angle = text.angle.unwrap_or(0.0);

    native_add_text_box(
        unpacked_dir,
        &text.content,
        text.x.unwrap_or(100.0),
        text.y.unwrap_or(100.0),
        text.width.unwrap_or(400.0),
        text.height.unwrap_or(200.0),
        style,
        opacity,
        angle,
        Some(slide_id),
    )
}

fn apply_image_object(
    unpacked_dir: &Path,
    image: &ImageObject,
    slide_id: &str,
    spec_dir: &Path,
) -> Result<()> {
    let image_path = {
        let p = PathBuf::from(&image.path);
        if p.is_absolute() { p } else { spec_dir.join(p) }
    };
    let opacity = image.opacity.unwrap_or(1.0);
    let angle = image.angle.unwrap_or(0.0);

    native_add_image(
        unpacked_dir,
        &image_path,
        image.x.unwrap_or(0.0),
        image.y.unwrap_or(0.0),
        image.width,
        image.height,
        opacity,
        angle,
        Some(slide_id),
    )
}

fn apply_deck_spec(spec_path: &Path, output: &Path) -> Result<()> {
    let spec = load_deck_spec(spec_path)?;
    validate_deck_spec(&spec)?;
    let spec_dir = spec_path.parent().unwrap_or_else(|| Path::new("."));

    let template_path = resolve_template_path(spec_path, &spec.template);
    if !template_path.exists() {
        bail!("template not found: {}", template_path.display());
    }

    let tmp = TempDir::new().context("create temporary workspace")?;
    let unpacked = tmp.path().join("work");

    if template_path.is_dir() {
        // If template is already a directory (unpacked), copy it to our workspace
        // Use standard copy since we can't depend on extra crates easily
        let mut cmd = Command::new("cp");
        cmd.arg("-r").arg(&template_path).arg(&unpacked);
        run_command(cmd, "copy template directory")?;
    } else {
        // Assume it's a .key file or similar that needs unpacking
        run_keynote_parser_unpack(&template_path, Some(&unpacked))?;
    }

    // DSL is source-of-truth for slide count:
    // 1) Keep only template's first slide as the base.
    // 2) Duplicate that first slide to the exact spec slide count.
    let mut current_slide_count = collect_slide_ids_in_show_order(&unpacked)?.len();
    if current_slide_count == 0 {
        bail!("template has no slides: {}", template_path.display());
    }

    while current_slide_count > 1 {
        // Always delete slide 2 so slide 1 remains the base.
        native_delete_slide(&unpacked, 2)?;
        current_slide_count -= 1;
    }

    for _ in 1..spec.slides.len() {
        native_duplicate_slide(&unpacked, 1, None)?;
    }

    // Apply objects to each slide
    for (i, slide_spec) in spec.slides.iter().enumerate() {
        let slide_id = get_slide_id_by_index(&unpacked, i)?;
        for obj in &slide_spec.objects {
            match obj {
                ObjectSpec::Shape(shape) => {
                    apply_shape_object(&unpacked, shape, &slide_id)?;
                }
                ObjectSpec::Text(text) => {
                    apply_text_object(&unpacked, text, &slide_id)?;
                }
                ObjectSpec::Image(image) => {
                    apply_image_object(&unpacked, image, &slide_id, spec_dir)?;
                }
            }
        }
    }

    run_keynote_parser_pack(&unpacked, output)?;

    println!(
        "Applied spec {} using template {} -> {}",
        spec_path.display(),
        template_path.display(),
        output.display()
    );
    Ok(())
}

fn run_shape_add(args: &ShapeAddArgs) -> Result<()> {
    native_add_shape(
        &args.unpacked_dir,
        &args.shape_type,
        args.x,
        args.y,
        args.width,
        args.height,
        &args.color,
        args.gradient.as_deref(),
        &args.gradient_type,
        args.gradient_angle,
        args.x2,
        args.y2,
        args.radius,
        args.stroke_width,
        &args.stroke_color,
        args.opacity,
        args.angle,
        None,
    )
}

fn run_shape_path_add(args: &ShapePathAddArgs) -> Result<()> {
    let path_json = match (&args.path_file, &args.path_json) {
        (Some(_), Some(_)) => bail!("Provide either --path-file or --path-json, not both"),
        (None, None) => bail!("Missing path input: provide --path-file or --path-json"),
        (Some(path), None) => std::fs::read_to_string(path)
            .with_context(|| format!("read path JSON file {}", path.display()))?,
        (None, Some(json)) => json.clone(),
    };

    let path_elements = parse_custom_path_elements_json(&path_json)?;
    native_add_custom_path_shape(
        &args.unpacked_dir,
        args.x,
        args.y,
        args.width,
        args.height,
        &args.color,
        args.gradient.as_deref(),
        &args.gradient_type,
        args.gradient_angle,
        args.stroke_width,
        &args.stroke_color,
        args.opacity,
        args.angle,
        path_elements,
        None,
    )
}

fn run_text_add(args: &TextAddArgs) -> Result<()> {
    if !args.list_styles && args.text.is_none() {
        bail!("text add requires --text unless --list-styles is used");
    }
    if args.list_styles {
        print_text_style_presets();
        return Ok(());
    }
    let text = args.text.clone().unwrap_or_default();
    native_add_text_box(
        &args.unpacked_dir,
        &text,
        args.x,
        args.y,
        args.width,
        args.height,
        &args.style,
        args.opacity,
        args.angle,
        None,
    )
}

fn text_style_preset(style: &str) -> Option<(&'static str, &'static str)> {
    match style {
        "title" => Some(("4060465", "Large bold title")),
        "heading" => Some(("4060475", "Section heading")),
        "body" => Some(("4061022", "Regular body text")),
        "caption" => Some(("4061756", "Small caption text")),
        "small" => Some(("4060521", "Smallest text")),
        "huge" => Some(("4060471", "Massive display text")),
        _ => None,
    }
}

fn print_text_style_presets() {
    let presets = [
        ("title", "Large bold title", "4060465"),
        ("heading", "Section heading", "4060475"),
        ("body", "Regular body text", "4061022"),
        ("caption", "Small caption text", "4061756"),
        ("small", "Smallest text", "4060521"),
        ("huge", "Massive display text", "4060471"),
    ];
    println!("Available style presets:\n");
    for (name, desc, id) in presets {
        println!("  {:12} - {} (ID: {})", name, desc, id);
    }
    println!("\nOr use a numeric style ID directly (e.g., --style 4060472)");
}

#[derive(Debug, Clone)]
struct TextStyleIds {
    paragraph_style: String,
    list_style: String,
    shape_style: String,
    stylesheet: String,
}

fn find_max_archive_id(unpacked_dir: &Path) -> Result<u64> {
    let mut max_id = 0u64;
    let index_dir = unpacked_dir.join("Index");
    if !index_dir.exists() {
        bail!("Missing Index directory: {}", index_dir.display());
    }
    for entry in std::fs::read_dir(index_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("yaml") {
            continue;
        }
        let content = std::fs::read_to_string(&path)?;
        let data: Value = serde_yaml::from_str(&content)?;
        if let Some(chunks) = data.get("chunks").and_then(|c| c.as_sequence()) {
            for chunk in chunks {
                if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                    for archive in archives {
                        if let Some(id) = archive_id(archive)
                            && let Ok(parsed) = id.parse::<u64>()
                        {
                            max_id = max_id.max(parsed);
                        }
                    }
                }
            }
        }
    }
    Ok(max_id)
}

fn find_text_style_ids(unpacked_dir: &Path, paragraph_override: &str) -> Result<TextStyleIds> {
    let stylesheet_path = unpacked_dir.join("Index/DocumentStylesheet.iwa.yaml");
    let content = std::fs::read_to_string(&stylesheet_path)
        .with_context(|| format!("read {}", stylesheet_path.display()))?;
    let data: Value = serde_yaml::from_str(&content)?;

    let mut list_style: Option<String> = None;
    let mut shape_style: Option<String> = None;
    let mut stylesheet: Option<String> = None;

    if let Some(chunks) = data.get("chunks").and_then(|c| c.as_sequence()) {
        for chunk in chunks {
            if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                for archive in archives {
                    let aid = archive_id(archive).unwrap_or_default();
                    if let Some(objects) = archive.get("objects").and_then(|o| o.as_sequence()) {
                        for obj in objects {
                            let pbtype = obj.get("_pbtype").and_then(|p| p.as_str()).unwrap_or("");
                            if pbtype.contains("ListStyleArchive") && list_style.is_none() {
                                list_style = Some(aid.clone());
                            }
                            if pbtype.contains("ShapeStyleArchive") && shape_style.is_none() {
                                shape_style = Some(aid.clone());
                            }
                            if pbtype == "TSS.StylesheetArchive" && stylesheet.is_none() {
                                stylesheet = Some(aid.clone());
                            }
                        }
                    }
                }
            }
        }
    }

    let list_style = list_style.ok_or_else(|| anyhow::anyhow!("ListStyleArchive not found"))?;
    let shape_style = shape_style.ok_or_else(|| anyhow::anyhow!("ShapeStyleArchive not found"))?;
    let stylesheet = stylesheet.ok_or_else(|| anyhow::anyhow!("StylesheetArchive not found"))?;

    Ok(TextStyleIds {
        paragraph_style: paragraph_override.to_string(),
        list_style,
        shape_style,
        stylesheet,
    })
}

fn find_stylesheet_archive_by_id(unpacked_dir: &Path, archive_id_target: &str) -> Result<Value> {
    let stylesheet_path = unpacked_dir.join("Index/DocumentStylesheet.iwa.yaml");
    let content = std::fs::read_to_string(&stylesheet_path)
        .with_context(|| format!("read {}", stylesheet_path.display()))?;
    let data: Value = serde_yaml::from_str(&content)?;
    if let Some(chunks) = data.get("chunks").and_then(|c| c.as_sequence()) {
        for chunk in chunks {
            if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                for archive in archives {
                    if archive_id(archive).as_deref() == Some(archive_id_target) {
                        return Ok(archive.clone());
                    }
                }
            }
        }
    }
    bail!(
        "Could not find shape style archive {} in stylesheet",
        archive_id_target
    )
}

fn extract_archive_object_refs(archive: &Value) -> Vec<String> {
    let mut refs = Vec::new();
    let Some(message_infos) = archive
        .get("header")
        .and_then(|h| h.get("messageInfos"))
        .and_then(|m| m.as_sequence())
    else {
        return refs;
    };
    for msg in message_infos {
        if let Some(obj_refs) = msg.get("objectReferences").and_then(|r| r.as_sequence()) {
            for r in obj_refs {
                if let Some(id) = value_id_string(r) {
                    refs.push(id);
                }
            }
        }
    }
    refs
}

fn increment_numeric_field(map: &mut serde_yaml::Mapping, key: &str) -> Result<()> {
    let key_value = Value::String(key.to_string());
    let next = match map.get(&key_value) {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) + 1,
        Some(Value::String(s)) => s.parse::<i64>().unwrap_or(0) + 1,
        _ => 1,
    };
    map.insert(key_value, serde_yaml::to_value(next)?);
    Ok(())
}

fn create_text_style_opacity_override(
    base_style_archive: &Value,
    new_style_id: &str,
    opacity: f64,
) -> Result<Value> {
    let mut style_archive = base_style_archive.clone();
    if let Some(header) = style_archive
        .get_mut("header")
        .and_then(|h| h.as_mapping_mut())
    {
        header.insert(
            Value::String("identifier".to_string()),
            Value::String(new_style_id.to_string()),
        );
    }

    let Some(obj) = style_archive
        .get_mut("objects")
        .and_then(|o| o.as_sequence_mut())
        .and_then(|o| o.first_mut())
    else {
        return Ok(style_archive);
    };

    let had_opacity;
    {
        let Some(super_map) = obj.get_mut("super").and_then(|s| s.as_mapping_mut()) else {
            return Ok(style_archive);
        };

        let shape_props_value = super_map
            .entry(Value::String("shapeProperties".to_string()))
            .or_insert(Value::Mapping(serde_yaml::Mapping::new()));
        let Some(shape_props) = shape_props_value.as_mapping_mut() else {
            return Ok(style_archive);
        };
        had_opacity = shape_props.contains_key(&Value::String("opacity".to_string()));
        shape_props.insert(
            Value::String("opacity".to_string()),
            serde_yaml::to_value(opacity)?,
        );

        if !had_opacity {
            increment_numeric_field(super_map, "overrideCount")?;
        }
    }

    if !had_opacity && let Some(obj_map) = obj.as_mapping_mut() {
        increment_numeric_field(obj_map, "overrideCount")?;
    }

    Ok(style_archive)
}

fn parse_archive_yaml(yaml: &str, context: &str) -> Result<Value> {
    serde_yaml::from_str(yaml).with_context(|| format!("parse generated YAML for {}", context))
}

fn create_text_box_archives(
    text: &str,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    storage_id: &str,
    shape_id: &str,
    caption_id: &str,
    title_id: &str,
    slide_id: &str,
    styles: &TextStyleIds,
    shape_style_id: &str,
    angle: f64,
) -> Result<Vec<Value>> {
    let text_literal = serde_json::to_string(text)?;

    let storage_yaml = format!(
        r#"
header:
  _pbtype: TSP.ArchiveInfo
  identifier: '{storage_id}'
  messageInfos:
    - objectReferences:
        - '{paragraph_style}'
        - '{list_style}'
      type: 2001
      version: [1, 0, 5]
objects:
  - _pbtype: TSWP.StorageArchive
    inDocument: true
    styleSheet:
      identifier: '{stylesheet}'
    tableDropCapStyle:
      entries:
        - characterIndex: 0
    tableLanguage:
      entries:
        - characterIndex: 0
          object: en
    tableListStyle:
      entries:
        - characterIndex: 0
          object:
            identifier: '{list_style}'
    tableParaBidi:
      entries:
        - characterIndex: 0
          first: 0
          second: 0
    tableParaData:
      entries:
        - characterIndex: 0
          first: 0
          second: 0
    tableParaStarts:
      entries:
        - characterIndex: 0
          first: 0
          second: 0
    tableParaStyle:
      entries:
        - characterIndex: 0
          object:
            identifier: '{paragraph_style}'
    text:
      - {text_literal}
"#,
        storage_id = storage_id,
        paragraph_style = styles.paragraph_style,
        list_style = styles.list_style,
        stylesheet = styles.stylesheet,
        text_literal = text_literal,
    );

    let caption_yaml = format!(
        r#"
header:
  _pbtype: TSP.ArchiveInfo
  identifier: '{caption_id}'
  messageInfos:
    - type: 3097
      version: [10, 1, 0]
objects:
  - _pbtype: TSD.StandinCaptionArchive
"#,
        caption_id = caption_id
    );

    let title_yaml = format!(
        r#"
header:
  _pbtype: TSP.ArchiveInfo
  identifier: '{title_id}'
  messageInfos:
    - type: 3097
      version: [10, 1, 0]
objects:
  - _pbtype: TSD.StandinCaptionArchive
"#,
        title_id = title_id
    );

    let shape_yaml = format!(
        r#"
header:
  _pbtype: TSP.ArchiveInfo
  identifier: '{shape_id}'
  messageInfos:
    - fieldInfos:
        - path:
            path: [6]
          unknownFieldRule: IgnoreAndPreserve
        - path:
            path: [1, 1, 12]
          unknownFieldRule: IgnoreAndPreserve
        - path:
            path: [1, 1, 13]
          unknownFieldRule: IgnoreAndPreserve
      objectReferences:
        - '{caption_id}'
        - '{title_id}'
        - '{shape_style_id}'
        - '{storage_id}'
      type: 2011
      version: [1, 0, 5]
objects:
  - _pbtype: TSWP.ShapeInfoArchive
    deprecatedStorage:
      identifier: '{storage_id}'
    isTextBox: true
    ownedStorage:
      identifier: '{storage_id}'
    super:
      pathsource:
        bezierPathSource:
          naturalSize:
            height: {height}
            width: {width}
          path:
            elements:
              - points:
                  - x: 0.0
                    y: 0.0
                type: moveTo
              - points:
                  - x: {width}
                    y: 0.0
                type: lineTo
              - points:
                  - x: {width}
                    y: {height}
                type: lineTo
              - points:
                  - x: 0.0
                    y: {height}
                type: lineTo
              - type: closeSubpath
        horizontalFlip: false
        verticalFlip: false
      strokePatternOffsetDistance: 0.0
      style:
        identifier: '{shape_style_id}'
      super:
        aspectRatioLocked: false
        caption:
          identifier: '{caption_id}'
        captionHidden: false
        geometry:
          angle: {angle}
          flags: 3
          position:
            x: {x}
            y: {y}
          size:
            height: {height}
            width: {width}
        locked: false
        parent:
          identifier: '{slide_id}'
        title:
          identifier: '{title_id}'
        titleHidden: false
"#,
        shape_id = shape_id,
        caption_id = caption_id,
        title_id = title_id,
        shape_style_id = shape_style_id,
        storage_id = storage_id,
        width = width,
        height = height,
        angle = angle,
        x = x,
        y = y,
        slide_id = slide_id,
    );

    Ok(vec![
        parse_archive_yaml(&storage_yaml, "StorageArchive")?,
        parse_archive_yaml(&caption_yaml, "caption archive")?,
        parse_archive_yaml(&title_yaml, "title archive")?,
        parse_archive_yaml(&shape_yaml, "ShapeInfoArchive")?,
    ])
}

fn load_primary_slide_with_id(unpacked_dir: &Path) -> Result<(PathBuf, Value, String)> {
    let slide_path = find_slide_yaml(unpacked_dir)?;
    let content = std::fs::read_to_string(&slide_path)?;
    let data: Value = serde_yaml::from_str(&content)?;

    if let Some(chunks) = data.get("chunks").and_then(|c| c.as_sequence()) {
        for chunk in chunks {
            if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                for archive in archives {
                    let Some(id) = archive_id(archive) else {
                        continue;
                    };
                    if let Some(objects) = archive.get("objects").and_then(|o| o.as_sequence()) {
                        for obj in objects {
                            if obj.get("_pbtype").and_then(|p| p.as_str())
                                == Some("KN.SlideArchive")
                            {
                                return Ok((slide_path, data, id));
                            }
                        }
                    }
                }
            }
        }
    }

    bail!("Could not find KN.SlideArchive in {}", slide_path.display())
}

fn ensure_seq_at<'a>(map: &'a mut serde_yaml::Mapping, key: &str) -> &'a mut Vec<Value> {
    let value = map
        .entry(Value::String(key.to_string()))
        .or_insert(Value::Sequence(Vec::new()));
    if !value.is_sequence() {
        *value = Value::Sequence(Vec::new());
    }
    value.as_sequence_mut().expect("sequence guaranteed")
}

fn update_slide_for_new_text(slide_data: &mut Value, shape_id: &str) -> Result<()> {
    let Some(chunks) = slide_data
        .get_mut("chunks")
        .and_then(|c| c.as_sequence_mut())
    else {
        bail!("Slide YAML missing chunks");
    };
    for chunk in chunks {
        let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) else {
            continue;
        };
        for archive in archives {
            let Some(objects) = archive.get_mut("objects").and_then(|o| o.as_sequence_mut()) else {
                continue;
            };
            for obj in objects {
                if obj.get("_pbtype").and_then(|p| p.as_str()) != Some("KN.SlideArchive") {
                    continue;
                }
                let Some(obj_map) = obj.as_mapping_mut() else {
                    continue;
                };

                let owned = ensure_seq_at(obj_map, "ownedDrawables");
                owned.push(parse_archive_yaml(
                    &format!("identifier: '{}'", shape_id),
                    "owned drawable ref",
                )?);

                let z_order = ensure_seq_at(obj_map, "drawablesZOrder");
                z_order.push(parse_archive_yaml(
                    &format!("identifier: '{}'", shape_id),
                    "z-order ref",
                )?);

                if let Some(header) = archive.get_mut("header").and_then(|h| h.as_mapping_mut()) {
                    let infos = ensure_seq_at(header, "messageInfos");
                    if infos.is_empty() {
                        infos.push(Value::Mapping(serde_yaml::Mapping::new()));
                    }
                    if let Some(info_map) = infos.first_mut().and_then(|v| v.as_mapping_mut()) {
                        let refs = ensure_seq_at(info_map, "objectReferences");
                        if !refs
                            .iter()
                            .any(|r| value_id_string(r).as_deref() == Some(shape_id))
                        {
                            refs.push(Value::String(shape_id.to_string()));
                        }
                    }
                }
                return Ok(());
            }
        }
    }
    bail!("No KN.SlideArchive found in slide YAML")
}

fn generate_uuid_pair() -> (String, String) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = UUID_SEQ.fetch_add(1, Ordering::Relaxed) as u128;
    let lower = ((now ^ (seq << 1)) & (u64::MAX as u128)) as u64;
    let upper = (((now >> 64) ^ seq) & (u64::MAX as u128)) as u64;
    (lower.to_string(), upper.to_string())
}

fn dedup_sort_ids(ids: Vec<String>) -> Vec<String> {
    let mut uniq: BTreeSet<String> = BTreeSet::new();
    for id in ids {
        uniq.insert(id);
    }
    let mut out: Vec<String> = uniq.into_iter().collect();
    out.sort_by(|a, b| sortable_id_key(a).cmp(&sortable_id_key(b)));
    out
}

fn update_metadata_for_text_add(
    unpacked_dir: &Path,
    slide_id: &str,
    new_ids: &[String],
    stylesheet_id: &str,
    external_style_refs: &[String],
) -> Result<()> {
    let metadata_path = unpacked_dir.join("Index/Metadata.iwa.yaml");
    let content = std::fs::read_to_string(&metadata_path)
        .with_context(|| format!("read {}", metadata_path.display()))?;
    let mut metadata: Value = serde_yaml::from_str(&content)?;

    let max_new_id = new_ids
        .iter()
        .filter_map(|s| s.parse::<u64>().ok())
        .max()
        .unwrap_or(0);

    let Some(chunks) = metadata.get_mut("chunks").and_then(|c| c.as_sequence_mut()) else {
        bail!("Metadata missing chunks");
    };

    let mut updated = false;
    for chunk in chunks {
        let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) else {
            continue;
        };
        for archive in archives {
            let Some(objects) = archive.get_mut("objects").and_then(|o| o.as_sequence_mut()) else {
                continue;
            };
            for obj in objects {
                if obj.get("_pbtype").and_then(|p| p.as_str()) != Some("TSP.PackageMetadata") {
                    continue;
                }
                let Some(obj_map) = obj.as_mapping_mut() else {
                    continue;
                };

                obj_map.insert(
                    Value::String("lastObjectIdentifier".to_string()),
                    serde_yaml::to_value(max_new_id)?,
                );

                let components = ensure_seq_at(obj_map, "components");
                for component in components {
                    let comp_id = component
                        .get("identifier")
                        .and_then(value_id_string)
                        .unwrap_or_default();
                    if comp_id != slide_id {
                        continue;
                    }
                    let Some(comp_map) = component.as_mapping_mut() else {
                        continue;
                    };

                    let uuid_entries = ensure_seq_at(comp_map, "objectUuidMapEntries");
                    for id in new_ids {
                        let (lower, upper) = generate_uuid_pair();
                        let entry_yaml = format!(
                            "identifier: '{id}'\nuuid:\n  lower: '{lower}'\n  upper: '{upper}'\n"
                        );
                        uuid_entries.push(parse_archive_yaml(&entry_yaml, "metadata uuid entry")?);
                    }

                    let ext_refs = ensure_seq_at(comp_map, "externalReferences");
                    for style_id in external_style_refs {
                        let exists = ext_refs.iter().any(|r| {
                            let c = r
                                .get("componentIdentifier")
                                .and_then(value_id_string)
                                .unwrap_or_default();
                            let o = r
                                .get("objectIdentifier")
                                .and_then(value_id_string)
                                .unwrap_or_default();
                            c == stylesheet_id && o == *style_id
                        });
                        if !exists {
                            let ref_yaml = format!(
                                "componentIdentifier: '{stylesheet_id}'\nobjectIdentifier: '{style_id}'\n"
                            );
                            ext_refs.push(parse_archive_yaml(&ref_yaml, "external reference")?);
                        }
                    }

                    updated = true;
                    break;
                }
            }
        }
    }

    if !updated {
        bail!(
            "Could not update metadata component for slide identifier {}",
            slide_id
        );
    }

    let out = serde_yaml::to_string(&metadata)?;
    std::fs::write(&metadata_path, out)?;
    Ok(())
}

fn native_add_text_box(
    unpacked_dir: &Path,
    text: &str,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    style: &str,
    opacity: f64,
    angle: f64,
    target_slide_id: Option<&str>,
) -> Result<()> {
    let (paragraph_style, style_desc) = if let Some((id, desc)) = text_style_preset(style) {
        (id.to_string(), desc.to_string())
    } else if style.chars().all(|c| c.is_ascii_digit()) {
        (style.to_string(), format!("Custom style ID {}", style))
    } else {
        bail!(
            "Unknown style '{}'. Use --list-styles to see options.",
            style
        );
    };

    let styles = find_text_style_ids(unpacked_dir, &paragraph_style)?;
    let (slide_path, mut slide_data, slide_id) = if let Some(sid) = target_slide_id {
        let (path, data) = load_slide_by_id(unpacked_dir, sid)?;
        (path, data, sid.to_string())
    } else {
        load_primary_slide_with_id(unpacked_dir)?
    };
    let mut max_id = find_max_archive_id(unpacked_dir)?;

    let mut style_override_archive: Option<Value> = None;
    let mut shape_style_id = styles.shape_style.clone();
    let mut external_style_refs = vec![
        styles.paragraph_style.clone(),
        styles.list_style.clone(),
        styles.shape_style.clone(),
    ];

    if (opacity - 1.0).abs() > f64::EPSILON {
        max_id += 1;
        let style_override_id = max_id.to_string();
        let base_style = find_stylesheet_archive_by_id(unpacked_dir, &styles.shape_style)?;
        let override_archive =
            create_text_style_opacity_override(&base_style, &style_override_id, opacity)?;
        shape_style_id = style_override_id;
        external_style_refs = vec![styles.paragraph_style.clone(), styles.list_style.clone()];
        external_style_refs.extend(extract_archive_object_refs(&override_archive));
        style_override_archive = Some(override_archive);
    }

    max_id += 1;
    let storage_id = max_id.to_string();
    max_id += 1;
    let shape_id = max_id.to_string();
    max_id += 1;
    let caption_id = max_id.to_string();
    max_id += 1;
    let title_id = max_id.to_string();

    let mut new_ids = vec![
        storage_id.clone(),
        shape_id.clone(),
        caption_id.clone(),
        title_id.clone(),
    ];
    if let Some(archive) = &style_override_archive
        && let Some(id) = archive_id(archive)
    {
        new_ids.insert(0, id);
    }

    let mut archives = create_text_box_archives(
        text,
        x,
        y,
        width,
        height,
        &storage_id,
        &shape_id,
        &caption_id,
        &title_id,
        &slide_id,
        &styles,
        &shape_style_id,
        angle,
    )?;
    if let Some(style_archive) = style_override_archive {
        archives.insert(0, style_archive);
    }

    let Some(chunks) = slide_data
        .get_mut("chunks")
        .and_then(|c| c.as_sequence_mut())
    else {
        bail!("Slide YAML missing chunks");
    };
    if chunks.is_empty() {
        bail!("Slide YAML has no chunks");
    }
    let Some(first_archives) = chunks[0]
        .get_mut("archives")
        .and_then(|a| a.as_sequence_mut())
    else {
        bail!("Slide YAML chunk missing archives");
    };
    first_archives.extend(archives);

    update_slide_for_new_text(&mut slide_data, &shape_id)?;
    let slide_out = serde_yaml::to_string(&slide_data)?;
    std::fs::write(&slide_path, slide_out)?;

    let dedup_refs = dedup_sort_ids(external_style_refs);
    update_metadata_for_text_add(
        unpacked_dir,
        &slide_id,
        &new_ids,
        &styles.stylesheet,
        &dedup_refs,
    )?;

    println!(
        "✓ Added text box '{}' style={} ({}) at ({:.1}, {:.1}) size {:.1}x{:.1}",
        if text.len() > 40 { &text[..40] } else { text },
        style,
        style_desc,
        x,
        y,
        width,
        height
    );
    Ok(())
}

fn yaml_from_json(value: serde_json::Value) -> Result<Value> {
    serde_yaml::to_value(value).context("convert json value to yaml value")
}

fn parse_color_json(color_str: &str) -> Result<serde_json::Value> {
    let (r, g, b) = if color_str.starts_with('#') {
        let hex = color_str.trim_start_matches('#');
        if hex.len() != 6 {
            bail!("hex color must be #RRGGBB");
        }
        let r = u8::from_str_radix(&hex[0..2], 16).context("invalid red hex component")?;
        let g = u8::from_str_radix(&hex[2..4], 16).context("invalid green hex component")?;
        let b = u8::from_str_radix(&hex[4..6], 16).context("invalid blue hex component")?;
        (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0)
    } else if color_str.contains(',') {
        let parts: Vec<&str> = color_str.split(',').map(|s| s.trim()).collect();
        if parts.len() != 3 {
            bail!("rgb color must be r,g,b");
        }
        let r = parts[0].parse::<f64>().context("invalid red component")?;
        let g = parts[1].parse::<f64>().context("invalid green component")?;
        let b = parts[2].parse::<f64>().context("invalid blue component")?;
        (r, g, b)
    } else {
        match color_str.to_ascii_lowercase().as_str() {
            "red" => (1.0, 0.0, 0.0),
            "green" => (0.0, 0.7, 0.0),
            "blue" => (0.0, 0.0, 1.0),
            "yellow" => (1.0, 1.0, 0.0),
            "cyan" => (0.0, 1.0, 1.0),
            "magenta" => (1.0, 0.0, 1.0),
            "white" => (1.0, 1.0, 1.0),
            "black" => (0.0, 0.0, 0.0),
            "orange" => (1.0, 0.5, 0.0),
            "gray" => (0.5, 0.5, 0.5),
            "purple" => (0.5, 0.0, 0.5),
            "pink" => (1.0, 0.7, 0.7),
            "brown" => (0.6, 0.3, 0.0),
            _ => (0.5, 0.5, 0.5),
        }
    };
    Ok(json!({
        "a": 1.0,
        "r": r,
        "g": g,
        "b": b,
        "model": "rgb",
        "rgbspace": "srgb"
    }))
}

fn parse_gradient_colors_json(gradient: &str) -> Result<Vec<serde_json::Value>> {
    let mut colors = Vec::new();
    for part in gradient
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        colors.push(parse_color_json(part)?);
    }
    if colors.len() < 2 {
        bail!("gradient requires at least 2 colors (e.g. --gradient 'red,blue')");
    }
    Ok(colors)
}

fn is_no_fill_color(color_str: &str) -> bool {
    matches!(
        color_str.trim().to_ascii_lowercase().as_str(),
        "transparent" | "none" | "null" | "no-fill" | "nofill"
    )
}

fn parse_custom_path_elements_json(path_json: &str) -> Result<Vec<serde_json::Value>> {
    let root: serde_json::Value =
        serde_json::from_str(path_json).context("parse custom path JSON")?;

    let elements = if let Some(arr) = root.as_array() {
        arr.clone()
    } else if let Some(arr) = root.get("elements").and_then(|v| v.as_array()) {
        arr.clone()
    } else {
        bail!("path JSON must be an array or object with an 'elements' array");
    };

    if elements.is_empty() {
        bail!("path JSON has no elements");
    }

    let mut out = Vec::with_capacity(elements.len());
    for (idx, elem) in elements.iter().enumerate() {
        let kind = elem
            .get("type")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow::anyhow!("element {} missing 'type'", idx))?;
        let normalized = kind.trim();
        let supported = matches!(normalized, "moveTo" | "lineTo" | "curveTo" | "closeSubpath");
        if !supported {
            bail!(
                "element {} has unsupported type '{}' (supported: moveTo,lineTo,curveTo,closeSubpath)",
                idx,
                normalized
            );
        }

        let points = elem.get("points").and_then(|v| v.as_array()).cloned();
        let point_count = points.as_ref().map(|p| p.len()).unwrap_or(0);
        match normalized {
            "closeSubpath" => {}
            "moveTo" | "lineTo" => {
                if point_count < 1 {
                    bail!(
                        "element {} type '{}' requires at least 1 point",
                        idx,
                        normalized
                    );
                }
            }
            "curveTo" => {
                if point_count < 3 {
                    bail!("element {} type 'curveTo' requires at least 3 points", idx);
                }
            }
            _ => {}
        }

        let mut normalized_elem = serde_json::Map::new();
        normalized_elem.insert(
            "type".to_string(),
            serde_json::Value::String(normalized.to_string()),
        );
        if let Some(points) = points
            && !points.is_empty()
        {
            normalized_elem.insert("points".to_string(), serde_json::Value::Array(points));
        }
        out.push(serde_json::Value::Object(normalized_elem));
    }

    Ok(out)
}

fn build_gradient_fill_json(
    stop_colors: &[serde_json::Value],
    gradient_type: &str,
    gradient_angle_deg: f64,
    width: f64,
    height: f64,
) -> serde_json::Value {
    let mut stops = Vec::new();
    let count = stop_colors.len();
    for (idx, color) in stop_colors.iter().enumerate() {
        let fraction = idx as f64 / (count.saturating_sub(1) as f64);
        stops.push(json!({
            "color": color,
            "fraction": fraction,
            "inflection": 0.5
        }));
    }

    let mut gradient = json!({
        "advancedGradient": false,
        "opacity": 1.0,
        "stops": stops,
        "type": if gradient_type == "radial" { "Radial" } else { "Linear" }
    });

    if gradient_type == "radial" {
        gradient["transformgradient"] = json!({
            "start": {"x": width / 2.0, "y": height / 2.0},
            "end": {"x": width, "y": height / 2.0},
            "baseNaturalSize": {"width": width, "height": height}
        });
    } else {
        gradient["anglegradient"] = json!({
            "gradientangle": gradient_angle_deg.to_radians()
        });
    }

    json!({ "gradient": gradient })
}

fn make_rect_path_json(width: f64, height: f64) -> Vec<serde_json::Value> {
    vec![
        json!({"points":[{"x":0.0,"y":0.0}],"type":"moveTo"}),
        json!({"points":[{"x":width,"y":0.0}],"type":"lineTo"}),
        json!({"points":[{"x":width,"y":height}],"type":"lineTo"}),
        json!({"points":[{"x":0.0,"y":height}],"type":"lineTo"}),
        json!({"type":"closeSubpath"}),
    ]
}

fn make_oval_path_json(width: f64, height: f64) -> Vec<serde_json::Value> {
    let k = 0.552_284_749_831_f64;
    let cx = width / 2.0;
    let cy = height / 2.0;
    let rx = width / 2.0;
    let ry = height / 2.0;
    vec![
        json!({"points":[{"x":cx,"y":0.0}],"type":"moveTo"}),
        json!({"points":[
            {"x":cx + rx*k,"y":0.0},
            {"x":width,"y":cy - ry*k},
            {"x":width,"y":cy}
        ],"type":"curveTo"}),
        json!({"points":[
            {"x":width,"y":cy + ry*k},
            {"x":cx + rx*k,"y":height},
            {"x":cx,"y":height}
        ],"type":"curveTo"}),
        json!({"points":[
            {"x":cx - rx*k,"y":height},
            {"x":0.0,"y":cy + ry*k},
            {"x":0.0,"y":cy}
        ],"type":"curveTo"}),
        json!({"points":[
            {"x":0.0,"y":cy - ry*k},
            {"x":cx - rx*k,"y":0.0},
            {"x":cx,"y":0.0}
        ],"type":"curveTo"}),
        json!({"type":"closeSubpath"}),
    ]
}

fn make_line_path_json(x2: f64, y2: f64) -> Vec<serde_json::Value> {
    vec![
        json!({"points":[{"x":0.0,"y":0.0}],"type":"moveTo"}),
        json!({"points":[{"x":x2,"y":y2}],"type":"lineTo"}),
    ]
}

fn make_roundrect_path_json(width: f64, height: f64, radius: f64) -> Vec<serde_json::Value> {
    let r = radius.min(width / 2.0).min(height / 2.0);
    let k = 0.552_284_749_831_f64;
    vec![
        json!({"points":[{"x":r,"y":0.0}],"type":"moveTo"}),
        json!({"points":[{"x":width-r,"y":0.0}],"type":"lineTo"}),
        json!({"points":[
            {"x":width-r+r*k,"y":0.0},
            {"x":width,"y":r-r*k},
            {"x":width,"y":r}
        ],"type":"curveTo"}),
        json!({"points":[{"x":width,"y":height-r}],"type":"lineTo"}),
        json!({"points":[
            {"x":width,"y":height-r+r*k},
            {"x":width-r+r*k,"y":height},
            {"x":width-r,"y":height}
        ],"type":"curveTo"}),
        json!({"points":[{"x":r,"y":height}],"type":"lineTo"}),
        json!({"points":[
            {"x":r-r*k,"y":height},
            {"x":0.0,"y":height-r+r*k},
            {"x":0.0,"y":height-r}
        ],"type":"curveTo"}),
        json!({"points":[{"x":0.0,"y":r}],"type":"lineTo"}),
        json!({"points":[
            {"x":0.0,"y":r-r*k},
            {"x":r-r*k,"y":0.0},
            {"x":r,"y":0.0}
        ],"type":"curveTo"}),
        json!({"type":"closeSubpath"}),
    ]
}

fn make_triangle_path_json(width: f64, height: f64) -> Vec<serde_json::Value> {
    vec![
        json!({"points":[{"x":width/2.0,"y":0.0}],"type":"moveTo"}),
        json!({"points":[{"x":width,"y":height}],"type":"lineTo"}),
        json!({"points":[{"x":0.0,"y":height}],"type":"lineTo"}),
        json!({"type":"closeSubpath"}),
    ]
}

fn make_star_path_json(width: f64, height: f64, points: usize) -> Vec<serde_json::Value> {
    let mut elements: Vec<serde_json::Value> = Vec::new();
    let cx = width / 2.0;
    let cy = height / 2.0;
    let outer_r = width.min(height) / 2.0;
    let inner_r = outer_r * 0.4;
    for i in 0..(points * 2) {
        let angle = (i as f64 * std::f64::consts::PI / points as f64) - std::f64::consts::FRAC_PI_2;
        let r = if i % 2 == 0 { outer_r } else { inner_r };
        let px = cx + r * angle.cos();
        let py = cy + r * angle.sin();
        if i == 0 {
            elements.push(json!({"points":[{"x":px,"y":py}],"type":"moveTo"}));
        } else {
            elements.push(json!({"points":[{"x":px,"y":py}],"type":"lineTo"}));
        }
    }
    elements.push(json!({"type":"closeSubpath"}));
    elements
}

fn make_arrow_path_json(width: f64, height: f64) -> Vec<serde_json::Value> {
    let hw = height / 2.0;
    let aw = width * 0.6;
    vec![
        json!({"points":[{"x":0.0,"y":hw*0.5}],"type":"moveTo"}),
        json!({"points":[{"x":aw,"y":hw*0.5}],"type":"lineTo"}),
        json!({"points":[{"x":aw,"y":0.0}],"type":"lineTo"}),
        json!({"points":[{"x":width,"y":hw}],"type":"lineTo"}),
        json!({"points":[{"x":aw,"y":height}],"type":"lineTo"}),
        json!({"points":[{"x":aw,"y":hw*1.5}],"type":"lineTo"}),
        json!({"points":[{"x":0.0,"y":hw*1.5}],"type":"lineTo"}),
        json!({"type":"closeSubpath"}),
    ]
}

fn find_stylesheet_id(unpacked_dir: &Path) -> Result<String> {
    let stylesheet_path = unpacked_dir.join("Index/DocumentStylesheet.iwa.yaml");
    let content = std::fs::read_to_string(&stylesheet_path)
        .with_context(|| format!("read {}", stylesheet_path.display()))?;
    let data: Value = serde_yaml::from_str(&content)?;
    if let Some(chunks) = data.get("chunks").and_then(|c| c.as_sequence()) {
        for chunk in chunks {
            if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                for archive in archives {
                    if let Some(objects) = archive.get("objects").and_then(|o| o.as_sequence()) {
                        for obj in objects {
                            if obj.get("_pbtype").and_then(|p| p.as_str())
                                == Some("TSS.StylesheetArchive")
                            {
                                if let Some(id) = archive_id(archive) {
                                    return Ok(id);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    bail!("StylesheetArchive not found in DocumentStylesheet.iwa.yaml")
}

fn find_media_style_id(unpacked_dir: &Path) -> Result<String> {
    let stylesheet_path = unpacked_dir.join("Index/DocumentStylesheet.iwa.yaml");
    let content = std::fs::read_to_string(&stylesheet_path)
        .with_context(|| format!("read {}", stylesheet_path.display()))?;
    let data: Value = serde_yaml::from_str(&content)?;
    if let Some(chunks) = data.get("chunks").and_then(|c| c.as_sequence()) {
        for chunk in chunks {
            if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                for archive in archives {
                    if let Some(objects) = archive.get("objects").and_then(|o| o.as_sequence()) {
                        for obj in objects {
                            if obj.get("_pbtype").and_then(|p| p.as_str())
                                == Some("TSD.MediaStyleArchive")
                            {
                                if let Some(id) = archive_id(archive) {
                                    return Ok(id);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    bail!("MediaStyleArchive not found in DocumentStylesheet.iwa.yaml")
}

fn create_shape_archives(
    shape_id: &str,
    style_id: &str,
    caption_id: &str,
    title_id: &str,
    slide_id: &str,
    stylesheet_id: &str,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    path_elements: Vec<serde_json::Value>,
    fill: serde_json::Value,
    stroke_width: f64,
    stroke_color: serde_json::Value,
    opacity: f64,
    angle: f64,
) -> Result<Vec<Value>> {
    let mut shape_properties = json!({
        "fill": fill,
        "stroke": {
            "cap": "ButtCap",
            "join": "MiterJoin",
            "miterLimit": 4.0,
            "width": stroke_width,
            "color": stroke_color,
            "pattern": {
                "type": "TSDSolidPattern",
                "count": 0,
                "phase": 0.0,
                "pattern": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
            }
        }
    });
    let mut override_count = if stroke_width > 0.0 { 2 } else { 1 };
    if (opacity - 1.0).abs() > f64::EPSILON {
        shape_properties["opacity"] = json!(opacity);
        override_count += 1;
    }

    let caption = yaml_from_json(json!({
        "header": {
            "_pbtype": "TSP.ArchiveInfo",
            "identifier": caption_id,
            "messageInfos": [{"type": 3097, "version": [10, 1, 0]}]
        },
        "objects": [{"_pbtype": "TSD.StandinCaptionArchive"}]
    }))?;
    let title = yaml_from_json(json!({
        "header": {
            "_pbtype": "TSP.ArchiveInfo",
            "identifier": title_id,
            "messageInfos": [{"type": 3097, "version": [10, 1, 0]}]
        },
        "objects": [{"_pbtype": "TSD.StandinCaptionArchive"}]
    }))?;
    let style = yaml_from_json(json!({
        "header": {
            "_pbtype": "TSP.ArchiveInfo",
            "identifier": style_id,
            "messageInfos": [{"type": 3015, "version": [1, 0, 5]}]
        },
        "objects": [{
            "_pbtype": "TSD.ShapeStyleArchive",
            "overrideCount": override_count,
            "shapeProperties": shape_properties,
            "super": {"stylesheet": {"identifier": stylesheet_id}}
        }]
    }))?;
    let shape = yaml_from_json(json!({
        "header": {
            "_pbtype": "TSP.ArchiveInfo",
            "identifier": shape_id,
            "messageInfos": [{
                "objectReferences": [caption_id, title_id, style_id],
                "type": 3004,
                "version": [1, 0, 5]
            }]
        },
        "objects": [{
            "_pbtype": "TSD.ShapeArchive",
            "pathsource": {
                "bezierPathSource": {
                    "naturalSize": {"height": height, "width": width},
                    "path": {"elements": path_elements}
                },
                "horizontalFlip": false,
                "verticalFlip": false
            },
            "style": {"identifier": style_id},
            "super": {
                "aspectRatioLocked": false,
                "caption": {"identifier": caption_id},
                "captionHidden": false,
                "geometry": {
                    "angle": angle,
                    "flags": 3,
                    "position": {"x": x, "y": y},
                    "size": {"height": height, "width": width}
                },
                "locked": false,
                "parent": {"identifier": slide_id},
                "title": {"identifier": title_id},
                "titleHidden": false
            }
        }]
    }))?;

    Ok(vec![caption, title, style, shape])
}

fn native_add_shape(
    unpacked_dir: &Path,
    shape_type: &str,
    x: f64,
    y: f64,
    mut width: f64,
    mut height: f64,
    color_str: &str,
    gradient: Option<&str>,
    gradient_type: &str,
    gradient_angle: f64,
    x2: Option<f64>,
    y2: Option<f64>,
    radius: f64,
    stroke_width: f64,
    stroke_color_str: &str,
    opacity: f64,
    angle: f64,
    target_slide_id: Option<&str>,
) -> Result<()> {
    let no_fill = is_no_fill_color(color_str);
    let fill = if let Some(g) = gradient {
        let stops = parse_gradient_colors_json(g)?;
        build_gradient_fill_json(&stops, gradient_type, gradient_angle, width, height)
    } else if no_fill {
        json!({})
    } else {
        let color = parse_color_json(color_str)?;
        json!({ "color": color })
    };
    let stroke_color = parse_color_json(stroke_color_str)?;

    let shape_kind = shape_type.to_ascii_lowercase();
    let path_elements = match shape_kind.as_str() {
        "rect" | "rectangle" => make_rect_path_json(width, height),
        "oval" | "ellipse" => make_oval_path_json(width, height),
        "circle" => {
            let size = width.min(height);
            width = size;
            height = size;
            make_oval_path_json(size, size)
        }
        "line" => {
            let lw = x2.unwrap_or(width);
            let lh = y2.unwrap_or(height);
            width = lw.abs().max(1.0);
            height = lh.abs().max(1.0);
            make_line_path_json(lw, lh)
        }
        "roundrect" | "roundedrect" => make_roundrect_path_json(width, height, radius),
        "triangle" => make_triangle_path_json(width, height),
        "star" => make_star_path_json(width, height, 5),
        "arrow" => make_arrow_path_json(width, height),
        _ => bail!("Unknown shape type: {}", shape_type),
    };

    let stylesheet_id = find_stylesheet_id(unpacked_dir)?;
    let (slide_path, mut slide_data, slide_id) = if let Some(sid) = target_slide_id {
        let (path, data) = load_slide_by_id(unpacked_dir, sid)?;
        (path, data, sid.to_string())
    } else {
        load_primary_slide_with_id(unpacked_dir)?
    };
    let max_id = find_max_archive_id(unpacked_dir)?;
    let shape_id = (max_id + 1).to_string();
    let style_id = (max_id + 2).to_string();
    let caption_id = (max_id + 3).to_string();
    let title_id = (max_id + 4).to_string();
    let new_ids = vec![
        shape_id.clone(),
        style_id.clone(),
        caption_id.clone(),
        title_id.clone(),
    ];

    let archives = create_shape_archives(
        &shape_id,
        &style_id,
        &caption_id,
        &title_id,
        &slide_id,
        &stylesheet_id,
        x,
        y,
        width,
        height,
        path_elements,
        fill,
        stroke_width,
        stroke_color,
        opacity,
        angle,
    )?;

    let Some(chunks) = slide_data
        .get_mut("chunks")
        .and_then(|c| c.as_sequence_mut())
    else {
        bail!("Slide YAML missing chunks");
    };
    if chunks.is_empty() {
        bail!("Slide YAML has no chunks");
    }
    let Some(first_archives) = chunks[0]
        .get_mut("archives")
        .and_then(|a| a.as_sequence_mut())
    else {
        bail!("Slide YAML chunk missing archives");
    };
    first_archives.extend(archives);

    update_slide_for_new_text(&mut slide_data, &shape_id)?;
    let slide_out = serde_yaml::to_string(&slide_data)?;
    std::fs::write(&slide_path, slide_out)?;

    update_metadata_for_text_add(unpacked_dir, &slide_id, &new_ids, "", &[])?;
    println!(
        "✓ Shape added type={} id={} at ({:.1}, {:.1}) size {:.1}x{:.1}",
        shape_kind, shape_id, x, y, width, height
    );
    Ok(())
}

fn native_add_custom_path_shape(
    unpacked_dir: &Path,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    color_str: &str,
    gradient: Option<&str>,
    gradient_type: &str,
    gradient_angle: f64,
    stroke_width: f64,
    stroke_color_str: &str,
    opacity: f64,
    angle: f64,
    path_elements: Vec<serde_json::Value>,
    target_slide_id: Option<&str>,
) -> Result<()> {
    let no_fill = is_no_fill_color(color_str);
    let fill = if let Some(g) = gradient {
        let stops = parse_gradient_colors_json(g)?;
        build_gradient_fill_json(&stops, gradient_type, gradient_angle, width, height)
    } else if no_fill {
        json!({})
    } else {
        let color = parse_color_json(color_str)?;
        json!({ "color": color })
    };
    let stroke_color = parse_color_json(stroke_color_str)?;

    let stylesheet_id = find_stylesheet_id(unpacked_dir)?;
    let (slide_path, mut slide_data, slide_id) = if let Some(sid) = target_slide_id {
        let (path, data) = load_slide_by_id(unpacked_dir, sid)?;
        (path, data, sid.to_string())
    } else {
        load_primary_slide_with_id(unpacked_dir)?
    };
    let max_id = find_max_archive_id(unpacked_dir)?;
    let shape_id = (max_id + 1).to_string();
    let style_id = (max_id + 2).to_string();
    let caption_id = (max_id + 3).to_string();
    let title_id = (max_id + 4).to_string();
    let new_ids = vec![
        shape_id.clone(),
        style_id.clone(),
        caption_id.clone(),
        title_id.clone(),
    ];

    let archives = create_shape_archives(
        &shape_id,
        &style_id,
        &caption_id,
        &title_id,
        &slide_id,
        &stylesheet_id,
        x,
        y,
        width,
        height,
        path_elements,
        fill,
        stroke_width,
        stroke_color,
        opacity,
        angle,
    )?;

    let Some(chunks) = slide_data
        .get_mut("chunks")
        .and_then(|c| c.as_sequence_mut())
    else {
        bail!("Slide YAML missing chunks");
    };
    if chunks.is_empty() {
        bail!("Slide YAML has no chunks");
    }
    let Some(first_archives) = chunks[0]
        .get_mut("archives")
        .and_then(|a| a.as_sequence_mut())
    else {
        bail!("Slide YAML chunk missing archives");
    };
    first_archives.extend(archives);

    update_slide_for_new_text(&mut slide_data, &shape_id)?;
    let slide_out = serde_yaml::to_string(&slide_data)?;
    std::fs::write(&slide_path, slide_out)?;

    update_metadata_for_text_add(unpacked_dir, &slide_id, &new_ids, "", &[])?;
    println!(
        "✓ Shape added type=path id={} at ({:.1}, {:.1}) size {:.1}x{:.1}",
        shape_id, x, y, width, height
    );
    Ok(())
}

fn create_media_style_opacity_override(
    base_style_archive: &Value,
    new_style_id: &str,
    opacity: f64,
) -> Result<Value> {
    let mut style_archive = base_style_archive.clone();
    if let Some(header) = style_archive
        .get_mut("header")
        .and_then(|h| h.as_mapping_mut())
    {
        header.insert(
            Value::String("identifier".to_string()),
            Value::String(new_style_id.to_string()),
        );
    }

    let Some(style_obj) = style_archive
        .get_mut("objects")
        .and_then(|o| o.as_sequence_mut())
        .and_then(|o| o.first_mut())
    else {
        return Ok(style_archive);
    };

    let Some(obj_map) = style_obj.as_mapping_mut() else {
        return Ok(style_archive);
    };
    let media_props = obj_map
        .entry(Value::String("mediaProperties".to_string()))
        .or_insert(Value::Mapping(serde_yaml::Mapping::new()));
    let Some(media_props_map) = media_props.as_mapping_mut() else {
        return Ok(style_archive);
    };
    let had_opacity = media_props_map.contains_key(&Value::String("opacity".to_string()));
    media_props_map.insert(
        Value::String("opacity".to_string()),
        serde_yaml::to_value(opacity)?,
    );
    if !had_opacity {
        increment_numeric_field(obj_map, "overrideCount")?;
    }
    Ok(style_archive)
}

#[derive(Debug, Clone)]
struct ImageInfo {
    width: u32,
    height: u32,
    digest: String,
}

fn get_image_info(image_path: &Path) -> Result<ImageInfo> {
    let _ = ImageReader::open(image_path)
        .with_context(|| format!("open image {}", image_path.display()))?;
    let (width, height) = image::image_dimensions(image_path)
        .with_context(|| format!("read dimensions {}", image_path.display()))?;
    let bytes = std::fs::read(image_path)
        .with_context(|| format!("read image {}", image_path.display()))?;
    let digest = BASE64_STANDARD.encode(Sha1::digest(&bytes));
    Ok(ImageInfo {
        width,
        height,
        digest,
    })
}

fn copy_image_to_data(unpacked_dir: &Path, image_path: &Path, data_id: &str) -> Result<String> {
    let data_dir = unpacked_dir.join("Data");
    std::fs::create_dir_all(&data_dir).with_context(|| format!("create {}", data_dir.display()))?;
    let suffix = image_path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let stem = image_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "image".to_string());
    let filename = format!("{}-{}{}", stem, data_id, suffix);
    let dest = data_dir.join(&filename);
    std::fs::copy(image_path, &dest)
        .with_context(|| format!("copy {} -> {}", image_path.display(), dest.display()))?;
    Ok(filename)
}

fn register_image_data_in_metadata(
    unpacked_dir: &Path,
    data_id: &str,
    image_info: &ImageInfo,
    filename: &str,
) -> Result<()> {
    let metadata_path = unpacked_dir.join("Index/Metadata.iwa.yaml");
    let content = std::fs::read_to_string(&metadata_path)
        .with_context(|| format!("read {}", metadata_path.display()))?;
    let mut metadata: Value = serde_yaml::from_str(&content)?;

    let Some(chunks) = metadata.get_mut("chunks").and_then(|c| c.as_sequence_mut()) else {
        bail!("Metadata missing chunks");
    };
    for chunk in chunks {
        let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) else {
            continue;
        };
        for archive in archives {
            let Some(objects) = archive.get_mut("objects").and_then(|o| o.as_sequence_mut()) else {
                continue;
            };
            for obj in objects {
                if obj.get("_pbtype").and_then(|p| p.as_str()) != Some("TSP.PackageMetadata") {
                    continue;
                }
                let Some(map) = obj.as_mapping_mut() else {
                    continue;
                };
                let datas = ensure_seq_at(map, "datas");
                datas.push(yaml_from_json(json!({
                    "attributes": {
                        "[TSD.ImageDataAttributes.image_data_attributes]": {
                            "pixelSize": {
                                "height": image_info.height as f64,
                                "width": image_info.width as f64
                            },
                            "shouldBeInterpretedAsGenericIfUntagged": false
                        }
                    },
                    "digest": image_info.digest,
                    "documentResourceLocator": "",
                    "fileName": filename,
                    "identifier": data_id,
                    "preferredFileName": filename
                }))?);
                let out = serde_yaml::to_string(&metadata)?;
                std::fs::write(&metadata_path, out)?;
                return Ok(());
            }
        }
    }

    bail!("TSP.PackageMetadata not found in metadata")
}

fn create_image_archives(
    image_id: &str,
    caption_id: &str,
    title_id: &str,
    data_id: &str,
    slide_id: &str,
    style_id: &str,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    orig_width: f64,
    orig_height: f64,
    angle: f64,
) -> Result<Vec<Value>> {
    let caption = yaml_from_json(json!({
        "header": {
            "_pbtype": "TSP.ArchiveInfo",
            "identifier": caption_id,
            "messageInfos": [{"type": 3097, "version": [10, 1, 0]}]
        },
        "objects": [{"_pbtype": "TSD.StandinCaptionArchive"}]
    }))?;
    let title = yaml_from_json(json!({
        "header": {
            "_pbtype": "TSP.ArchiveInfo",
            "identifier": title_id,
            "messageInfos": [{"type": 3097, "version": [10, 1, 0]}]
        },
        "objects": [{"_pbtype": "TSD.StandinCaptionArchive"}]
    }))?;
    let image_archive = yaml_from_json(json!({
        "header": {
            "_pbtype": "TSP.ArchiveInfo",
            "identifier": image_id,
            "messageInfos": [{
                "dataReferences": [data_id],
                "objectReferences": [caption_id, title_id, style_id],
                "type": 3005,
                "version": [1, 0, 5]
            }]
        },
        "objects": [{
            "_pbtype": "TSD.ImageArchive",
            "data": {"identifier": data_id},
            "flags": 0,
            "naturalSize": {"height": orig_height, "width": orig_width},
            "originalSize": {"height": orig_height, "width": orig_width},
            "style": {"identifier": style_id},
            "super": {
                "aspectRatioLocked": true,
                "caption": {"identifier": caption_id},
                "captionHidden": false,
                "geometry": {
                    "angle": angle,
                    "flags": 3,
                    "position": {"x": x, "y": y},
                    "size": {"height": height, "width": width}
                },
                "locked": false,
                "parent": {"identifier": slide_id},
                "title": {"identifier": title_id},
                "titleHidden": false
            }
        }]
    }))?;
    Ok(vec![caption, title, image_archive])
}

fn native_add_image(
    unpacked_dir: &Path,
    image_path: &Path,
    x: f64,
    y: f64,
    width: Option<f64>,
    height: Option<f64>,
    opacity: f64,
    angle: f64,
    target_slide_id: Option<&str>,
) -> Result<()> {
    if !image_path.exists() {
        bail!("Image not found: {}", image_path.display());
    }

    let image_info = get_image_info(image_path)?;
    let orig_w = image_info.width as f64;
    let orig_h = image_info.height as f64;

    let (disp_w, disp_h) = match (width, height) {
        (None, None) => {
            let w = orig_w.min(800.0);
            let h = w * orig_h / orig_w;
            (w, h)
        }
        (None, Some(h)) => (h * orig_w / orig_h, h),
        (Some(w), None) => (w, w * orig_h / orig_w),
        (Some(w), Some(h)) => (w, h),
    };

    let media_style_id = find_media_style_id(unpacked_dir)?;
    let stylesheet_id = find_stylesheet_id(unpacked_dir)?;
    let (slide_path, mut slide_data, slide_id) = if let Some(sid) = target_slide_id {
        let (path, data) = load_slide_by_id(unpacked_dir, sid)?;
        (path, data, sid.to_string())
    } else {
        load_primary_slide_with_id(unpacked_dir)?
    };
    let mut max_id = find_max_archive_id(unpacked_dir)?;

    let mut style_override_archive: Option<Value> = None;
    let mut style_for_image = media_style_id.clone();
    let mut add_style_external_ref = true;
    if (opacity - 1.0).abs() > f64::EPSILON {
        max_id += 1;
        let override_id = max_id.to_string();
        let base_style = find_stylesheet_archive_by_id(unpacked_dir, &media_style_id)?;
        style_override_archive = Some(create_media_style_opacity_override(
            &base_style,
            &override_id,
            opacity,
        )?);
        style_for_image = override_id;
        add_style_external_ref = false;
    }

    let data_id = (max_id + 1).to_string();
    let image_id = (max_id + 2).to_string();
    let caption_id = (max_id + 3).to_string();
    let title_id = (max_id + 4).to_string();
    let mut new_ids = vec![image_id.clone(), caption_id.clone(), title_id.clone()];
    if style_override_archive.is_some() {
        new_ids.insert(0, style_for_image.clone());
    }

    let copied_name = copy_image_to_data(unpacked_dir, image_path, &data_id)?;
    register_image_data_in_metadata(unpacked_dir, &data_id, &image_info, &copied_name)?;

    let mut archives = create_image_archives(
        &image_id,
        &caption_id,
        &title_id,
        &data_id,
        &slide_id,
        &style_for_image,
        x,
        y,
        disp_w,
        disp_h,
        orig_w,
        orig_h,
        angle,
    )?;
    if let Some(style_override) = style_override_archive {
        archives.insert(0, style_override);
    }

    let Some(chunks) = slide_data
        .get_mut("chunks")
        .and_then(|c| c.as_sequence_mut())
    else {
        bail!("Slide YAML missing chunks");
    };
    if chunks.is_empty() {
        bail!("Slide YAML has no chunks");
    }
    let Some(first_archives) = chunks[0]
        .get_mut("archives")
        .and_then(|a| a.as_sequence_mut())
    else {
        bail!("Slide YAML chunk missing archives");
    };
    first_archives.extend(archives);

    update_slide_for_new_text(&mut slide_data, &image_id)?;
    let slide_out = serde_yaml::to_string(&slide_data)?;
    std::fs::write(&slide_path, slide_out)?;

    let ext_refs: Vec<String> = if add_style_external_ref {
        vec![media_style_id]
    } else {
        Vec::new()
    };
    update_metadata_for_text_add(unpacked_dir, &slide_id, &new_ids, &stylesheet_id, &ext_refs)?;

    println!(
        "✓ Image added {} as id={} at ({:.1}, {:.1}) size {:.1}x{:.1}",
        image_path.display(),
        image_id,
        x,
        y,
        disp_w,
        disp_h
    );
    Ok(())
}

fn run_text_find_replace(args: &TextFindReplaceArgs) -> Result<()> {
    native_find_replace_text(
        &args.unpacked_dir,
        &args.find,
        &args.replace,
        args.slide.as_deref(),
    )
}

fn run_text_export(args: &TextExportArgs) -> Result<()> {
    let records = native_export_text(&args.unpacked_dir)?;

    if args.format == "csv" {
        if let Some(path) = &args.output {
            let mut f = File::create(path)?;
            writeln!(f, "id,slide,text")?;
            for rec in &records {
                // Escape CSV fields
                let text_escaped = rec.text.replace('"', "\"\"");
                writeln!(f, "{},{},\"{}\"", rec.id, rec.slide, text_escaped)?;
            }
            return Ok(());
        } else {
            println!("id,slide,text");
            for rec in &records {
                let text_escaped = rec.text.replace('"', "\"\"");
                println!("{},{},\"{}\"", rec.id, rec.slide, text_escaped);
            }
            return Ok(());
        };
    }

    // JSON format (default)
    let json = serde_json::to_string_pretty(&records)?;
    if let Some(path) = &args.output {
        std::fs::write(path, &json)?;
    } else {
        println!("{}", json);
    }
    Ok(())
}

#[derive(Debug, Serialize)]
struct TextRecord {
    id: String,
    slide: String,
    text: String,
}

fn native_export_text(unpacked_dir: &Path) -> Result<Vec<TextRecord>> {
    let index_dir = unpacked_dir.join("Index");
    if !index_dir.exists() {
        bail!("Missing Index directory: {}", index_dir.display());
    }

    let mut records: Vec<TextRecord> = Vec::new();

    for entry in std::fs::read_dir(&index_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("yaml") {
            continue;
        }

        let content = std::fs::read_to_string(&path)?;
        let data: Value = serde_yaml::from_str(&content).unwrap_or(Value::Null);

        // Infer slide label from filename
        let filename = path.file_name().unwrap_or_default().to_string_lossy();
        let slide_label = if filename.ends_with(".iwa.yaml") {
            filename.trim_end_matches(".iwa.yaml").to_string()
        } else if filename.ends_with(".yaml") {
            filename.trim_end_matches(".yaml").to_string()
        } else {
            filename.to_string()
        };

        if let Some(chunks) = data.get("chunks").and_then(|c| c.as_sequence()) {
            for chunk in chunks {
                if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                    for archive in archives {
                        let archive_id = archive
                            .get("header")
                            .and_then(|h| h.get("identifier"))
                            .map(|i| match i {
                                Value::Number(n) => n.to_string(),
                                Value::String(s) => s.clone(),
                                _ => String::new(),
                            })
                            .unwrap_or_default();

                        if let Some(objects) = archive.get("objects").and_then(|o| o.as_sequence())
                        {
                            for obj in objects {
                                if obj.get("_pbtype").and_then(|p| p.as_str())
                                    != Some("TSWP.StorageArchive")
                                {
                                    continue;
                                }

                                // Flatten text field
                                let text = if let Some(text_arr) =
                                    obj.get("text").and_then(|t| t.as_sequence())
                                {
                                    text_arr
                                        .iter()
                                        .filter_map(|t| t.as_str())
                                        .collect::<Vec<_>>()
                                        .join("\n")
                                } else {
                                    String::new()
                                };

                                if !text.is_empty() {
                                    records.push(TextRecord {
                                        id: archive_id.clone(),
                                        slide: slide_label.clone(),
                                        text,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(records)
}

fn run_image_add(args: &ImageAddArgs) -> Result<()> {
    native_add_image(
        &args.unpacked_dir,
        &args.image,
        args.x,
        args.y,
        args.width,
        args.height,
        args.opacity,
        args.angle,
        None,
    )
}

fn run_object_bounds(args: &ObjectBoundsArgs) -> Result<()> {
    // Native Rust implementation
    let bounds = native_get_bounds(&args.unpacked_dir)?;
    let json = serde_json::to_string_pretty(&bounds)?;

    if let Some(output) = &args.output {
        std::fs::write(output, &json)?;
        println!("Wrote bounds to {}", output.display());
    } else {
        println!("{}", json);
    }
    Ok(())
}

fn run_object_delete(args: &ObjectDeleteArgs) -> Result<()> {
    native_delete_object(&args.unpacked_dir, &args.object_id)
}

fn value_id_string(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn archive_id(archive: &Value) -> Option<String> {
    archive
        .get("header")
        .and_then(|h| h.get("identifier"))
        .and_then(value_id_string)
}

fn mapping_get_mut<'a>(value: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    value
        .as_mapping_mut()?
        .get_mut(Value::String(key.to_string()))
}

fn parse_u64_string_or_number(value: &Value) -> Option<u64> {
    match value {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.parse::<u64>().ok(),
        _ => None,
    }
}

fn make_identifier_ref(id: &str) -> Value {
    let mut m = serde_yaml::Mapping::new();
    m.insert(
        Value::String("identifier".to_string()),
        Value::String(id.to_string()),
    );
    Value::Mapping(m)
}

fn make_uuid_value() -> Value {
    let (lower, upper) = generate_uuid_pair();
    let mut uuid_map = serde_yaml::Mapping::new();
    uuid_map.insert(Value::String("lower".to_string()), Value::String(lower));
    uuid_map.insert(Value::String("upper".to_string()), Value::String(upper));
    Value::Mapping(uuid_map)
}

fn rewrite_identifiers_recursive(value: &mut Value, id_map: &HashMap<String, String>) {
    match value {
        Value::Mapping(map) => {
            if let Some(id_value) = map.get_mut(Value::String("identifier".to_string()))
                && let Some(old_id) = value_id_string(id_value)
                && let Some(new_id) = id_map.get(&old_id)
            {
                *id_value = Value::String(new_id.clone());
            }
            for v in map.values_mut() {
                rewrite_identifiers_recursive(v, id_map);
            }
        }
        Value::Sequence(seq) => {
            for item in seq.iter_mut() {
                match item {
                    Value::String(s) => {
                        if let Some(new_id) = id_map.get(s) {
                            *s = new_id.clone();
                        }
                    }
                    Value::Number(n) => {
                        let old_id = n.to_string();
                        if let Some(new_id) = id_map.get(&old_id) {
                            *item = Value::String(new_id.clone());
                        }
                    }
                    _ => rewrite_identifiers_recursive(item, id_map),
                }
            }
        }
        _ => {}
    }
}

fn sortable_id_key(id: &str) -> (u8, u64, &str) {
    match id.parse::<u64>() {
        Ok(n) => (0, n, ""),
        Err(_) => (1, 0, id),
    }
}

fn resolve_text_target_files(unpacked_dir: &Path, slide: Option<&str>) -> Result<Vec<PathBuf>> {
    let index_dir = unpacked_dir.join("Index");
    if !index_dir.exists() {
        bail!("Missing Index directory: {}", index_dir.display());
    }

    if slide.is_none() {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&index_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("yaml") {
                files.push(path);
            }
        }
        files.sort();
        return Ok(files);
    }

    let slide = slide.unwrap_or_default();
    let mut candidates: BTreeSet<PathBuf> = BTreeSet::new();

    let slide_path = Path::new(slide);
    if slide_path.exists() {
        candidates.insert(slide_path.to_path_buf());
    }

    if slide.chars().all(|c| c.is_ascii_digit()) {
        let p = index_dir.join(format!("Slide-{}.iwa.yaml", slide));
        if p.exists() {
            candidates.insert(p);
        }
    }

    let normalized = if slide.ends_with(".yaml") {
        slide.to_string()
    } else if slide.ends_with(".iwa") {
        format!("{}.yaml", slide)
    } else if slide.starts_with("Slide-") {
        format!("{}.iwa.yaml", slide)
    } else {
        slide.to_string()
    };

    let p = index_dir.join(normalized);
    if p.exists() {
        candidates.insert(p);
    }

    for entry in std::fs::read_dir(&index_dir)? {
        let entry = entry?;
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with("Slide-") && name.ends_with(".yaml") && name.contains(slide) {
            candidates.insert(path);
        }
    }

    if candidates.is_empty() {
        bail!(
            "Could not resolve slide '{}'. Try numeric ID (e.g. 4061487) or token (e.g. Slide-4061487).",
            slide
        );
    }

    Ok(candidates.into_iter().collect())
}

fn replace_in_storage_text_list(text_list: &mut [Value], find: &str, replace: &str) -> usize {
    let mut replacements = 0usize;
    for entry in text_list {
        if let Value::String(s) = entry {
            let count = s.matches(find).count();
            if count > 0 {
                let updated = s.replace(find, replace);
                *s = updated;
                replacements += count;
            }
        }
    }
    replacements
}

fn native_find_replace_text(
    unpacked_dir: &Path,
    find: &str,
    replace: &str,
    slide: Option<&str>,
) -> Result<()> {
    if find.is_empty() {
        bail!("--find must not be empty");
    }

    let target_files = resolve_text_target_files(unpacked_dir, slide)?;

    let mut files_scanned = 0usize;
    let mut storage_scanned = 0usize;
    let mut storage_changed = 0usize;
    let mut total_replacements = 0usize;
    let mut files_changed = 0usize;

    for yaml_file in target_files {
        files_scanned += 1;
        let content = std::fs::read_to_string(&yaml_file)?;
        let mut data: Value = serde_yaml::from_str(&content)?;

        let mut file_changed = false;
        if let Some(chunks) = data.get_mut("chunks").and_then(|c| c.as_sequence_mut()) {
            for chunk in chunks {
                if let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut())
                {
                    for archive in archives {
                        if let Some(objects) =
                            archive.get_mut("objects").and_then(|o| o.as_sequence_mut())
                        {
                            for obj in objects {
                                if obj.get("_pbtype").and_then(|p| p.as_str())
                                    != Some("TSWP.StorageArchive")
                                {
                                    continue;
                                }
                                storage_scanned += 1;
                                let Some(text_list) =
                                    obj.get_mut("text").and_then(|t| t.as_sequence_mut())
                                else {
                                    continue;
                                };
                                let replaced =
                                    replace_in_storage_text_list(text_list, find, replace);
                                if replaced > 0 {
                                    file_changed = true;
                                    storage_changed += 1;
                                    total_replacements += replaced;
                                }
                            }
                        }
                    }
                }
            }
        }

        if file_changed {
            let out = serde_yaml::to_string(&data)?;
            std::fs::write(&yaml_file, out)?;
            files_changed += 1;
        }
    }

    println!("Scanned files: {}", files_scanned);
    println!("Scanned StorageArchives: {}", storage_scanned);
    println!("Changed StorageArchives: {}", storage_changed);
    println!("Total replacements: {}", total_replacements);
    println!("Files updated: {}", files_changed);

    Ok(())
}

fn native_delete_object(unpacked_dir: &Path, target_id: &str) -> Result<()> {
    let slide_path = find_slide_yaml(unpacked_dir)?;
    let content = std::fs::read_to_string(&slide_path)?;
    let mut slide_data: Value = serde_yaml::from_str(&content)?;

    let mut archive_ids: HashSet<String> = HashSet::new();
    if let Some(chunks) = slide_data.get("chunks").and_then(|c| c.as_sequence()) {
        for chunk in chunks {
            if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                for archive in archives {
                    if let Some(id) = archive_id(archive) {
                        archive_ids.insert(id);
                    }
                }
            }
        }
    }

    if !archive_ids.contains(target_id) {
        println!("Object {} not found in slide archives", target_id);
        return Ok(());
    }

    let mut deps: HashMap<String, HashSet<String>> = HashMap::new();
    let mut rev: HashMap<String, HashSet<String>> = HashMap::new();

    if let Some(chunks) = slide_data.get("chunks").and_then(|c| c.as_sequence()) {
        for chunk in chunks {
            if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                for archive in archives {
                    let Some(aid) = archive_id(archive) else {
                        continue;
                    };
                    let Some(message_infos) = archive
                        .get("header")
                        .and_then(|h| h.get("messageInfos"))
                        .and_then(|m| m.as_sequence())
                    else {
                        continue;
                    };
                    for msg in message_infos {
                        let Some(refs) = msg.get("objectReferences").and_then(|r| r.as_sequence())
                        else {
                            continue;
                        };
                        for r in refs {
                            let Some(ref_id) = value_id_string(r) else {
                                continue;
                            };
                            if archive_ids.contains(&ref_id) {
                                deps.entry(aid.clone()).or_default().insert(ref_id.clone());
                                rev.entry(ref_id).or_default().insert(aid.clone());
                            }
                        }
                    }
                }
            }
        }
    }

    let mut delete_ids: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    delete_ids.insert(target_id.to_string());
    queue.push_back(target_id.to_string());

    while let Some(current) = queue.pop_front() {
        for dep in deps.get(&current).cloned().unwrap_or_default() {
            if delete_ids.contains(&dep) {
                continue;
            }
            let all_parents_deleted = rev
                .get(&dep)
                .map(|parents| parents.iter().all(|p| delete_ids.contains(p)))
                .unwrap_or(true);
            if all_parents_deleted {
                delete_ids.insert(dep.clone());
                queue.push_back(dep);
            }
        }
    }

    {
        let slide_obj = find_slide_archive(&mut slide_data)
            .ok_or_else(|| anyhow::anyhow!("No SlideArchive found"))?;

        if let Some(owned) = slide_obj
            .get_mut("ownedDrawables")
            .and_then(|o| o.as_sequence_mut())
        {
            owned.retain(|item| {
                item.get("identifier")
                    .and_then(value_id_string)
                    .map(|id| id != target_id)
                    .unwrap_or(true)
            });
        }
        if let Some(z_order) = slide_obj
            .get_mut("drawablesZOrder")
            .and_then(|z| z.as_sequence_mut())
        {
            z_order.retain(|item| {
                item.get("identifier")
                    .and_then(value_id_string)
                    .map(|id| id != target_id)
                    .unwrap_or(true)
            });
        }
    }

    let mut removed_refs = 0usize;
    if let Some(chunks) = slide_data
        .get_mut("chunks")
        .and_then(|c| c.as_sequence_mut())
    {
        for chunk in chunks.iter_mut() {
            if let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) {
                for archive in archives.iter_mut() {
                    if let Some(message_infos) = archive
                        .get_mut("header")
                        .and_then(|h| h.get_mut("messageInfos"))
                        .and_then(|m| m.as_sequence_mut())
                    {
                        for msg in message_infos.iter_mut() {
                            let Some(refs) = msg
                                .get_mut("objectReferences")
                                .and_then(|r| r.as_sequence_mut())
                            else {
                                continue;
                            };
                            let before = refs.len();
                            refs.retain(|r| {
                                r.as_str()
                                    .map(|id| !delete_ids.contains(id))
                                    .or_else(|| {
                                        r.as_i64().map(|id| !delete_ids.contains(&id.to_string()))
                                    })
                                    .unwrap_or(true)
                            });
                            removed_refs += before.saturating_sub(refs.len());
                            if refs.is_empty() {
                                if let Some(msg_map) = msg.as_mapping_mut() {
                                    msg_map.remove(Value::String("objectReferences".to_string()));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut removed_archives = 0usize;
    if let Some(chunks) = slide_data
        .get_mut("chunks")
        .and_then(|c| c.as_sequence_mut())
    {
        for chunk in chunks.iter_mut() {
            if let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) {
                let before = archives.len();
                archives.retain(|archive| {
                    archive_id(archive)
                        .map(|id| !delete_ids.contains(&id))
                        .unwrap_or(true)
                });
                removed_archives += before.saturating_sub(archives.len());
            }
        }
    }

    let out = serde_yaml::to_string(&slide_data)?;
    std::fs::write(&slide_path, out)?;

    let mut sorted_ids: Vec<String> = delete_ids.into_iter().collect();
    sorted_ids.sort_by(|a, b| sortable_id_key(a).cmp(&sortable_id_key(b)));
    println!("Deleted object {}", target_id);
    println!("  Removed archives: {}", removed_archives);
    println!("  Cleaned objectReferences: {}", removed_refs);
    println!("  IDs removed: {}", sorted_ids.join(", "));

    Ok(())
}

fn run_object_move(args: &ObjectMoveArgs) -> Result<()> {
    native_move_object(
        &args.unpacked_dir,
        &args.object_id,
        args.x,
        args.y,
        args.dx,
        args.dy,
    )
}

fn native_move_object(
    unpacked_dir: &Path,
    obj_id: &str,
    x: Option<f64>,
    y: Option<f64>,
    dx: Option<f64>,
    dy: Option<f64>,
) -> Result<()> {
    // Find slide file
    let index_dir = unpacked_dir.join("Index");
    let slide_path = std::fs::read_dir(&index_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("Slide-") && n.ends_with(".yaml"))
                .unwrap_or(false)
        })
        .ok_or_else(|| anyhow::anyhow!("No slide file found"))?;

    let content = std::fs::read_to_string(&slide_path)?;
    let mut data: Value = serde_yaml::from_str(&content)?;

    let obj_id_int: Option<i64> = obj_id.parse().ok();
    let mut found = false;
    let mut old_pos = (0.0, 0.0);
    let mut new_pos = (0.0, 0.0);

    if let Some(chunks) = data.get_mut("chunks").and_then(|c| c.as_sequence_mut()) {
        for chunk in chunks {
            if let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) {
                for archive in archives {
                    let matches = archive
                        .get("header")
                        .and_then(|h| h.get("identifier"))
                        .map(|i| match i {
                            Value::Number(n) => n.as_i64() == obj_id_int,
                            Value::String(s) => s == obj_id,
                            _ => false,
                        })
                        .unwrap_or(false);

                    if !matches {
                        continue;
                    }

                    if let Some(objects) =
                        archive.get_mut("objects").and_then(|o| o.as_sequence_mut())
                    {
                        for obj in objects {
                            // Find geometry (handles nesting)
                            let geometry = if let Some(g) =
                                obj.get_mut("super").and_then(|s| s.get_mut("geometry"))
                            {
                                Some(g)
                            } else if let Some(g) = obj.get_mut("geometry") {
                                Some(g)
                            } else {
                                None
                            };

                            if let Some(geom) = geometry {
                                if let Some(pos) = geom.get_mut("position") {
                                    let old_x =
                                        pos.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                    let old_y =
                                        pos.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                    old_pos = (old_x, old_y);

                                    // Calculate new position
                                    let new_x = if let Some(abs_x) = x {
                                        abs_x
                                    } else if let Some(delta_x) = dx {
                                        old_x + delta_x
                                    } else {
                                        old_x
                                    };

                                    let new_y = if let Some(abs_y) = y {
                                        abs_y
                                    } else if let Some(delta_y) = dy {
                                        old_y + delta_y
                                    } else {
                                        old_y
                                    };

                                    new_pos = (new_x, new_y);

                                    // Update position
                                    if let Some(pos_map) = pos.as_mapping_mut() {
                                        pos_map.insert(
                                            Value::String("x".to_string()),
                                            Value::Number(new_x.into()),
                                        );
                                        pos_map.insert(
                                            Value::String("y".to_string()),
                                            Value::Number(new_y.into()),
                                        );
                                    }

                                    found = true;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if !found {
        bail!("Object {} not found or has no geometry", obj_id);
    }

    // Write back
    let yaml_str = serde_yaml::to_string(&data)?;
    std::fs::write(&slide_path, yaml_str)?;

    println!(
        "✓ Moved {}: ({:.1}, {:.1}) → ({:.1}, {:.1})",
        obj_id, old_pos.0, old_pos.1, new_pos.0, new_pos.1
    );
    Ok(())
}

fn run_object_resize(args: &ObjectResizeArgs) -> Result<()> {
    native_resize_object(
        &args.unpacked_dir,
        &args.object_id,
        args.width,
        args.height,
        args.scale,
    )
}

fn native_resize_object(
    unpacked_dir: &Path,
    obj_id: &str,
    width: Option<f64>,
    height: Option<f64>,
    scale: Option<f64>,
) -> Result<()> {
    // Find slide file
    let index_dir = unpacked_dir.join("Index");
    let slide_path = std::fs::read_dir(&index_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("Slide-") && n.ends_with(".yaml"))
                .unwrap_or(false)
        })
        .ok_or_else(|| anyhow::anyhow!("No slide file found"))?;

    let content = std::fs::read_to_string(&slide_path)?;
    let mut data: Value = serde_yaml::from_str(&content)?;

    // Find object by ID and resize
    let obj_id_int: Option<i64> = obj_id.parse().ok();
    let mut found = false;
    let mut old_size = (0.0, 0.0);
    let mut new_size = (0.0, 0.0);

    if let Some(chunks) = data.get_mut("chunks").and_then(|c| c.as_sequence_mut()) {
        for chunk in chunks {
            if let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) {
                for archive in archives {
                    // Check if this archive matches the ID
                    let matches = archive
                        .get("header")
                        .and_then(|h| h.get("identifier"))
                        .map(|i| match i {
                            Value::Number(n) => n.as_i64() == obj_id_int,
                            Value::String(s) => s == obj_id,
                            _ => false,
                        })
                        .unwrap_or(false);

                    if !matches {
                        continue;
                    }

                    if let Some(objects) =
                        archive.get_mut("objects").and_then(|o| o.as_sequence_mut())
                    {
                        for obj in objects {
                            // Find geometry (handles nesting)
                            let geometry = if let Some(g) =
                                obj.get_mut("super").and_then(|s| s.get_mut("geometry"))
                            {
                                Some(g)
                            } else if let Some(g) = obj.get_mut("geometry") {
                                Some(g)
                            } else {
                                None
                            };

                            if let Some(geom) = geometry {
                                if let Some(size) = geom.get_mut("size") {
                                    let old_w =
                                        size.get("width").and_then(|v| v.as_f64()).unwrap_or(100.0);
                                    let old_h = size
                                        .get("height")
                                        .and_then(|v| v.as_f64())
                                        .unwrap_or(100.0);
                                    old_size = (old_w, old_h);

                                    // Calculate new size
                                    let (new_w, new_h) = if let Some(s) = scale {
                                        (old_w * s, old_h * s)
                                    } else {
                                        (width.unwrap_or(old_w), height.unwrap_or(old_h))
                                    };
                                    new_size = (new_w, new_h);

                                    // Update size
                                    if let Some(size_map) = size.as_mapping_mut() {
                                        size_map.insert(
                                            Value::String("width".to_string()),
                                            Value::Number(new_w.into()),
                                        );
                                        size_map.insert(
                                            Value::String("height".to_string()),
                                            Value::Number(new_h.into()),
                                        );
                                    }

                                    found = true;
                                }
                            }

                            // Update pathsource.bezierPathSource.naturalSize if exists
                            if found {
                                if let Some(ps) = obj.get_mut("pathsource") {
                                    if let Some(bps) = ps.get_mut("bezierPathSource") {
                                        if let Some(ns) = bps.get_mut("naturalSize") {
                                            if let Some(ns_map) = ns.as_mapping_mut() {
                                                ns_map.insert(
                                                    Value::String("width".to_string()),
                                                    Value::Number(new_size.0.into()),
                                                );
                                                ns_map.insert(
                                                    Value::String("height".to_string()),
                                                    Value::Number(new_size.1.into()),
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if !found {
        bail!("Object {} not found or has no geometry", obj_id);
    }

    // Write back
    let yaml_str = serde_yaml::to_string(&data)?;
    std::fs::write(&slide_path, yaml_str)?;

    println!(
        "✓ Resized {}: {:.0}x{:.0} → {:.0}x{:.0}",
        obj_id, old_size.0, old_size.1, new_size.0, new_size.1
    );
    Ok(())
}

fn run_object_reorder(args: &ObjectReorderArgs) -> Result<()> {
    native_reorder_objects(
        &args.unpacked_dir,
        args.list,
        args.object_id.as_deref(),
        args.to_front,
        args.to_back,
        args.index,
        args.swap.as_ref(),
    )
}

fn find_slide_archive(data: &mut Value) -> Option<&mut Value> {
    if let Some(chunks) = data.get_mut("chunks").and_then(|c| c.as_sequence_mut()) {
        for chunk in chunks {
            if let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) {
                for archive in archives {
                    if let Some(objects) =
                        archive.get_mut("objects").and_then(|o| o.as_sequence_mut())
                    {
                        for obj in objects {
                            if obj.get("_pbtype").and_then(|p| p.as_str())
                                == Some("KN.SlideArchive")
                            {
                                return Some(obj);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn native_reorder_objects(
    unpacked_dir: &Path,
    list: bool,
    obj_id: Option<&str>,
    to_front: bool,
    to_back: bool,
    index: Option<i32>,
    swap: Option<&Vec<String>>,
) -> Result<()> {
    let index_dir = unpacked_dir.join("Index");
    let slide_path = std::fs::read_dir(&index_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("Slide-") && n.ends_with(".yaml"))
                .unwrap_or(false)
        })
        .ok_or_else(|| anyhow::anyhow!("No slide file found"))?;

    let content = std::fs::read_to_string(&slide_path)?;
    let mut data: Value = serde_yaml::from_str(&content)?;

    // List mode
    if list || (obj_id.is_none() && swap.is_none()) {
        let slide_obj = find_slide_archive(&mut data)
            .ok_or_else(|| anyhow::anyhow!("No SlideArchive found"))?;

        if let Some(z_order) = slide_obj
            .get("drawablesZOrder")
            .and_then(|z| z.as_sequence())
        {
            println!(
                "Objects in z-order (0=back, {}=front):\n",
                z_order.len().saturating_sub(1)
            );
            println!("{:<6} {:<12} Type", "Index", "ID");
            println!("{}", "-".repeat(40));

            for (i, item) in z_order.iter().enumerate() {
                let id = item
                    .get("identifier")
                    .map(|v| match v {
                        Value::Number(n) => n.to_string(),
                        Value::String(s) => s.clone(),
                        _ => "?".to_string(),
                    })
                    .unwrap_or_else(|| "?".to_string());
                println!("{:<6} {:<12}", i, id);
            }
        }
        return Ok(());
    }

    // Swap mode
    if let Some(ids) = swap {
        if ids.len() != 2 {
            bail!("--swap requires exactly 2 IDs");
        }
        let slide_obj = find_slide_archive(&mut data)
            .ok_or_else(|| anyhow::anyhow!("No SlideArchive found"))?;

        if let Some(z_order) = slide_obj
            .get_mut("drawablesZOrder")
            .and_then(|z| z.as_sequence_mut())
        {
            let mut idx1: Option<usize> = None;
            let mut idx2: Option<usize> = None;

            for (i, item) in z_order.iter().enumerate() {
                let id = item
                    .get("identifier")
                    .map(|v| match v {
                        Value::Number(n) => n.to_string(),
                        Value::String(s) => s.clone(),
                        _ => String::new(),
                    })
                    .unwrap_or_default();

                if id == ids[0] {
                    idx1 = Some(i);
                }
                if id == ids[1] {
                    idx2 = Some(i);
                }
            }

            match (idx1, idx2) {
                (Some(i1), Some(i2)) => {
                    z_order.swap(i1, i2);
                    let yaml_str = serde_yaml::to_string(&data)?;
                    std::fs::write(&slide_path, yaml_str)?;
                    println!(
                        "✓ Swapped {} (now at {}) and {} (now at {})",
                        ids[0], i2, ids[1], i1
                    );
                }
                (None, _) => bail!("Object {} not found", ids[0]),
                (_, None) => bail!("Object {} not found", ids[1]),
            }
        }
        return Ok(());
    }

    // Move mode (requires obj_id)
    let target_id = obj_id.ok_or_else(|| anyhow::anyhow!("--id required for move operations"))?;
    let slide_obj =
        find_slide_archive(&mut data).ok_or_else(|| anyhow::anyhow!("No SlideArchive found"))?;

    if let Some(z_order) = slide_obj
        .get_mut("drawablesZOrder")
        .and_then(|z| z.as_sequence_mut())
    {
        // Find object index
        let mut found_idx: Option<usize> = None;
        for (i, item) in z_order.iter().enumerate() {
            let id = item
                .get("identifier")
                .map(|v| match v {
                    Value::Number(n) => n.to_string(),
                    Value::String(s) => s.clone(),
                    _ => String::new(),
                })
                .unwrap_or_default();
            if id == target_id {
                found_idx = Some(i);
                break;
            }
        }

        let idx = found_idx
            .ok_or_else(|| anyhow::anyhow!("Object {} not found in z-order", target_id))?;
        let item = z_order.remove(idx);

        let new_idx = if to_front {
            z_order.len()
        } else if to_back {
            0
        } else if let Some(i) = index {
            (i as usize).min(z_order.len())
        } else {
            bail!("Specify --to-front, --to-back, or --index");
        };

        z_order.insert(new_idx, item);

        let yaml_str = serde_yaml::to_string(&data)?;
        std::fs::write(&slide_path, yaml_str)?;

        let action = if to_front {
            "front"
        } else if to_back {
            "back"
        } else {
            "index"
        };
        println!("✓ Moved {} to {} (index {})", target_id, action, new_idx);
    }

    Ok(())
}

fn run_slide_inspect(args: &SlideInspectArgs) -> Result<()> {
    native_inspect_slide(&args.unpacked_dir, args.verbose)
}

fn run_slide_list(args: &SlideListArgs) -> Result<()> {
    native_list_slides(&args.unpacked_dir)
}

fn run_slide_duplicate(args: &SlideDuplicateArgs) -> Result<()> {
    native_duplicate_slide(&args.unpacked_dir, args.source, args.position)
}

fn run_slide_reorder(args: &SlideReorderArgs) -> Result<()> {
    native_reorder_slides(&args.unpacked_dir, args.source, args.target)
}

fn run_slide_delete(args: &SlideDeleteArgs) -> Result<()> {
    native_delete_slide(&args.unpacked_dir, args.source)
}

fn native_list_slides(unpacked_dir: &Path) -> Result<()> {
    let index_dir = unpacked_dir.join("Index");
    if !index_dir.exists() {
        bail!("Missing Index directory: {}", index_dir.display());
    }

    let mut slide_files: Vec<PathBuf> = std::fs::read_dir(&index_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with("Slide-") && n.ends_with(".yaml"))
                .unwrap_or(false)
        })
        .collect();
    slide_files.sort();

    for path in slide_files {
        let content = std::fs::read_to_string(&path)?;
        let data: Value = serde_yaml::from_str(&content)?;
        if let Some(chunks) = data.get("chunks").and_then(|c| c.as_sequence()) {
            for chunk in chunks {
                if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                    for archive in archives {
                        let Some(id) = archive_id(archive) else {
                            continue;
                        };
                        let Some(objects) = archive.get("objects").and_then(|o| o.as_sequence())
                        else {
                            continue;
                        };
                        for obj in objects {
                            if obj.get("_pbtype").and_then(|p| p.as_str())
                                != Some("KN.SlideArchive")
                            {
                                continue;
                            }
                            let drawable_count = obj
                                .get("drawablesZOrder")
                                .and_then(|d| d.as_sequence())
                                .map(|d| d.len())
                                .unwrap_or(0);
                            println!("id={} drawables={}", id, drawable_count);
                            break;
                        }
                    }
                }
            }
        }
    }

    Ok(())
}

fn native_duplicate_slide(
    unpacked_dir: &Path,
    source_index: usize,
    position: Option<usize>,
) -> Result<()> {
    let doc_path = unpacked_dir.join("Index/Document.iwa.yaml");
    let meta_path = unpacked_dir.join("Index/Metadata.iwa.yaml");
    if !doc_path.exists() {
        bail!("Missing {}", doc_path.display());
    }
    if !meta_path.exists() {
        bail!("Missing {}", meta_path.display());
    }

    let doc_raw = std::fs::read_to_string(&doc_path)?;
    let mut doc_data: Value = serde_yaml::from_str(&doc_raw)?;

    // Resolve source node ID from ShowArchive slideTree order.
    let mut slide_node_ids: Vec<String> = Vec::new();
    if let Some(chunks) = doc_data.get("chunks").and_then(|c| c.as_sequence()) {
        'outer: for chunk in chunks {
            let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) else {
                continue;
            };
            for archive in archives {
                let Some(objects) = archive.get("objects").and_then(|o| o.as_sequence()) else {
                    continue;
                };
                for obj in objects {
                    if obj.get("_pbtype").and_then(|p| p.as_str()) != Some("KN.ShowArchive") {
                        continue;
                    }
                    if let Some(slides) = obj
                        .get("slideTree")
                        .and_then(|s| s.get("slides"))
                        .and_then(|s| s.as_sequence())
                    {
                        for slide_ref in slides {
                            if let Some(id) = slide_ref.get("identifier").and_then(value_id_string)
                            {
                                slide_node_ids.push(id);
                            }
                        }
                    }
                    break 'outer;
                }
            }
        }
    }

    if slide_node_ids.is_empty() {
        bail!("No slides found in KN.ShowArchive.slideTree");
    }
    if source_index == 0 || source_index > slide_node_ids.len() {
        bail!(
            "Invalid --source {} (valid range: 1..={})",
            source_index,
            slide_node_ids.len()
        );
    }
    let source_node_id = slide_node_ids[source_index - 1].clone();

    // Resolve source slide ID from source node archive.
    let mut source_node_archive: Option<Value> = None;
    let mut source_slide_id: Option<String> = None;
    if let Some(chunks) = doc_data.get("chunks").and_then(|c| c.as_sequence()) {
        'outer2: for chunk in chunks {
            let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) else {
                continue;
            };
            for archive in archives {
                if archive_id(archive).as_deref() != Some(source_node_id.as_str()) {
                    continue;
                }
                source_node_archive = Some(archive.clone());
                if let Some(node_obj) = archive
                    .get("objects")
                    .and_then(|o| o.as_sequence())
                    .and_then(|o| o.first())
                {
                    source_slide_id = node_obj
                        .get("slide")
                        .and_then(|s| s.get("identifier"))
                        .and_then(value_id_string);
                }
                break 'outer2;
            }
        }
    }
    let Some(source_node_archive) = source_node_archive else {
        bail!("Source SlideNodeArchive {} not found", source_node_id);
    };
    let Some(source_slide_id) = source_slide_id else {
        bail!("Source node {} missing slide identifier", source_node_id);
    };

    let source_slide_path = unpacked_dir.join(format!("Index/Slide-{}.iwa.yaml", source_slide_id));
    if !source_slide_path.exists() {
        bail!("Source slide file missing: {}", source_slide_path.display());
    }
    let source_slide_raw = std::fs::read_to_string(&source_slide_path)?;
    let source_slide_data: Value = serde_yaml::from_str(&source_slide_raw)?;

    let mut source_slide_archive_ids: Vec<String> = Vec::new();
    if let Some(chunks) = source_slide_data
        .get("chunks")
        .and_then(|c| c.as_sequence())
    {
        for chunk in chunks {
            let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) else {
                continue;
            };
            for archive in archives {
                if let Some(id) = archive_id(archive) {
                    source_slide_archive_ids.push(id);
                }
            }
        }
    }
    if source_slide_archive_ids.is_empty() {
        bail!("No archives found in {}", source_slide_path.display());
    }

    // Build ID map.
    let max_id = find_max_archive_id(unpacked_dir)?;
    let mut id_map: HashMap<String, String> = HashMap::new();
    let mut next_id = max_id + 1;
    id_map.insert(source_node_id.clone(), next_id.to_string());
    let new_node_id = next_id.to_string();
    next_id += 1;
    for old_id in &source_slide_archive_ids {
        id_map.insert(old_id.clone(), next_id.to_string());
        next_id += 1;
    }
    let Some(new_slide_id) = id_map.get(&source_slide_id).cloned() else {
        bail!("Failed to map source slide id {}", source_slide_id);
    };

    // Clone + rewrite source node archive.
    let mut new_node_archive = source_node_archive.clone();
    if let Some(header_map) =
        mapping_get_mut(&mut new_node_archive, "header").and_then(|h| h.as_mapping_mut())
    {
        header_map.insert(
            Value::String("identifier".to_string()),
            Value::String(new_node_id.clone()),
        );
    }
    rewrite_identifiers_recursive(&mut new_node_archive, &id_map);

    // Clone + rewrite source slide file.
    let mut new_slide_data = source_slide_data.clone();
    rewrite_identifiers_recursive(&mut new_slide_data, &id_map);

    // Update Document.iwa: append node archive + slide ref + show message refs.
    let Some(doc_chunks) = doc_data.get_mut("chunks").and_then(|c| c.as_sequence_mut()) else {
        bail!("Document missing chunks");
    };
    if doc_chunks.is_empty() {
        bail!("Document has no chunks");
    }
    let Some(doc_archives) = doc_chunks[0]
        .get_mut("archives")
        .and_then(|a| a.as_sequence_mut())
    else {
        bail!("Document first chunk missing archives");
    };
    doc_archives.push(new_node_archive);

    let mut show_updated = false;
    for chunk in doc_chunks.iter_mut() {
        let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) else {
            continue;
        };
        for archive in archives.iter_mut() {
            let Some(objects) = archive.get_mut("objects").and_then(|o| o.as_sequence_mut()) else {
                continue;
            };
            for obj in objects.iter_mut() {
                if obj.get("_pbtype").and_then(|p| p.as_str()) != Some("KN.ShowArchive") {
                    continue;
                }
                let Some(obj_map) = obj.as_mapping_mut() else {
                    continue;
                };
                let slide_tree_value = obj_map
                    .entry(Value::String("slideTree".to_string()))
                    .or_insert_with(|| Value::Mapping(serde_yaml::Mapping::new()));
                let Some(slide_tree_map) = slide_tree_value.as_mapping_mut() else {
                    bail!("KN.ShowArchive.slideTree is not a mapping");
                };
                let slides_value = slide_tree_map
                    .entry(Value::String("slides".to_string()))
                    .or_insert_with(|| Value::Sequence(Vec::new()));
                let Some(slides_seq) = slides_value.as_sequence_mut() else {
                    bail!("KN.ShowArchive.slideTree.slides is not a sequence");
                };

                let mut insert_pos = position
                    .map(|p| p.saturating_sub(1))
                    .unwrap_or(source_index);
                if insert_pos > slides_seq.len() {
                    insert_pos = slides_seq.len();
                }
                slides_seq.insert(insert_pos, make_identifier_ref(&new_node_id));

                if let Some(header_map) = archive.get_mut("header").and_then(|h| h.as_mapping_mut())
                    && let Some(msg_infos) = header_map
                        .get_mut(Value::String("messageInfos".to_string()))
                        .and_then(|v| v.as_sequence_mut())
                {
                    for msg in msg_infos {
                        let Some(msg_map) = msg.as_mapping_mut() else {
                            continue;
                        };
                        let refs = msg_map
                            .entry(Value::String("objectReferences".to_string()))
                            .or_insert_with(|| Value::Sequence(Vec::new()));
                        let Some(ref_seq) = refs.as_sequence_mut() else {
                            continue;
                        };
                        let has_source = ref_seq.iter().any(|v| {
                            value_id_string(v).as_deref() == Some(source_node_id.as_str())
                        });
                        let has_new = ref_seq
                            .iter()
                            .any(|v| value_id_string(v).as_deref() == Some(new_node_id.as_str()));
                        if has_source && !has_new {
                            ref_seq.push(Value::String(new_node_id.clone()));
                        }
                    }
                }
                show_updated = true;
                break;
            }
            if show_updated {
                break;
            }
        }
        if show_updated {
            break;
        }
    }
    if !show_updated {
        bail!("Could not find KN.ShowArchive to update");
    }

    // Update Metadata.iwa with duplicated component + Document registration.
    let meta_raw = std::fs::read_to_string(&meta_path)?;
    let mut meta_data: Value = serde_yaml::from_str(&meta_raw)?;
    let Some(meta_chunks) = meta_data
        .get_mut("chunks")
        .and_then(|c| c.as_sequence_mut())
    else {
        bail!("Metadata missing chunks");
    };

    let mut pkg_meta_updated = false;
    for chunk in meta_chunks.iter_mut() {
        let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) else {
            continue;
        };
        for archive in archives.iter_mut() {
            let Some(objects) = archive.get_mut("objects").and_then(|o| o.as_sequence_mut()) else {
                continue;
            };
            for obj in objects.iter_mut() {
                if obj.get("_pbtype").and_then(|p| p.as_str()) != Some("TSP.PackageMetadata") {
                    continue;
                }
                let Some(pkg_map) = obj.as_mapping_mut() else {
                    continue;
                };

                let components = pkg_map
                    .entry(Value::String("components".to_string()))
                    .or_insert_with(|| Value::Sequence(Vec::new()));
                let Some(components_seq) = components.as_sequence_mut() else {
                    bail!("Metadata components is not a sequence");
                };

                let source_component = components_seq.iter().find(|comp| {
                    comp.get("identifier").and_then(value_id_string).as_deref()
                        == Some(source_slide_id.as_str())
                });
                let Some(source_component) = source_component else {
                    bail!(
                        "Could not find source slide component {} in Metadata",
                        source_slide_id
                    );
                };

                let mut new_component = source_component.clone();
                if let Some(comp_map) = new_component.as_mapping_mut() {
                    comp_map.insert(
                        Value::String("identifier".to_string()),
                        Value::String(new_slide_id.clone()),
                    );
                    comp_map.insert(
                        Value::String("locator".to_string()),
                        Value::String(format!("Slide-{}", new_slide_id)),
                    );

                    // Remap object IDs and issue fresh UUIDs.
                    let uuid_entries = comp_map
                        .entry(Value::String("objectUuidMapEntries".to_string()))
                        .or_insert_with(|| Value::Sequence(Vec::new()));
                    if let Some(uuid_seq) = uuid_entries.as_sequence_mut() {
                        for entry in uuid_seq {
                            let Some(entry_map) = entry.as_mapping_mut() else {
                                continue;
                            };
                            if let Some(id_value) =
                                entry_map.get_mut(Value::String("identifier".to_string()))
                                && let Some(old_id) = value_id_string(id_value)
                                && let Some(new_id) = id_map.get(&old_id)
                            {
                                *id_value = Value::String(new_id.clone());
                            }
                            entry_map.insert(Value::String("uuid".to_string()), make_uuid_value());
                        }
                    }

                    // Remap external object refs when present.
                    if let Some(ext_seq) = comp_map
                        .get_mut(Value::String("externalReferences".to_string()))
                        .and_then(|v| v.as_sequence_mut())
                    {
                        for ext in ext_seq {
                            let Some(ext_map) = ext.as_mapping_mut() else {
                                continue;
                            };
                            if let Some(obj_id_value) =
                                ext_map.get_mut(Value::String("objectIdentifier".to_string()))
                            {
                                if let Some(old_obj_id) = value_id_string(obj_id_value) {
                                    if old_obj_id.is_empty() {
                                        ext_map
                                            .remove(Value::String("objectIdentifier".to_string()));
                                    } else if let Some(new_obj_id) = id_map.get(&old_obj_id) {
                                        *obj_id_value = Value::String(new_obj_id.clone());
                                    }
                                }
                            }
                        }
                    }
                }
                components_seq.push(new_component);

                // Document component must register new node UUID and new slide external reference.
                if let Some(doc_component) = components_seq.iter_mut().find(|comp| {
                    comp.get("preferredLocator")
                        .and_then(|v| v.as_str())
                        .is_some_and(|s| s == "Document")
                        || comp.get("identifier").and_then(value_id_string).as_deref() == Some("1")
                }) && let Some(doc_map) = doc_component.as_mapping_mut()
                {
                    let doc_uuid_entries = doc_map
                        .entry(Value::String("objectUuidMapEntries".to_string()))
                        .or_insert_with(|| Value::Sequence(Vec::new()));
                    if let Some(uuid_seq) = doc_uuid_entries.as_sequence_mut() {
                        let exists = uuid_seq.iter().any(|entry| {
                            entry.get("identifier").and_then(value_id_string).as_deref()
                                == Some(new_node_id.as_str())
                        });
                        if !exists {
                            let mut entry = serde_yaml::Mapping::new();
                            entry.insert(
                                Value::String("identifier".to_string()),
                                Value::String(new_node_id.clone()),
                            );
                            entry.insert(Value::String("uuid".to_string()), make_uuid_value());
                            uuid_seq.push(Value::Mapping(entry));
                        }
                    }

                    let doc_ext_refs = doc_map
                        .entry(Value::String("externalReferences".to_string()))
                        .or_insert_with(|| Value::Sequence(Vec::new()));
                    if let Some(ext_seq) = doc_ext_refs.as_sequence_mut() {
                        let exists = ext_seq.iter().any(|entry| {
                            entry
                                .get("componentIdentifier")
                                .and_then(value_id_string)
                                .as_deref()
                                == Some(new_slide_id.as_str())
                        });
                        if !exists {
                            let mut ref_map = serde_yaml::Mapping::new();
                            ref_map.insert(
                                Value::String("componentIdentifier".to_string()),
                                Value::String(new_slide_id.clone()),
                            );
                            ext_seq.push(Value::Mapping(ref_map));
                        }
                    }
                }

                let mapped_max = id_map
                    .values()
                    .filter_map(|v| v.parse::<u64>().ok())
                    .max()
                    .unwrap_or(0);
                let current_last = pkg_map
                    .get(Value::String("lastObjectIdentifier".to_string()))
                    .and_then(parse_u64_string_or_number)
                    .unwrap_or(0);
                let final_last = current_last.max(mapped_max);
                pkg_map.insert(
                    Value::String("lastObjectIdentifier".to_string()),
                    Value::String(final_last.to_string()),
                );

                pkg_meta_updated = true;
                break;
            }
            if pkg_meta_updated {
                break;
            }
        }
        if pkg_meta_updated {
            break;
        }
    }
    if !pkg_meta_updated {
        bail!("Could not update TSP.PackageMetadata");
    }

    let insert_pos = position
        .map(|p| p.saturating_sub(1))
        .unwrap_or(source_index);
    let human_insert_pos = insert_pos + 1;

    let doc_out = serde_yaml::to_string(&doc_data)?;
    std::fs::write(&doc_path, doc_out)?;
    let new_slide_path = unpacked_dir.join(format!("Index/Slide-{}.iwa.yaml", new_slide_id));
    let new_slide_out = serde_yaml::to_string(&new_slide_data)?;
    std::fs::write(&new_slide_path, new_slide_out)?;
    let meta_out = serde_yaml::to_string(&meta_data)?;
    std::fs::write(&meta_path, meta_out)?;

    println!(
        "✓ Duplicated slide {} -> position {}",
        source_index, human_insert_pos
    );
    println!("  Source node: {}", source_node_id);
    println!("  Source slide: {}", source_slide_id);
    println!("  New node: {}", new_node_id);
    println!("  New slide: {}", new_slide_id);
    println!("  New file: {}", new_slide_path.display());
    Ok(())
}

fn native_reorder_slides(
    unpacked_dir: &Path,
    source_index: usize,
    target_index: usize,
) -> Result<()> {
    let doc_path = unpacked_dir.join("Index/Document.iwa.yaml");
    if !doc_path.exists() {
        bail!("Missing {}", doc_path.display());
    }

    let doc_raw = std::fs::read_to_string(&doc_path)?;
    let mut doc_data: Value = serde_yaml::from_str(&doc_raw)?;

    let mut reordered = false;
    let mut moved_node_id = String::new();
    let mut slide_count = 0usize;

    if let Some(chunks) = doc_data.get_mut("chunks").and_then(|c| c.as_sequence_mut()) {
        'outer: for chunk in chunks {
            let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) else {
                continue;
            };
            for archive in archives {
                let Some(objects) = archive.get_mut("objects").and_then(|o| o.as_sequence_mut())
                else {
                    continue;
                };
                for obj in objects {
                    if obj.get("_pbtype").and_then(|p| p.as_str()) != Some("KN.ShowArchive") {
                        continue;
                    }
                    let Some(obj_map) = obj.as_mapping_mut() else {
                        continue;
                    };
                    let slide_tree_value = obj_map
                        .entry(Value::String("slideTree".to_string()))
                        .or_insert_with(|| Value::Mapping(serde_yaml::Mapping::new()));
                    let Some(slide_tree_map) = slide_tree_value.as_mapping_mut() else {
                        bail!("KN.ShowArchive.slideTree is not a mapping");
                    };
                    let slides_value = slide_tree_map
                        .entry(Value::String("slides".to_string()))
                        .or_insert_with(|| Value::Sequence(Vec::new()));
                    let Some(slides_seq) = slides_value.as_sequence_mut() else {
                        bail!("KN.ShowArchive.slideTree.slides is not a sequence");
                    };

                    slide_count = slides_seq.len();
                    if source_index == 0 || source_index > slide_count {
                        bail!(
                            "Invalid --source {} (valid range: 1..={})",
                            source_index,
                            slide_count
                        );
                    }
                    if target_index == 0 || target_index > slide_count {
                        bail!(
                            "Invalid --target {} (valid range: 1..={})",
                            target_index,
                            slide_count
                        );
                    }
                    if source_index == target_index {
                        println!("No-op: source and target are both {}", source_index);
                        return Ok(());
                    }

                    let source_idx = source_index - 1;
                    let target_idx = target_index - 1;
                    let moved = slides_seq.remove(source_idx);
                    moved_node_id = moved
                        .get("identifier")
                        .and_then(value_id_string)
                        .unwrap_or_default();
                    slides_seq.insert(target_idx, moved);
                    reordered = true;
                    break 'outer;
                }
            }
        }
    }

    if !reordered {
        bail!("Could not find KN.ShowArchive to reorder slides");
    }

    let out = serde_yaml::to_string(&doc_data)?;
    std::fs::write(&doc_path, out)?;

    println!(
        "✓ Reordered slide {} -> {} (node {})",
        source_index, target_index, moved_node_id
    );
    println!("  Slide count: {}", slide_count);
    Ok(())
}

fn native_delete_slide(unpacked_dir: &Path, source_index: usize) -> Result<()> {
    let doc_path = unpacked_dir.join("Index/Document.iwa.yaml");
    let meta_path = unpacked_dir.join("Index/Metadata.iwa.yaml");
    if !doc_path.exists() {
        bail!("Missing {}", doc_path.display());
    }
    if !meta_path.exists() {
        bail!("Missing {}", meta_path.display());
    }

    let doc_raw = std::fs::read_to_string(&doc_path)?;
    let mut doc_data: Value = serde_yaml::from_str(&doc_raw)?;

    let mut deleted_node_id = String::new();
    let mut deleted_slide_id = String::new();
    let mut new_slide_count = 0usize;

    // Remove from ShowArchive.slideTree.slides and strip node refs from show header messageInfos.
    let mut show_updated = false;
    if let Some(chunks) = doc_data.get_mut("chunks").and_then(|c| c.as_sequence_mut()) {
        'show_loop: for chunk in chunks.iter_mut() {
            let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) else {
                continue;
            };
            for archive in archives.iter_mut() {
                let Some(objects) = archive.get_mut("objects").and_then(|o| o.as_sequence_mut())
                else {
                    continue;
                };
                for obj in objects.iter_mut() {
                    if obj.get("_pbtype").and_then(|p| p.as_str()) != Some("KN.ShowArchive") {
                        continue;
                    }
                    let Some(obj_map) = obj.as_mapping_mut() else {
                        continue;
                    };
                    let slide_tree_value = obj_map
                        .entry(Value::String("slideTree".to_string()))
                        .or_insert_with(|| Value::Mapping(serde_yaml::Mapping::new()));
                    let Some(slide_tree_map) = slide_tree_value.as_mapping_mut() else {
                        bail!("KN.ShowArchive.slideTree is not a mapping");
                    };
                    let slides_value = slide_tree_map
                        .entry(Value::String("slides".to_string()))
                        .or_insert_with(|| Value::Sequence(Vec::new()));
                    let Some(slides_seq) = slides_value.as_sequence_mut() else {
                        bail!("KN.ShowArchive.slideTree.slides is not a sequence");
                    };

                    let slide_count = slides_seq.len();
                    if source_index == 0 || source_index > slide_count {
                        bail!(
                            "Invalid --source {} (valid range: 1..={})",
                            source_index,
                            slide_count
                        );
                    }
                    if slide_count <= 1 {
                        bail!("Refusing to delete the last remaining slide");
                    }

                    let removed = slides_seq.remove(source_index - 1);
                    deleted_node_id = removed
                        .get("identifier")
                        .and_then(value_id_string)
                        .unwrap_or_default();
                    new_slide_count = slides_seq.len();

                    if let Some(header_map) =
                        archive.get_mut("header").and_then(|h| h.as_mapping_mut())
                        && let Some(msg_infos) = header_map
                            .get_mut(Value::String("messageInfos".to_string()))
                            .and_then(|v| v.as_sequence_mut())
                    {
                        for msg in msg_infos {
                            let Some(msg_map) = msg.as_mapping_mut() else {
                                continue;
                            };
                            if let Some(ref_seq) = msg_map
                                .get_mut(Value::String("objectReferences".to_string()))
                                .and_then(|v| v.as_sequence_mut())
                            {
                                ref_seq.retain(|entry| {
                                    value_id_string(entry).as_deref()
                                        != Some(deleted_node_id.as_str())
                                });
                                if ref_seq.is_empty() {
                                    msg_map.remove(Value::String("objectReferences".to_string()));
                                }
                            }
                        }
                    }

                    show_updated = true;
                    break 'show_loop;
                }
            }
        }
    }
    if !show_updated {
        bail!("Could not find KN.ShowArchive");
    }
    if deleted_node_id.is_empty() {
        bail!("Failed to resolve deleted slide node identifier");
    }

    // Resolve slide ID from node archive before removing node archive.
    if let Some(chunks) = doc_data.get("chunks").and_then(|c| c.as_sequence()) {
        'node_lookup: for chunk in chunks {
            let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) else {
                continue;
            };
            for archive in archives {
                if archive_id(archive).as_deref() != Some(deleted_node_id.as_str()) {
                    continue;
                }
                if let Some(node_obj) = archive
                    .get("objects")
                    .and_then(|o| o.as_sequence())
                    .and_then(|o| o.first())
                {
                    deleted_slide_id = node_obj
                        .get("slide")
                        .and_then(|s| s.get("identifier"))
                        .and_then(value_id_string)
                        .unwrap_or_default();
                }
                break 'node_lookup;
            }
        }
    }
    if deleted_slide_id.is_empty() {
        bail!(
            "Could not resolve slide identifier for node {}",
            deleted_node_id
        );
    }

    // Remove SlideNodeArchive from Document.iwa archives.
    let mut removed_node_archives = 0usize;
    if let Some(chunks) = doc_data.get_mut("chunks").and_then(|c| c.as_sequence_mut()) {
        for chunk in chunks.iter_mut() {
            let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) else {
                continue;
            };
            let before = archives.len();
            archives
                .retain(|archive| archive_id(archive).as_deref() != Some(deleted_node_id.as_str()));
            removed_node_archives += before.saturating_sub(archives.len());
        }
    }
    if removed_node_archives == 0 {
        bail!(
            "Expected to remove node archive {}, but none were removed",
            deleted_node_id
        );
    }

    let doc_out = serde_yaml::to_string(&doc_data)?;
    std::fs::write(&doc_path, doc_out)?;

    // Update Metadata.iwa.
    let meta_raw = std::fs::read_to_string(&meta_path)?;
    let mut meta_data: Value = serde_yaml::from_str(&meta_raw)?;
    let Some(meta_chunks) = meta_data
        .get_mut("chunks")
        .and_then(|c| c.as_sequence_mut())
    else {
        bail!("Metadata missing chunks");
    };

    let mut removed_slide_components = 0usize;
    let mut removed_doc_uuid_entries = 0usize;
    let mut removed_doc_external_refs = 0usize;
    let mut pkg_meta_updated = false;

    for chunk in meta_chunks.iter_mut() {
        let Some(archives) = chunk.get_mut("archives").and_then(|a| a.as_sequence_mut()) else {
            continue;
        };
        for archive in archives.iter_mut() {
            let Some(objects) = archive.get_mut("objects").and_then(|o| o.as_sequence_mut()) else {
                continue;
            };
            for obj in objects.iter_mut() {
                if obj.get("_pbtype").and_then(|p| p.as_str()) != Some("TSP.PackageMetadata") {
                    continue;
                }
                let Some(pkg_map) = obj.as_mapping_mut() else {
                    continue;
                };
                let components = pkg_map
                    .entry(Value::String("components".to_string()))
                    .or_insert_with(|| Value::Sequence(Vec::new()));
                let Some(components_seq) = components.as_sequence_mut() else {
                    bail!("Metadata components is not a sequence");
                };

                // Remove slide component entry.
                let before_components = components_seq.len();
                let target_locator = format!("Slide-{}", deleted_slide_id);
                components_seq.retain(|comp| {
                    let comp_id = comp.get("identifier").and_then(value_id_string);
                    let comp_locator = comp.get("locator").and_then(|v| v.as_str());
                    comp_id.as_deref() != Some(deleted_slide_id.as_str())
                        && comp_locator != Some(target_locator.as_str())
                });
                removed_slide_components += before_components.saturating_sub(components_seq.len());

                // Update Document component registrations.
                if let Some(doc_component) = components_seq.iter_mut().find(|comp| {
                    comp.get("preferredLocator")
                        .and_then(|v| v.as_str())
                        .is_some_and(|s| s == "Document")
                        || comp.get("identifier").and_then(value_id_string).as_deref() == Some("1")
                }) && let Some(doc_map) = doc_component.as_mapping_mut()
                {
                    if let Some(uuid_seq) = doc_map
                        .get_mut(Value::String("objectUuidMapEntries".to_string()))
                        .and_then(|v| v.as_sequence_mut())
                    {
                        let before = uuid_seq.len();
                        uuid_seq.retain(|entry| {
                            entry.get("identifier").and_then(value_id_string).as_deref()
                                != Some(deleted_node_id.as_str())
                        });
                        removed_doc_uuid_entries += before.saturating_sub(uuid_seq.len());
                    }

                    if let Some(ext_seq) = doc_map
                        .get_mut(Value::String("externalReferences".to_string()))
                        .and_then(|v| v.as_sequence_mut())
                    {
                        let before = ext_seq.len();
                        ext_seq.retain(|entry| {
                            entry
                                .get("componentIdentifier")
                                .and_then(value_id_string)
                                .as_deref()
                                != Some(deleted_slide_id.as_str())
                        });
                        removed_doc_external_refs += before.saturating_sub(ext_seq.len());
                    }
                }

                pkg_meta_updated = true;
                break;
            }
            if pkg_meta_updated {
                break;
            }
        }
        if pkg_meta_updated {
            break;
        }
    }
    if !pkg_meta_updated {
        bail!("Could not update TSP.PackageMetadata");
    }

    let meta_out = serde_yaml::to_string(&meta_data)?;
    std::fs::write(&meta_path, meta_out)?;

    // Delete Slide-XXXX.iwa.yaml file.
    let slide_file_path = unpacked_dir.join(format!("Index/Slide-{}.iwa.yaml", deleted_slide_id));
    let mut deleted_slide_file = false;
    if slide_file_path.exists() {
        std::fs::remove_file(&slide_file_path)
            .with_context(|| format!("remove {}", slide_file_path.display()))?;
        deleted_slide_file = true;
    }

    println!("✓ Deleted slide {}", source_index);
    println!("  Removed node: {}", deleted_node_id);
    println!("  Removed slide: {}", deleted_slide_id);
    println!("  Remaining slides: {}", new_slide_count);
    println!("  Removed node archives: {}", removed_node_archives);
    println!("  Removed slide components: {}", removed_slide_components);
    println!(
        "  Removed Document registrations: uuid_entries={}, external_refs={}",
        removed_doc_uuid_entries, removed_doc_external_refs
    );
    println!(
        "  Removed slide file: {}{}",
        slide_file_path.display(),
        if deleted_slide_file {
            ""
        } else {
            " (already missing)"
        }
    );
    Ok(())
}

fn native_inspect_slide(unpacked_dir: &Path, verbose: bool) -> Result<()> {
    let index_dir = unpacked_dir.join("Index");
    if !index_dir.exists() {
        bail!("Missing Index directory: {}", index_dir.display());
    }

    println!("Inspecting: {}\n", unpacked_dir.display());

    let mut type_counts: HashMap<String, usize> = HashMap::new();
    let mut text_items: Vec<(String, String)> = Vec::new(); // (id, text)
    let mut images: Vec<(String, f64, f64, f64, f64)> = Vec::new(); // (id, w, h, x, y)
    let mut tables: Vec<(String, String)> = Vec::new(); // (id, file)

    for entry in std::fs::read_dir(&index_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("yaml") {
            continue;
        }

        let content = std::fs::read_to_string(&path)?;
        let data: Value = serde_yaml::from_str(&content).unwrap_or(Value::Null);
        let filename = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();

        if let Some(chunks) = data.get("chunks").and_then(|c| c.as_sequence()) {
            for chunk in chunks {
                if let Some(archives) = chunk.get("archives").and_then(|a| a.as_sequence()) {
                    for archive in archives {
                        let id = archive
                            .get("header")
                            .and_then(|h| h.get("identifier"))
                            .map(|i| match i {
                                Value::Number(n) => n.to_string(),
                                Value::String(s) => s.clone(),
                                _ => String::new(),
                            })
                            .unwrap_or_default();

                        if let Some(objects) = archive.get("objects").and_then(|o| o.as_sequence())
                        {
                            for obj in objects {
                                let pbtype = obj
                                    .get("_pbtype")
                                    .and_then(|p| p.as_str())
                                    .unwrap_or("Unknown")
                                    .to_string();

                                *type_counts.entry(pbtype.clone()).or_insert(0) += 1;

                                // Collect text items
                                if pbtype == "TSWP.StorageArchive" {
                                    if let Some(text_arr) =
                                        obj.get("text").and_then(|t| t.as_sequence())
                                    {
                                        if let Some(first) =
                                            text_arr.first().and_then(|t| t.as_str())
                                        {
                                            let trimmed = first.trim();
                                            if !trimmed.is_empty() {
                                                let display = if trimmed.len() > 80 {
                                                    format!("{}...", &trimmed[..77])
                                                } else {
                                                    trimmed.to_string()
                                                };
                                                text_items.push((id.clone(), display));
                                            }
                                        }
                                    }
                                }

                                // Collect images
                                if pbtype == "TSD.ImageArchive" {
                                    let geo = obj.get("super").and_then(|s| s.get("geometry"));
                                    if let Some(g) = geo {
                                        let w = g
                                            .get("size")
                                            .and_then(|s| s.get("width"))
                                            .and_then(|v| v.as_f64())
                                            .unwrap_or(0.0);
                                        let h = g
                                            .get("size")
                                            .and_then(|s| s.get("height"))
                                            .and_then(|v| v.as_f64())
                                            .unwrap_or(0.0);
                                        let x = g
                                            .get("position")
                                            .and_then(|p| p.get("x"))
                                            .and_then(|v| v.as_f64())
                                            .unwrap_or(0.0);
                                        let y = g
                                            .get("position")
                                            .and_then(|p| p.get("y"))
                                            .and_then(|v| v.as_f64())
                                            .unwrap_or(0.0);
                                        images.push((id.clone(), w, h, x, y));
                                    }
                                }

                                // Collect tables
                                if pbtype == "TST.TableModelArchive" {
                                    tables.push((id.clone(), filename.clone()));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Print summary
    println!("{}", "=".repeat(60));
    println!("SUMMARY");
    println!("{}", "=".repeat(60));
    println!("Text boxes:  {}", text_items.len());
    println!("Images:      {}", images.len());
    println!("Tables:      {}", tables.len());
    println!("Total archives: {}", type_counts.values().sum::<usize>());

    // Print text items
    if !text_items.is_empty() {
        println!("\n{}", "=".repeat(60));
        println!("TEXT CONTENT");
        println!("{}", "=".repeat(60));
        for (id, text) in &text_items {
            println!("  [{}] \"{}\"", id, text);
        }
    }

    // Print images
    if !images.is_empty() {
        println!("\n{}", "=".repeat(60));
        println!("IMAGES");
        println!("{}", "=".repeat(60));
        for (id, w, h, x, y) in &images {
            println!("  [{}] {:.0}x{:.0} at ({:.0}, {:.0})", id, w, h, x, y);
        }
    }

    // Print tables
    if !tables.is_empty() {
        println!("\n{}", "=".repeat(60));
        println!("TABLES");
        println!("{}", "=".repeat(60));
        for (id, file) in &tables {
            println!("  [{}] in {}", id, file);
        }
    }

    // Verbose: show all archive types
    if verbose {
        println!("\n{}", "=".repeat(60));
        println!("ALL ARCHIVE TYPES");
        println!("{}", "=".repeat(60));
        let mut sorted: Vec<_> = type_counts.iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(a.1));
        for (pbtype, count) in sorted {
            println!("  {:4}  {}", count, pbtype);
        }
    }

    Ok(())
}

fn yaml_get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_mapping()?.get(Value::String(key.to_string()))
}

fn yaml_as_str(value: &Value) -> Option<&str> {
    value.as_str()
}

fn yaml_as_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.parse::<f64>().ok(),
        _ => None,
    }
}

fn yaml_identifier_string(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn to_hex_component(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn rgb_yaml_to_hex(color: &Value) -> Option<String> {
    let r = yaml_as_f64(yaml_get(color, "r")?)?;
    let g = yaml_as_f64(yaml_get(color, "g")?)?;
    let b = yaml_as_f64(yaml_get(color, "b")?)?;
    Some(format!(
        "#{:02X}{:02X}{:02X}",
        to_hex_component(r),
        to_hex_component(g),
        to_hex_component(b)
    ))
}

fn style_fill_string(style_obj: &Value) -> Option<String> {
    let shape_props = yaml_get(style_obj, "shapeProperties")?;
    let fill = yaml_get(shape_props, "fill")?;

    if let Some(color) = yaml_get(fill, "color")
        && let Some(hex) = rgb_yaml_to_hex(color)
    {
        return Some(hex);
    }

    // Gradient export: encode as comma-separated color stops for apply.
    let gradient = yaml_get(fill, "gradient")?;
    let stops = yaml_get(gradient, "stops")?.as_sequence()?;
    let mut colors = Vec::new();
    for stop in stops {
        if let Some(color) = yaml_get(stop, "color")
            && let Some(hex) = rgb_yaml_to_hex(color)
        {
            colors.push(hex);
        }
    }
    if colors.len() >= 2 {
        Some(colors.join(","))
    } else {
        None
    }
}

fn extract_shape_record(shape_obj: &Value) -> Option<ShapeRecord> {
    let super_obj = yaml_get(shape_obj, "super")?;
    let geometry = yaml_get(super_obj, "geometry")?;
    let position = yaml_get(geometry, "position")?;
    let size = yaml_get(geometry, "size")?;

    let x = yaml_as_f64(yaml_get(position, "x")?)?;
    let y = yaml_as_f64(yaml_get(position, "y")?)?;
    let width = yaml_as_f64(yaml_get(size, "width")?)?;
    let height = yaml_as_f64(yaml_get(size, "height")?)?;
    let angle = yaml_get(geometry, "angle").and_then(yaml_as_f64);

    let style_id = yaml_get(shape_obj, "style")
        .and_then(|v| yaml_get(v, "identifier"))
        .and_then(yaml_identifier_string);

    Some(ShapeRecord {
        x,
        y,
        width,
        height,
        angle,
        style_id,
    })
}

fn extract_shapes_from_slide_yaml(path: &Path) -> Result<Vec<ObjectSpec>> {
    let raw = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let doc: Value = serde_yaml::from_str(&raw)
        .with_context(|| format!("parse slide yaml {}", path.display()))?;

    let chunks = yaml_get(&doc, "chunks")
        .and_then(|v| v.as_sequence())
        .cloned()
        .unwrap_or_default();

    let mut style_fill_by_id: HashMap<String, String> = HashMap::new();
    let mut shape_records = Vec::new();

    for chunk in chunks {
        let archives = yaml_get(&chunk, "archives")
            .and_then(|v| v.as_sequence())
            .cloned()
            .unwrap_or_default();
        for archive in archives {
            let archive_id = yaml_get(&archive, "header")
                .and_then(|h| yaml_get(h, "identifier"))
                .and_then(yaml_identifier_string);
            let objects = yaml_get(&archive, "objects")
                .and_then(|v| v.as_sequence())
                .cloned()
                .unwrap_or_default();

            for obj in objects {
                let pbtype = yaml_get(&obj, "_pbtype")
                    .and_then(yaml_as_str)
                    .unwrap_or_default();
                if pbtype == "TSD.ShapeStyleArchive"
                    && let (Some(id), Some(fill)) = (archive_id.clone(), style_fill_string(&obj))
                {
                    style_fill_by_id.insert(id, fill);
                }
                if pbtype == "TSD.ShapeArchive"
                    && let Some(rec) = extract_shape_record(&obj)
                {
                    shape_records.push(rec);
                }
            }
        }
    }

    let mut objects = Vec::new();
    for rec in shape_records {
        let fill = rec
            .style_id
            .as_ref()
            .and_then(|id| style_fill_by_id.get(id))
            .cloned();
        let angle = rec.angle.filter(|a| a.abs() > f64::EPSILON);
        objects.push(ObjectSpec::Shape(ShapeObject {
            shape: default_shape_kind(),
            x: rec.x,
            y: rec.y,
            width: rec.width,
            height: rec.height,
            fill,
            stroke: None,
            opacity: None,
            angle,
            gradient: None,
            gradient_type: None,
            gradient_angle: None,
            path: None,
        }));
    }

    Ok(objects)
}

fn collect_slide_yaml_files(unpacked_dir: &Path) -> Vec<PathBuf> {
    let index_dir = unpacked_dir.join("Index");
    let mut files = Vec::new();
    for entry in WalkDir::new(index_dir)
        .max_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy();
        if name.starts_with("Slide-") && name.ends_with(".iwa.yaml") {
            files.push(entry.path().to_path_buf());
        }
    }
    files.sort();
    files
}

fn export_deck_spec(input: &Path, output: &Path) -> Result<()> {
    if !input.is_file() {
        bail!("input path not found: {}", input.display());
    }

    let tmp = TempDir::new().context("create temporary workspace")?;
    let unpacked = tmp.path().join("work");
    run_command(
        {
            let mut cmd = Command::new("keynote-parser");
            cmd.arg("unpack").arg(input).arg("-o").arg(&unpacked);
            cmd
        },
        "keynote-parser unpack for export",
    )?;

    let slide_files = collect_slide_yaml_files(&unpacked);
    if slide_files.is_empty() {
        bail!("no Slide-*.iwa.yaml files found in unpacked template");
    }

    let mut slides = Vec::new();
    for slide_file in slide_files {
        let objects = extract_shapes_from_slide_yaml(&slide_file)?;
        slides.push(SlideSpec {
            title: None,
            objects,
        });
    }

    let deck = DeckSpec {
        template: input.display().to_string(),
        slides,
    };

    write_deck_spec(output, &deck)?;
    println!("Exported {} -> {}", input.display(), output.display());
    Ok(())
}

fn summarize_spec(spec: &DeckSpec) -> (usize, usize) {
    let slide_count = spec.slides.len();
    let object_count = spec.slides.iter().map(|s| s.objects.len()).sum();
    (slide_count, object_count)
}

fn run_pkg_inspect(args: &PkgInspectArgs) -> Result<()> {
    let input = &args.input;
    if input.is_file() {
        if input
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("key"))
        {
            inspect_key_bundle(input, args.verbose)?;
        } else if input
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("iwa"))
        {
            inspect_iwa_file(input, args.verbose)?;
        } else {
            bail!(
                "unsupported input file {} (expected .key or .iwa)",
                input.display()
            );
        }
    } else if input.is_dir() {
        inspect_directory(input, args.verbose)?;
    } else {
        bail!("input path not found: {}", input.display());
    }
    Ok(())
}

fn run_pkg_ls(args: &PkgLsArgs) -> Result<()> {
    if !args.input.is_file() {
        bail!("input path not found: {}", args.input.display());
    }
    list_key_bundle(&args.input)
}

fn run_pkg_unpack(args: &PkgUnpackArgs) -> Result<()> {
    if !args.input.is_file() {
        bail!("input path not found: {}", args.input.display());
    }
    let ext = args
        .input
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "key" {
        // Prefer semantic unpack to YAML via keynote-parser; fall back to raw zip extraction.
        return run_keynote_parser_unpack(&args.input, args.output.as_deref())
            .or_else(|_| unpack_key_bundle(&args.input, args.output.as_deref()));
    }
    if ext == "iwa" {
        return unpack_key_bundle(&args.input, args.output.as_deref());
    }
    bail!(
        "pkg unpack expects .key or .iwa input: {}",
        args.input.display()
    )
}

fn run_pkg_pack(args: &PkgPackArgs) -> Result<()> {
    if has_yaml_archives(&args.input) {
        // YAML unpack tree needs keynote-parser compilation to .iwa before zipping.
        return run_keynote_parser_pack(&args.input, &args.output);
    }
    pack_directory(&args.input, &args.output)
}

fn run_deck_validate(args: &DeckValidateArgs) -> Result<()> {
    let deck = load_deck_spec(&args.spec)?;
    validate_deck_spec(&deck)?;
    let (slide_count, object_count) = summarize_spec(&deck);
    println!(
        "Spec valid: {} (slides={}, objects={})",
        args.spec.display(),
        slide_count,
        object_count
    );
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Pkg { command } => match command {
            PkgCommand::Inspect(args) => run_pkg_inspect(&args)?,
            PkgCommand::Ls(args) => run_pkg_ls(&args)?,
            PkgCommand::Unpack(args) => run_pkg_unpack(&args)?,
            PkgCommand::Pack(args) => run_pkg_pack(&args)?,
        },
        Commands::Deck { command } => match command {
            DeckCommand::Apply(args) => apply_deck_spec(&args.spec, &args.output)?,
            DeckCommand::Export(args) => export_deck_spec(&args.input, &args.output)?,
            DeckCommand::Validate(args) => run_deck_validate(&args)?,
        },
        Commands::Shape { command } => match command {
            ShapeCommand::Add(args) => run_shape_add(&args)?,
            ShapeCommand::Path { command } => match command {
                ShapePathCommand::Add(args) => run_shape_path_add(&args)?,
            },
        },
        Commands::Text { command } => match command {
            TextCommand::Add(args) => run_text_add(&args)?,
            TextCommand::FindReplace(args) => run_text_find_replace(&args)?,
            TextCommand::Export(args) => run_text_export(&args)?,
        },
        Commands::Image { command } => match command {
            ImageCommand::Add(args) => run_image_add(&args)?,
        },
        Commands::Object { command } => match command {
            ObjectCommand::Bounds(args) => run_object_bounds(&args)?,
            ObjectCommand::Delete(args) => run_object_delete(&args)?,
            ObjectCommand::Move(args) => run_object_move(&args)?,
            ObjectCommand::Resize(args) => run_object_resize(&args)?,
            ObjectCommand::Reorder(args) => run_object_reorder(&args)?,
        },
        Commands::Slide { command } => match command {
            SlideCommand::List(args) => run_slide_list(&args)?,
            SlideCommand::Inspect(args) => run_slide_inspect(&args)?,
            SlideCommand::Duplicate(args) => run_slide_duplicate(&args)?,
            SlideCommand::Reorder(args) => run_slide_reorder(&args)?,
            SlideCommand::Delete(args) => run_slide_delete(&args)?,
        },

        // Legacy verb-first aliases.
        Commands::InspectCompat(args) => run_pkg_inspect(&args)?,
        Commands::LsCompat(args) => run_pkg_ls(&args)?,
        Commands::UnpackCompat(args) => run_pkg_unpack(&args)?,
        Commands::PackCompat(args) => run_pkg_pack(&args)?,
        Commands::ApplyCompat(args) => apply_deck_spec(&args.spec, &args.output)?,
        Commands::ExportCompat(args) => export_deck_spec(&args.input, &args.output)?,
        Commands::ValidateCompat(args) => run_deck_validate(&args)?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snappy_chunk_counter_single_chunk() {
        let buf = [0x00_u8, 0x03, 0x00, 0x00, 0x01, 0x02, 0x03];
        let chunks = count_snappy_chunks(&buf).expect("count chunks");
        assert_eq!(chunks, 1);
    }

    #[test]
    fn snappy_chunk_counter_rejects_truncated_header() {
        let buf = [0x00_u8, 0x01];
        assert!(count_snappy_chunks(&buf).is_err());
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

    #[test]
    fn validate_shape_opacity_range() {
        let spec = DeckSpec {
            template: "template.key".to_string(),
            slides: vec![SlideSpec {
                title: None,
                objects: vec![ObjectSpec::Shape(ShapeObject {
                    shape: "rect".to_string(),
                    x: 10.0,
                    y: 10.0,
                    width: 100.0,
                    height: 100.0,
                    fill: Some("#FF0000".to_string()),
                    stroke: None,
                    opacity: Some(1.5),
                    angle: None,
                    gradient: None,
                    gradient_type: None,
                    gradient_angle: None,
                    path: None,
                })],
            }],
        };
        assert!(validate_deck_spec(&spec).is_err());
    }

    #[test]
    fn rgb_hex_conversion() {
        let color: Value =
            serde_yaml::from_str("r: 1.0\ng: 0.5\nb: 0.0\na: 1.0\nmodel: rgb\nrgbspace: srgb\n")
                .expect("yaml parse");
        let hex = rgb_yaml_to_hex(&color).expect("hex");
        assert_eq!(hex, "#FF8000");
    }

    #[test]
    fn parse_custom_path_elements_accepts_array() {
        let path = r#"[{"type":"moveTo","points":[{"x":0,"y":0}]},{"type":"lineTo","points":[{"x":10,"y":20}]},{"type":"closeSubpath"}]"#;
        let elems = parse_custom_path_elements_json(path).expect("valid path");
        assert_eq!(elems.len(), 3);
    }

    #[test]
    fn parse_custom_path_elements_accepts_elements_object() {
        let path = r#"{"elements":[{"type":"moveTo","points":[{"x":0,"y":0}]},{"type":"curveTo","points":[{"x":1,"y":2},{"x":3,"y":4},{"x":5,"y":6}]}]}"#;
        let elems = parse_custom_path_elements_json(path).expect("valid path object");
        assert_eq!(elems.len(), 2);
    }

    #[test]
    fn parse_custom_path_elements_rejects_invalid_curve_points() {
        let path = r#"[{"type":"curveTo","points":[{"x":1,"y":2},{"x":3,"y":4}]}]"#;
        let err = parse_custom_path_elements_json(path).expect_err("curveTo must reject <3 points");
        assert!(err.to_string().contains("curveTo"));
    }

    #[test]
    fn parse_custom_path_elements_rejects_unknown_type() {
        let path = r#"[{"type":"arcTo","points":[{"x":0,"y":0}]}]"#;
        let err = parse_custom_path_elements_json(path).expect_err("unknown type must fail");
        assert!(err.to_string().contains("unsupported type"));
    }

    #[test]
    fn no_fill_color_aliases_are_recognized() {
        assert!(is_no_fill_color("transparent"));
        assert!(is_no_fill_color("none"));
        assert!(is_no_fill_color("NoFill"));
        assert!(!is_no_fill_color("blue"));
    }
}

// Quick test of generated types
#[cfg(test)]
mod proto_tests {
    use super::generated::*;

    #[test]
    fn test_types_exist() {
        // Core types
        let _ref: tsp::Reference = tsp::Reference::default();

        // Slide types
        let _slide = kn::SlideArchive::default();
        let _node = kn::SlideNodeArchive::default();

        // Shape types
        let _shape = tsd::ShapeArchive::default();
        let _geom = tsd::GeometryArchive::default();

        // Text types
        let _text = tswp::StorageArchive::default();

        // Table types
        let _table = tst::TableModelArchive::default();

        println!("All essential types available!");
    }
}

// Test IWA parsing
#[cfg(test)]
mod iwa_tests {
    use super::generated::kn::SlideArchive;
    use super::iwa::*;
    use prost::Message;
    use std::fs;

    #[test]
    fn test_parse_real_iwa() {
        // Use raw unzipped Slide file
        let data = fs::read("/tmp/rust_raw_test/Index/Slide-4061487.iwa")
            .expect("Need to run: keynote_tool pkg unpack first");

        let decompressed = decompress_iwa(&data).expect("Failed to decompress");
        let archives = parse_archives(&decompressed).expect("Failed to parse");

        println!("Found {} archives", archives.len());
        for arch in &archives {
            println!(
                "  Archive {}: {} objects",
                arch.identifier,
                arch.objects.len()
            );
            for obj in &arch.objects {
                println!("    Type {}: {} bytes", obj.message_type, obj.data.len());
            }
        }

        assert_eq!(archives.len(), 15, "Expected known archive count");
        assert_eq!(
            archives[0].identifier, 4061487,
            "First archive should be SlideArchive container"
        );
        assert_eq!(
            archives[0].objects.len(),
            1,
            "First archive should contain exactly one object"
        );
        assert_eq!(
            archives[0].objects[0].message_type, 5,
            "First object type should be SlideArchive (type 5)"
        );

        let slide = SlideArchive::decode(archives[0].objects[0].data.as_slice())
            .expect("Decode first object as SlideArchive");
        println!(
            "Decoded SlideArchive: owned_drawables={}",
            slide.owned_drawables.len()
        );
    }
}

#[cfg(test)]
mod debug_tests {
    use super::iwa::*;
    use std::fs;

    #[test]
    fn test_decompress() {
        let data = fs::read("/tmp/rust_raw_test/Index/Slide-4061487.iwa").unwrap();
        println!("Raw size: {}", data.len());
        println!("First 20 raw bytes: {:02x?}", &data[0..20]);

        let decompressed = decompress_iwa(&data).unwrap();
        println!("Decompressed size: {}", decompressed.len());
        println!(
            "First 50 decompressed bytes: {:02x?}",
            &decompressed[0..50.min(decompressed.len())]
        );
    }
}
