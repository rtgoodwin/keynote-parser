# Keynote File Manipulation Guide

## Overview

This guide documents how to programmatically manipulate Keynote 14.5 files using `keynote-parser`.

## Quick Start

```bash
# Install
pip install keynote-parser

# Basic workflow
keynote-parser unpack presentation.key -o ./unpacked
# ... modify YAML files ...
keynote-parser pack ./unpacked -o output.key
```

## Supported Operations

### 1. Modify Existing Text (Simple) ✅

Just change the `text` field in a `StorageArchive`:

```python
# Find StorageArchive with text and modify
for obj in archives:
    if obj.get('_pbtype') == 'TSWP.StorageArchive':
        if obj.get('text') == ['Old Text']:
            obj['text'] = ['New Text']
```

### 2. Add New Text Box (Complex) ✅

Use the provided tool:

```bash
python tools/add_text_box.py ./unpacked --text "Hello!" --x 200 --y 300
```

Or manually:
1. Create archives (StorageArchive, ShapeInfoArchive, StandinCaptionArchives)
2. Add to slide's `ownedDrawables` and `drawablesZOrder`
3. Register UUIDs in `Metadata.iwa` → component → `objectUuidMapEntries`
4. Add style refs to `externalReferences`
5. Update `lastObjectIdentifier`

See `docs/ADDING_NEW_OBJECTS.md` for details.

### 3. Remove Template Slides ✅

Can remove all but ONE template slide. The slide must reference it via `templateSlide`.

### 4. Remove Document Infrastructure ✅

Safely removable:
- `CalculationEngine.iwa`
- `ViewState.iwa`
- `AnnotationAuthorStorage.iwa`

## File Structure

```
presentation.key/
├── Index/
│   ├── Document.iwa           # Main document structure
│   ├── DocumentStylesheet.iwa # All styles (478+ archives)
│   ├── Metadata.iwa           # Component registry, UUIDs
│   ├── Slide-*.iwa            # Slide content
│   └── TemplateSlide-*.iwa    # Template definitions
├── Data/                      # Images, media
└── Metadata/                  # Plists
```

## Key Concepts

### Archive IDs
Every object has a unique numeric identifier. New objects need IDs higher than `lastObjectIdentifier`.

### UUID Registration
New objects must be registered in `Metadata.iwa`:
```yaml
objectUuidMapEntries:
  - identifier: 'NEW_ID'
    uuid: {lower: 'random_uint64', upper: 'random_uint64'}
```

### External References
Objects referencing styles need entries in `externalReferences`:
```yaml
externalReferences:
  - componentIdentifier: 'STYLESHEET_ID'
    objectIdentifier: 'STYLE_ID'
```

### Header MessageInfos
Archive headers contain type info and object references:
```yaml
header:
  identifier: 'ID'
  messageInfos:
    - type: 2011  # TSWP.ShapeInfoArchive
      version: [1, 0, 5]
      objectReferences: ['REF1', 'REF2']
```

## Tools

- `tools/add_text_box.py` - Add text boxes with proper registration
- `tools/prune_stylesheet.py` - Analyze stylesheet dependencies
- `tools/test_keynote_open.sh` - Test if a .key file opens

## Limitations

- Creating presentations from scratch is impractical (requires full stylesheet)
- Use template-based approach: start with existing .key, modify it
- Stylesheet contains 478+ interconnected style archives

## Minimum Requirements (Agent-Validated)

Based on isolation testing:

**REQUIRED for opening:**
- `externalReferences` in slide component for style dependencies

**OPTIONAL (recommended):**
- `objectUuidMapEntries` for new object UUIDs

See `docs/MINIMUM_METADATA_REQUIREMENTS.md` for detailed test results.
