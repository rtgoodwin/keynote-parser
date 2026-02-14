# Keynote Parser Toolkit Status

*Last updated: 2026-02-14*

## Overview

Tools for manipulating Keynote 14.5 .key files at the binary/protobuf level.

## Rust CLI (keynote_tool) - Primary

### Native Commands (10 total)

| Command | Description |
|---------|-------------|
| `slide list` | List slides with IDs and drawable counts |
| `slide inspect` | Inspect slide contents |
| `object bounds` | Get drawable bounds |
| `object delete` | Delete by ID |
| `object move` | Move position |
| `object resize` | Resize object |
| `object reorder` | Change z-order |
| `text add` | Add text box (NEW - native) |
| `text export` | Export text content |
| `text find-replace` | Find/replace text |

### Python Shell-out Commands (2 remaining)

| Command | Shells to |
|---------|-----------|
| `shape add` | add_shape.py |
| `image add` | add_image.py |

### Package Commands (native)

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

## Python Tools (16 total)

| Tool | Description |
|------|-------------|
| `add_image.py` | Add image to slide |
| `add_shape.py` | Add shape (rect, oval, line) |
| `add_table.py` | Add/clone table from seed |
| `add_text_box.py` | Add text box |
| `delete_object.py` | Delete drawable |
| `export_text.py` | Extract text |
| `find_replace_text.py` | Find/replace |
| `get_bounds.py` | Get positions |
| `inspect_slide.py` | Inspect slide |
| `inspect_slides.py` | List all slides |
| `inspect_table.py` | Analyze tables |
| `modify_table_cells.py` | Update table cell text |
| `move_object.py` | Move drawable |
| `prune_stylesheet.py` | Remove unused styles |
| `reorder_objects.py` | Change z-order |
| `resize_object.py` | Resize drawable |

## Performance

- Rust unpack/pack: ~50x faster than Python
- Native Rust tools: No Python interpreter overhead
- 10 of 12 CLI commands now fully native

## Key Discoveries

### Table Modification
- **String-only modification works**: Update DataList entries
- **Practical workflow**: Create via AppleScript → populate via modify_table_cells.py

### Tile Binary Format
- 24 bytes per cell
- Documented in `docs/TABLE_REVERSE_ENGINEERING_PLAYBOOK.md`
