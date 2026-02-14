# Agent2 Task: Convert Python Tools to Native Rust

## Context
The Rust CLI (`keynote_tool`) currently shells out to Python for some commands.
With IWA parsing now working, we can convert these to native Rust.

## Location
`~/keynote-parser/rust_poc/keynote_tool/src/main.rs`

## Tools to Convert (in order of complexity)

### 1. delete_object (easiest)
Current: shells to `python tools/delete_object.py`
Needed: 
- Load slide YAML
- Remove object ID from `ownedDrawables` and `drawablesZOrder`  
- Save YAML

### 2. find_replace_text (medium)
Current: shells to `python tools/find_replace_text.py`
Needed:
- Scan all YAML files for TSWP.StorageArchive
- Find/replace in `text` field
- Save modified files

### 3. add_text_box (medium)
Current: shells to `python tools/add_text_box.py`
Needed:
- Find existing text box to clone (or create minimal structure)
- Update geometry, text content
- Add to slide drawables
- Update Metadata references

### 4. add_shape (harder)
Current: shells to `python tools/add_shape.py`
Needed:
- Clone existing shape or create TSD.ShapeArchive
- Set geometry, fill, stroke
- Add to slide drawables

### 5. add_image (hardest)
Current: shells to `python tools/add_image.py`
Needed:
- Copy image file to Data/
- Create TSD.ImageArchive with data reference
- Add to slide drawables
- Update Metadata data references

## Approach

For each tool:
1. Read the Python implementation to understand the logic
2. Implement in Rust using serde_yaml for YAML manipulation
3. Use existing patterns from move_object, resize_object, etc.
4. Test with `keynote_tool <command>` then pack and open in Keynote

## Existing Rust Implementations (for reference)
- `move_object` - modifies geometry.position in YAML
- `resize_object` - modifies geometry.size in YAML  
- `reorder_objects` - modifies drawablesZOrder array
- `get_bounds` - reads geometry from YAML
- `export_text` - scans for TSWP.StorageArchive

## Test Commands
```bash
cd ~/keynote-parser/rust_poc/keynote_tool
cargo build
./target/debug/keynote_tool --help

# Test delete_object
./target/debug/keynote_tool delete-object /tmp/test_work OBJECT_ID
```

## Success Criteria
- Commands work without Python dependency
- Output matches Python tool behavior
- Keynote opens resulting files without errors
