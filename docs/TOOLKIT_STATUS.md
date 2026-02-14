# Keynote Parser Toolkit Status

## Overview

Tools for manipulating Keynote 14.5 .key files at the binary/protobuf level.

## Python Tools (16 total)

| Tool | Description | Status |
|------|-------------|--------|
| `add_image.py` | Add image to slide | ✅ Working |
| `add_shape.py` | Add shape (rect, oval, line, etc) | ✅ Working |
| `add_table.py` | Add/clone table from seed | ✅ Working |
| `add_text_box.py` | Add text box to slide | ✅ Working |
| `delete_object.py` | Delete drawable by ID | ✅ Working |
| `export_text.py` | Extract all text content | ✅ Working |
| `find_replace_text.py` | Find/replace text | ✅ Working |
| `get_bounds.py` | Get drawable bounds/positions | ✅ Working |
| `inspect_slide.py` | Inspect single slide | ✅ Working |
| `inspect_slides.py` | List all slides with IDs | ✅ Working |
| `inspect_table.py` | Analyze table structure | ✅ Working |
| `modify_table_cells.py` | Update table cell text | ✅ Working (NEW) |
| `move_object.py` | Move drawable position | ✅ Working |
| `prune_stylesheet.py` | Remove unused styles | ✅ Working |
| `reorder_objects.py` | Change z-order | ✅ Working |
| `resize_object.py` | Resize drawable | ✅ Working |

## Rust CLI (keynote_tool)

### Native Commands (8)

| Command | Description |
|---------|-------------|
| `object bounds` | Get drawable bounds |
| `text export` | Export text content |
| `text find-replace` | Find/replace text |
| `object delete` | Delete by ID |
| `object move` | Move position |
| `object resize` | Resize object |
| `object reorder` | Change z-order |
| `slide inspect` | Inspect slide |

### Python Shell-out Commands (3)

| Command | Shells to |
|---------|-----------|
| `shape add` | add_shape.py |
| `text add` | add_text_box.py |
| `image add` | add_image.py |

### Package Commands

| Command | Description |
|---------|-------------|
| `pkg unpack` | Unpack .key to YAML |
| `pkg pack` | Pack YAML to .key |
| `pkg inspect` | IWA structure stats |
| `pkg ls` | List files in .key |

### Deck DSL Commands

| Command | Description |
|---------|-------------|
| `deck apply` | Apply spec to template |
| `deck export` | Export to spec |
| `deck validate` | Validate spec |

## Key Discoveries

### Table Modification
- **String-only modification works**: Update DataList entries, tile untouched
- **Seed-free creation crashes**: Tile binary requires HeaderStorageBucket alignment
- **Practical workflow**: Create via AppleScript → populate via modify_table_cells.py

### Tile Binary Format
- 24 bytes per cell: `type(4) | reserved(4) | flags(4) | string_key(4) | style_key(4) | refcount(4)`
- cellOffsets: uint16 per column (0xFFFF = empty)
- Documented in `docs/TABLE_REVERSE_ENGINEERING_PLAYBOOK.md`

## Performance

- Rust unpack/pack: ~50x faster than Python
- Native Rust tools: No Python interpreter overhead

## Requirements

- Python 3.x with PyYAML
- Rust toolchain for keynote_tool
- keynote-parser CLI (Python package)
