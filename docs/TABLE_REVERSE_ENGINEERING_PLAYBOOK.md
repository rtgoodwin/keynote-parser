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
