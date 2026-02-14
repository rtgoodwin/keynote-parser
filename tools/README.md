# Keynote Manipulation Tools

These tools work with unpacked Keynote presentations (via `keynote-parser`).

## Workflow

```bash
# 1. Unpack
keynote-parser unpack presentation.key -o ./unpacked

# 2. Inspect
python tools/inspect_slide.py ./unpacked

# 3. Modify
python tools/add_text_box.py ./unpacked --text "Hello!" --style title
python tools/add_image.py ./unpacked --image photo.jpg --x 100 --y 200
python tools/find_replace_text.py ./unpacked --find "OLD" --replace "NEW"

# 4. Repack
keynote-parser pack ./unpacked -o output.key
```

## Available Tools

### inspect_slide.py
Show what's on a slide (text, images, tables).

```bash
python tools/inspect_slide.py <unpacked_dir> [-v]
```

### add_text_box.py
Add a styled text box to a slide.

```bash
python tools/add_text_box.py <unpacked_dir> --text "Your text" [options]

Options:
  --style    Style preset: title, heading, body, caption, small, huge
  --x, --y   Position (default: 200, 300)
  --width, --height  Size (default: 400, 100)
```

### add_image.py
Add an image to a slide.

```bash
python tools/add_image.py <unpacked_dir> --image /path/to/image.jpg [options]

Options:
  --x, --y       Position (default: 200, 200)
  --width        Display width (preserves aspect ratio)
  --height       Display height (preserves aspect ratio)
```

### find_replace_text.py
Bulk find and replace text across slides.

```bash
python tools/find_replace_text.py <unpacked_dir> --find "old" --replace "new"

Options:
  --slide    Limit to specific slide (ID or filename pattern)
  --dry-run  Show what would change without modifying
```

## Requirements

```bash
pip install pyyaml pillow
```

## Technical Details

See `docs/KEYNOTE_MANIPULATION_GUIDE.md` for format documentation.
