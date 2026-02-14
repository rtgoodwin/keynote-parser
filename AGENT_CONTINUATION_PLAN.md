# Agent Continuation Plan: Keynote Structure Analysis

## Context
You are continuing research into creating Keynote presentations programmatically.
Previous analysis determined that **from-scratch creation is impractical** due to 
stylesheet complexity, but there may be ways to minimize dependencies.

## Current State

### What Works
- `keynote-parser unpack/pack` works for simple presentations (no charts)
- LZFSE compression support added (bvxn header files)
- Nested protobuf types fixed

### What's Broken
- Complex presentations with charts fail: `KeyError: 10000` in `ChartDrawableArchive`
- This is the NEXT priority after this analysis

### Test Data Available
```
test_data/
├── simple_presentation.key      # 8-slide presentation, works fully
├── simple_unpacked/             # YAML extraction of above
├── complex_with_charts.key      # Fails on chart slides
├── keynote_analysis.db          # DuckDB with object graph
└── analyze_keynote.py           # Script to rebuild DB
```

## Your Mission (TIMEBOXED: 45 minutes)

### Goal
Determine if there's a minimal viable subset of the stylesheet that could enable 
creating simple presentations (single colored rectangle on a slide).

### Approach

#### Phase 1: Understand Style Dependencies (15 min)
```bash
# Query the DuckDB
python3 << 'EOF'
import duckdb
con = duckdb.connect("test_data/keynote_analysis.db")

# Q1: What's the minimum style chain for a simple shape?
# Find a ShapeStyleArchive and trace what it needs

# Q2: Can styles work with a pruned stylesheet?
# Check if stylesheet validation happens at parse or render time

# Q3: What styles are actually USED vs just defined?
# Compare styles referenced by slides vs all styles in stylesheet
EOF
```

#### Phase 2: Attempt Minimal Stylesheet (15 min)
1. Create `test_data/minimal_unpacked/` by copying `simple_unpacked/`
2. Edit `DocumentStylesheet.iwa.yaml` to contain only:
   - The StylesheetArchive header
   - ONE SlideStyleArchive
   - ONE ShapeStyleArchive (or MediaStyleArchive)
3. Update all identifier references to match
4. Try to pack and open in Keynote

#### Phase 3: Alternative - Image-Only Slide (15 min)
If minimal stylesheet fails, try:
1. Create slide with just a background image (no text, no shapes)
2. Images use MediaStyleArchive which might have fewer deps
3. Check if Keynote tolerates missing style references

### Key Queries for DuckDB

```sql
-- Find unused styles (defined but not referenced by content)
SELECT s.archive_id, s.pbtype
FROM objects s
WHERE s.pbtype LIKE '%StyleArchive'
AND s.archive_id NOT IN (
    SELECT DISTINCT to_id FROM refs 
    WHERE from_id NOT IN (SELECT archive_id FROM objects WHERE file LIKE '%Stylesheet%')
);

-- Trace full dependency chain for one shape
WITH RECURSIVE deps AS (
    SELECT '2265882' as id, 0 as depth  -- sample ShapeInfoArchive
    UNION ALL
    SELECT r.to_id, d.depth + 1
    FROM refs r JOIN deps d ON r.from_id = d.id
    WHERE d.depth < 5
)
SELECT DISTINCT d.id, o.pbtype, d.depth
FROM deps d LEFT JOIN objects o ON d.id = o.archive_id
ORDER BY d.depth;

-- What percentage of stylesheet is actually used?
SELECT 
    (SELECT COUNT(DISTINCT to_id) FROM refs WHERE to_id IN 
        (SELECT archive_id FROM objects WHERE file LIKE '%Stylesheet%')) as used,
    (SELECT COUNT(*) FROM objects WHERE file LIKE '%Stylesheet%') as total;
```

### Success Criteria
- **Best case**: Working minimal presentation with <100KB stylesheet
- **Acceptable**: Clear documentation of minimum required styles
- **Minimum**: Updated understanding of why it's truly impossible

### Beads Issue
Update `keynote-parser-1p4` if you reopen it, or create new issue for findings.

