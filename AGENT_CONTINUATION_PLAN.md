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
