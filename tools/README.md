# Keynote Manipulation Tools

These tools work with unpacked Keynote presentations (via `keynote-parser`).

## Workflow

```bash
# 1. Unpack
keynote-parser unpack presentation.key -o ./unpacked

# 2. Use tools to modify
python tools/add_text_box.py ./unpacked --text "Hello!" --style title
python tools/add_image.py ./unpacked --image photo.jpg --x 100 --y 200

# 3. Repack
keynote-parser pack ./unpacked -o output.key
```

## Available Tools

### add_text_box.py
Add a styled text box to a slide.

```bash
python tools/add_text_box.py <unpacked_dir> --text "Your text" [options]

Options:
  --x, --y         Position (default: 200, 300)
  --width, --height  Size (default: 400, 100)
  --style          Style preset or ID (default: body)
  --list-styles    Show available presets

Style presets:
  title    - Large bold (85pt)
  heading  - Section heading (36pt bold)
  body     - Regular text (24pt)
  caption  - Small text (13pt)
  small    - Smallest (12pt)
  huge     - Massive display (250pt)
```

### add_image.py
Add an image to a slide.

```bash
python tools/add_image.py <unpacked_dir> --image /path/to/image.jpg [options]

Options:
  --x, --y         Position (default: 200, 200)
  --width          Display width (auto-scales height)
  --height         Display height (auto-scales width)
```

Supported formats: jpg, jpeg, png, gif, tiff

### find_replace_text.py (coming soon)
Bulk find and replace text across slides.

```bash
python tools/find_replace_text.py <unpacked_dir> --find "old" --replace "new"
```

## Requirements

- Python 3.8+
- PyYAML (`pip install pyyaml`)
- Pillow for add_image.py (`pip install pillow`)

## How It Works

Each tool:
1. Reads YAML files from the unpacked presentation
2. Creates/modifies archive structures
3. Registers new objects in Metadata.iwa (UUIDs, external refs)
4. Updates slide's `ownedDrawables` and `drawablesZOrder`

See `docs/KEYNOTE_MANIPULATION_GUIDE.md` for technical details.