## After This: Chart Fix

Once this analysis is complete (success or documented failure), move to:

```bash
bd show keynote-parser-bqu  # Validation issue with chart details
```

The chart error is:
```
KeyError: 10000 in diff_field_path for TSCHArchives_pb2.ChartDrawableArchive
```

This likely means:
1. Field 10000 is an extension not in our proto definitions
2. Or it's a new field in Keynote 14.5 charts
3. Check `keynote_parser/versions/v14_5/generated/TSCHArchives_pb2.py`

## Commands Reference

```bash
# Unpack a presentation
keynote-parser unpack test_data/simple_presentation.key -o ./test_output

# Pack YAML back to .key
keynote-parser pack ./test_output -o ./repacked.key

# View specific file
keynote-parser cat test_data/simple_presentation.key Index/Document.iwa

# List contents
keynote-parser ls test_data/simple_presentation.key

# Check beads
bd ready
bd show <issue-id>
```

## Files to Study

1. `test_data/simple_unpacked/Index/Document.iwa.yaml` - Root document structure
2. `test_data/simple_unpacked/Index/DocumentStylesheet.iwa.yaml` - THE BIG ONE (2.7MB)
3. `keynote_parser/codec.py` - Where parsing/serialization happens
4. `keynote_parser/versions/v14_5/mapping.py` - Type ID to class mapping

## Notes from Previous Analysis

- 1434 objects, 7526 references in simple presentation
- Stylesheet has 1897 outgoing refs, 829 incoming refs
- Style inheritance: 171 parent-child relationships
- All *StyleArchive types have `super.stylesheet` reference to main stylesheet
- Only exceptions: TableStyleNetworkArchive, TableStylePresetArchive, ChartStylePreset

## 2026-02-13 Session Delta

- Baseline `test_data/simple_unpacked` roundtrip still opens without `TSPersistence Code=7`.
- Minimal variants continue to fail with stable runtime signature:
  - `Object [...] was not unarchived`
  - `MissingObject (NSCocoaErrorDomain code=259)`
  - `Import document error ... TSPersistence Code=7`
- Stable first-failure object set:
  - `1983781`, `1983780`, `1996665`, `1984186`, `1983799`, `1983737`, `1984084`, `1984323`, `2028377`, `2031795`
- Restoring full `DocumentStylesheet.iwa.yaml` alone does not clear failure.
- Adding back `Index/Tables/*` and `Index/TemplateSlide*` also does not clear failure.
- Restoring full source `KN.ThemeArchive` without all referenced support objects introduces additional missing-object failures (template, chart, live video, table network).

### Practical takeaway
- Current boundary is not just style-count pruning.
- Treat `Document.iwa` / `KN.ThemeArchive` pruning as a first-class dependency problem.
- Keep theme semantics close to source and reduce in smaller deltas after a known-good reduced-slide baseline.

### Small Known-Good Baseline
- Unpacked `tests/data/simple-oneslide.key` to `/private/tmp/simple_oneslide_unpacked_1771075933`.
- Validator result: `dangling archive refs = 0` (data refs expected).
- `KN.ThemeArchive` in this baseline has `70` header `objectReferences`.
- This supports the “theme is effectively atomic” working model for runtime validity.

### Native Minimal Captures (2026-02-14)
User-provided files:
- `SINGLE_SLIDE_BLANK.key`
- `SINGLE_SLIDE_PLACEHOLDERS.key`
- `TITLE_ONLY_SINGLE_SLIDE.key`

Unpacked metrics:
- `SINGLE_SLIDE_BLANK`:
  - `total_archives=926`
  - `stylesheet_archives=478`
  - `theme_header_object_refs=107`
  - `slide_files=1`, `template_slide_files=17`
  - Slide payload has `ownedDrawables=0` (cleanest)
- `SINGLE_SLIDE_PLACEHOLDERS`:
  - `total_archives=930`
  - same theme/stylesheet/template scale as blank
  - Slide payload has `ownedDrawables=3`
- `TITLE_ONLY_SINGLE_SLIDE`:
  - `total_archives=930`
  - same theme/stylesheet/template scale as placeholders
  - Slide payload has `ownedDrawables=3`
  - contains explicit text payload `"Title"`

