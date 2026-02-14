# Keynote Manipulation Tools

Tools for programmatic Keynote slide manipulation via `keynote-parser`.

## Quick Start

```bash
# 1. Unpack
keynote-parser unpack input.key -o ./work

# 2. Inspect & modify
python tools/inspect_slide.py ./work
python tools/inspect_table.py ./work
python tools/add_text_box.py ./work --text "Title" --style title --x 100 --y 50
python tools/add_image.py ./work --image logo.png --x 700 --y 50 --width 150
python tools/add_shape.py ./work --x 100 --y 200 --width 600 --height 300 --color "#336699"
python tools/add_table.py ./work --rows 2 --cols 2 --text-matrix "A|B;C|D"
python tools/find_replace_text.py ./work --find "DRAFT" --replace "FINAL"

# 3. Query
python tools/get_bounds.py ./work
python tools/export_text.py ./work --output texts.json

# 4. Repack
keynote-parser pack ./work -o output.key
```

## Available Tools

| Tool | Purpose |
|------|---------|
| `inspect_slide.py` | Summary view of slide contents |
| `inspect_table.py` | Deep table graph inspection (model/data/style/strokes) |
| `add_text_box.py` | Add styled text (title/heading/body/caption) |
| `add_image.py` | Add images with auto-scaling |
| `add_shape.py` | Add colored rectangles |
| `add_table.py` | Add/configure table from seed table |
| `find_replace_text.py` | Bulk text replacement |
| `export_text.py` | Extract all text to JSON/CSV |
| `get_bounds.py` | Query positions/sizes of objects |

## Tool Details

### add_text_box.py
```bash
--style    title|heading|body|caption|small|huge (or style ID)
--x, --y   Position
--width, --height   Size
```

### add_shape.py
```bash
--color    "#FF0000" | "1,0,0" | red|green|blue|yellow|orange|purple|gray
--x, --y, --width, --height   Geometry
```

### add_image.py
```bash
--image    Path to jpg/png/gif
--width    Display width (auto-height) OR
--height   Display height (auto-width)
```

### add_table.py
```bash
--rows, --cols                  Table size (default: 2x2)
--header-rows, --header-cols    Header sizes
--x, --y, --width, --height     Geometry
--text-matrix                   "A|B;C|D" row-major text
--fill-matrix                   "red|blue;#00FF00|yellow" row-major fills
--header-fill                   Header fill color
--body-fill                     Body/footer fill color
--border-color                  Border color
--border-width                  Border width (points)
--clone-model                   Independent cloned model/data/style/strokes
--in-place                      Edit seed table instead of duplicating
```
Note: v1 requires an existing table in the deck (seed table).

### find_replace_text.py
```bash
--find     Text to find
--replace  Replacement text
--slide    Limit to specific slide (optional)
```

### get_bounds.py / export_text.py
```bash
--output   Write to file (default: stdout)
--format   json|csv (export_text only)
```

## Requirements

```bash
pip install pyyaml pillow
```
