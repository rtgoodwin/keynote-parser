# Table Reverse Engineering Playbook

Goal: move from **seed-table mutation** to **starter-free table creation**.

## Current status

- `tools/add_table.py` is practical and valid for real decks.
- It still depends on an existing `TST.TableInfoArchive` + `TST.TableModelArchive`.
- Key blocker for starter-free generation is tile packing:
  - `TST.Tile.rowInfos[].cellStorageBuffer`
  - `TST.Tile.rowInfos[].cellOffsets`

## Recommended workflow

1. Start from a tiny native table deck (1x1, then 2x2) created in Keynote.
2. Unpack both baseline and one-change variants.
3. Use `tools/inspect_table.py` to snapshot table graph.
4. Diff only one UI change at a time and record exact YAML/protobuf deltas.

## Single-change matrix

Run each as a separate native Keynote edit:

1. Change one cell text.
2. Change one cell fill.
3. Change one cell border color/width.
4. Insert one row.
5. Insert one column.
6. Toggle header row/column.
7. Merge a 2x1 region.

For each case capture:

- `Index/CalculationEngine.iwa.yaml`
- `Index/Tables/*.iwa.yaml`
- `Index/DocumentStylesheet.iwa.yaml`
- `Index/Metadata.iwa.yaml`

## Tools

### 1) Inspect graph

```bash
python tools/inspect_table.py /tmp/unpacked --json --output /tmp/table_report.json
```

### 2) Compare table-focused files

```bash
diff -u baseline/Index/CalculationEngine.iwa.yaml variant/Index/CalculationEngine.iwa.yaml
diff -u baseline/Index/DocumentStylesheet.iwa.yaml variant/Index/DocumentStylesheet.iwa.yaml
```

## What to decode first

Priority order:

1. `TST.Tile` row-level encoding (`cellStorageBuffer`, `cellOffsets`)
2. mapping of cell -> data list key
3. mapping of cell -> style key
4. row/column operations (`insert/remove`) impact on tile + headers

## Practical architecture target

Split future table creation into 3 layers:

1. **Model layer**: `TST.TableModelArchive` counts, refs, defaults.
2. **Store layer**: datalists (`string/richText/style`) + headers + strokes.
3. **Tile layer**: packed per-cell mapping.

Only layer 3 needs binary encode/decode to become starter-free.

## Near-term shipping rule

Keep shipping starter-based controls while reverse engineering:

- geometry
- text
- fills
- borders
- headers

That provides immediate user value while de-risking tile decoding.

---

## Session Update: Feb 14, 2026

### Fixed: Duplicate Table Bug
- `add_table.py` now removes seed table from slide drawables when creating new table
- Use `--in-place` to modify existing table without creating new one

### Seed-Free Table Creation: What We Need

Based on reverse engineering, a table requires these interconnected archives:

```
CalculationEngine.iwa
├── TSCE.CalculationEngineArchive (manages calc graph)
├── TST.TableInfoArchive ─────────┐ (main container)
│   ├── tableModel ───────────────┼──► TST.TableModelArchive
│   ├── caption ──────────────────┼──► caption drawable
│   └── summaryModel ─────────────┼──► summary model
│                                 │
Tables/DataList-*.iwa ◄───────────┤ (cell data by type)
├── STRING datalist               │
├── RICH_TEXT_PAYLOAD datalist    │
├── STYLE datalist                │
└── ...                           │
                                  │
Tables/Tile-*.iwa ◄───────────────┤ (cell→datalist mapping)
├── cellStorageBuffer (BINARY)    │  ← KEY BLOCKER
├── cellOffsets (BINARY)          │  ← KEY BLOCKER
└── rowInfos                      │
                                  │
Tables/HeaderStorageBucket-*.iwa ◄┘ (row/col headers)
```

### Remaining Blockers for Seed-Free

1. **Tile binary encoding** - `cellStorageBuffer` and `cellOffsets` are packed binary
   - Each cell maps to indices in various DataLists
   - Format: per-cell struct with datalist keys
   
2. **Style references** - Tables reference styles from DocumentStylesheet
   - Cell styles, border styles, fill styles
   - May need minimum style set

3. **UUID generation** - Various archives have UUIDs that must be unique

### Current Capability vs Seed-Free

| Feature | Current (Seed-Based) | Seed-Free Needed |
|---------|---------------------|------------------|
| Position/Size | ✅ Full control | Same |
| Cell text | ✅ Via DataList | Need Tile encoding |
| Cell fills | ✅ Via style refs | Need style creation |
| Borders | ✅ Via style refs | Need style creation |
| Row/Col count | ⚠️ Shared model | Need Tile resize |
| Add to new slide | ✅ Works | Need full creation |

### Recommended Next Steps

1. **Decode Tile format** - Hex dump native tables, map cell→offset patterns
2. **Minimal style set** - What styles must exist for a table?
3. **Test: Create from scratch** - Try building TableInfoArchive manually


### Tile Format Decoded! (Feb 14)

**cellOffsets** - uint16 array, pairs of (byte_offset, 0xFFFF):
```
[0, 0xFFFF, 24, 0xFFFF, ...]
Cell 0 at offset 0, Cell 1 at offset 24, etc.
0xFFFF = padding/end marker
```

**cellStorageBuffer** - 24 bytes per cell (6 x uint32 LE):
```
Offset  Type    Field         Example
0       uint32  cell_type     0x0305 (773) = text cell
4       uint32  reserved      0
8       uint32  flags         0x21008 = has_string | has_style  
12      uint32  string_key    DataList entry key (1,2,3,4...)
16      uint32  style_key     Style index (5)
20      uint32  refcount      1
```

**DataList** - maps keys to values:
```yaml
entries:
- key: 1
  string: "A1"
  refcount: 1
- key: 2  
  string: "A5"
  ...
nextListID: 5  # next available key
```

### Seed-Free Path Now Clear

With tile encoding understood, seed-free table creation requires:
1. Create empty Tile with proper structure
2. Build cellOffsets array (sequential 24-byte offsets)
3. Build cellStorageBuffer with cell_type=0x0305 for text cells
4. Create DataList entries with string values
5. Wire up TableModel → Tile → DataList references

**Estimated effort**: 2-3 hours to implement basic text table creation