Validation:
- All three unpacked trees report `dangling archive refs = 0` with current validator.

Roundtrip behavior:
- Repacked roundtrip files did not show the prior `MissingObject`/`Code=7` signature during spot log checks.

Practical next baseline:
- Use `SINGLE_SLIDE_BLANK.key` as the new pruning baseline (least slide-local complexity while preserving valid theme graph).

### Native Baseline Prune Stream (from `SINGLE_SLIDE_BLANK`)

All variants below retained:
- full theme/style graph
- `dangling archive refs = 0`
- no observed `MissingObject` / `Code=7` import signature in spot log checks

Variants:
- `v1` `/private/tmp/SINGLE_SLIDE_BLANK_v1_docref_prune`
  - Removed `KN.DocumentArchive.super.calculationEngine` and `viewState` refs from `Index/Document.iwa.yaml`
- `v2` `/private/tmp/SINGLE_SLIDE_BLANK_v2_drop_calc_view_files`
  - From `v1`, removed files:
    - `Index/CalculationEngine.iwa.yaml`
    - `Index/ViewState.iwa.yaml`
  - Archive count dropped to `912`
- `v3` `/private/tmp/SINGLE_SLIDE_BLANK_v3_drop_annotation`
  - From `v2`, removed `annotationAuthorStorage` ref from `Index/Document.iwa.yaml`
  - Removed file:
    - `Index/AnnotationAuthorStorage.iwa.yaml`
  - Archive count dropped to `911`
- `v4` `/private/tmp/SINGLE_SLIDE_BLANK_v4_drop_doc_aux`
  - From `v3`, removed `customFormatList` + `functionBrowserState` refs from `KN.DocumentArchive`
  - Removed corresponding archives (`4061720`, `4061721`) from `Index/Document.iwa.yaml`

## 2026-02-14 Table Track Delta (`keynote-parser-vfn`)

### Implemented

- New tooling:
  - `tools/add_table.py`
  - `tools/inspect_table.py`
  - `docs/TABLE_REVERSE_ENGINEERING_PLAYBOOK.md`

### `add_table.py` current capabilities

- Starter-table based workflow (requires existing `TST.TableInfoArchive`).
- Creates new table drawable by default (`--in-place` to edit seed directly).
- Handles:
  - geometry (`--x --y --width --height`)
  - dimensions (`--rows --cols --header-rows --header-cols`)
  - cell text (`--text-matrix`)
  - per-cell fill attempts (`--fill-matrix`, style-ref limited)
  - region styling:
    - `--header-fill`
    - `--body-fill`
  - border styling:
    - `--border-color`
    - `--border-width`

### Key findings

- Table text is practical to edit via:
  - `baseDataStore.richTextTable` (`Index/Tables/DataList-...`)
  - `baseDataStore.stringTable`
- Header sizes are controlled by:
  - `TST.HeaderStorageBucket.headers[].size`
- Border visuals are controlled via:
  - `TST.StrokeSidecarArchive` + `TST.StrokeLayerArchive.strokeRuns`
- Core blocker for starter-free creation remains:
  - `TST.Tile.rowInfos[].cellStorageBuffer` / `cellOffsets` encoding

### Validation status

- `add_table.py` + style flags pass local `unpack -> modify -> pack -> unpack` cycles.
- On `/tmp/ops_table`:
  - model dimensions updated correctly
  - first rich text cells updated
  - header/body style fills and stroke runs updated as expected

### Known limitations

- New duplicated table currently shares model graph with seed table unless deeper cloning is implemented.
- Fill updates are style-ref based and may impact multiple cells sharing the same `TST.CellStyleArchive`.
  - Archive count dropped to `909`

Current best working reduced baseline:
- `/private/tmp/SINGLE_SLIDE_BLANK_v4_drop_doc_aux.key`

### 2026-02-14 Template Prune Boundary Update

Strict runtime pass rule now used:
1. Keynote process remains running
2. AppleScript doc list contains target file
3. No new Keynote crash report (`~/Library/Logs/DiagnosticReports/Keynote-*.ips`)

Key findings:
- `v7` no-templates: crash/fail
- `v8` removed slide `templateSlide`: fail
- Therefore both are required:
  - at least one theme template
  - explicit `Slide.templateSlide` linkage

Template subtree pruning from `v6`:
- `v9_template_stripped`: PASS after removing 18 template-local archives
- `v10_drop_body_styles`: FAIL with crash
  - `NSInvalidArgumentException`: attempt to insert nil object in NSArray
  - body styles cannot be fully removed
- `v11_drop_guide`: PASS
- `v12_drop_classic`: PASS
- `v13_drop_guide_classic`: PASS
- `v15_body_arrays_single`: PASS (trimmed body style arrays to 1 each)
- `v22_body_single_drop_layer`: PASS

Current best known working artifact:
- `/private/tmp/SINGLE_SLIDE_BLANK_v22_body_single_drop_layer.key`
- `/private/tmp/SINGLE_SLIDE_BLANK_v22_body_single_drop_layer` (unpacked)
- Archive count reduced to `533` from native blank `926`

### 2026-02-14 Add-Text Metadata Isolation (UUIDs vs externalReferences)

Context:
- Added new slide-local text archives in `Slide-4061487.iwa.yaml` (`4061977`-`4061980`).
- Pack succeeded, but Keynote crashed on open.
- Investigated `Index/Metadata.iwa.yaml`, slide component `identifier: 4061487` (`locator: Slide-4061487`).

Observed pattern from native `title_only` vs minimal `v22`:
- `title_only` adds two slide component external refs not present in `v22`:
  - `(componentIdentifier=4061725, objectIdentifier=4060468)`
  - `(componentIdentifier=4061725, objectIdentifier=4061073)`
- `title_only` also has extra `objectUuidMapEntries` under the slide component:
  - `4061494`, `4061496`, `4061497`, `4061499`

Isolation matrix (from `/tmp/v13_add_text`):
- `uuidonly` (added UUID map entries for `4061977`-`4061980`, no new external refs): **FAIL**
- `extonly` (added external refs, no UUID map additions): **PASS**
- `both` (external refs + UUID map additions): **PASS**

Ref-specific matrix:
- `ext_1073` only: **PASS**
- `ext_0468` only: **FAIL**
- `ext_1022` only: **FAIL**
- `ext_1073_0468`: **PASS**
- `ext_1073_1022`: **PASS**

Conclusion:
- For open-time stability, **externalReferences are the critical requirement**.
- In this case, registering the text shape style dependency (`4061073`) in the slide component external refs is the key fix.
- `objectUuidMapEntries` appear **not required for initial open**, but still likely important for long-term Keynote bookkeeping/collab/save behavior.

## 2026-02-14 Rust Parser/Packer Delta (`keynote-parser-ium`)

- Runtime parser path consolidated:
  - `rust_poc/keynote_tool/src/main.rs` inspect stats now use `rust_poc/keynote_tool/src/iwa.rs` (`decompress_iwa` + `parse_archives`).
  - Removed duplicate local `ArchiveInfo/MessageInfo` decoding path from `main.rs`.
- Added `count_snappy_chunks` helper so `pkg inspect` keeps chunk-level stats while using the native archive parser.
- Parser framing fix in `src/iwa.rs` validated on real slide IWA:
  - archive framing is `varint(ArchiveInfo length) + ArchiveInfo + object payload`.
- Local validation completed:
  - `cd rust_poc/keynote_tool && cargo test` => 10/10 passing.
  - `cargo run -- pkg inspect ../../SINGLE_SLIDE_BLANK.key` => totals stable (`files=25 chunks=29 archives=926 messages=932`).
  - `pkg unpack -> pkg pack -> pkg inspect` smoke on temp dir preserved identical totals.

### Immediate next Rust work

- Extend deck DSL `deck apply` beyond shapes (text, image parity).
- Add non-shell-out pack/unpack path for deck apply/export (reduce Python dependency).
- Introduce binary-level regression fixtures for `pkg inspect` to lock parser behavior.
