# External Research Summary: iWork/Keynote File Format

This document summarizes public reverse-engineering knowledge about Keynote/iWork formats,
cross-referenced with our empirical discoveries.

## Container Structure

### iWork '13 (2013-era): Package + Index.zip
- `Data/` — media assets
- `Index.zip` — serialized object graph (.iwa components)
- `Metadata/` — plists + identifiers
- `preview*.jpg` — thumbnails

### iWork 2014+ : Flat ZIP
- `Index/` entries directly in zip
- Same logical internals

**Our finding:** keynote-parser handles both. Keynote 14.5 uses the flat structure.

## .iwa Format

`.iwa` = Snappy framing + protobuf stream of objects

Each object has:
- Length varint prefix
- ArchiveInfo message with type ID and payload

**Our addition:** Newer files use LZFSE compression (`bvxn` header) instead of Snappy.

## Style System (TSS)

### Two Levels of Inheritance

1. **Style → parent style** (within a stylesheet)
2. **Stylesheet → parent stylesheet** (theme/base inheritance)

### TSS.StyleArchive (style node)
- `style_identifier` (string)
- `parent` reference (another style)
- `stylesheet` reference (owner)

### TSS.StylesheetArchive (container)
- `styles` (list of style refs)
- `identifier_to_style_map`
- `parent_stylesheet` (theme inheritance)
- `parent_to_children` (explicit mapping)

**Our finding:** DocumentStylesheet has 478 interconnected styles. 
All reachable via inheritance - pruning breaks the graph.

## Keynote-Specific (KN)

### KN.SlideArchive fields
- `bodyParagraphStyles` (repeated refs)
- `bodyListStyles` (repeated refs)
- `style` (required - points to SlideStyleArchive)
- Placeholder indices for title/body

### Document Hierarchy
```
KN.DocumentArchive
  └─ KN.ShowArchive
       ├─ theme (KN.ThemeArchive)
       ├─ stylesheet (TSS.StylesheetArchive)
       └─ slideTree (SlideNodeArchive → SlideArchive)
```

## Minimum Structure (Community vs Our Findings)

| Component | Community Says | Our Testing |
|-----------|----------------|-------------|
| Document.iwa | Required | ✅ Required |
| DocumentStylesheet.iwa | Required | ✅ Required (478 styles) |
| Metadata.iwa | Required | ✅ Required + externalRefs critical |
| CalculationEngine.iwa | "Commonly present" | ❌ NOT required |
| MasterSlide/TemplateSlide | Present | ✅ At least 1 required |
| ThemeStylesheet.iwa | Listed | Embedded in DocumentStylesheet |

## Gotchas (Confirmed)

1. **Index.zip special format** - Standard zip tools may break it
   - Solution: Use keynote-parser which handles this correctly

2. **Type-id registries vary by version** - Must regenerate schemas
   - Solution: Our 14.5 mapping via dumper/run.py

## Text Style Resolution

`bodyListStyles` references resolve to:
- `TSWP.ListStyleArchive`
- `TSWP.ParagraphStyleArchive`
- `TSWP.CharacterStyleArchive`

**Our finding:** Text boxes need `tableParaStyle` and `tableListStyle` entries
pointing to valid style archives, registered in Metadata's `externalReferences`.

## Key Insight

> "Minimum style tree" questions come down to:
> - Do slide's style refs resolve to valid TSS.StyleArchive nodes?
> - Does stylesheet provide required defaults/identifier maps/parent links?
> - Do paragraph/list style refs have sensible parent chains?

This explains why we can't prune the stylesheet - breaking any link in the
inheritance chain invalidates dependent styles.

## References

- iWorkFileFormat documentation
- keynote-parser (obreschkow/keynote-parser)
- apple-iwork-protos (extracted .proto schemas)
- Andrew Sampson's 2025 binary descriptor extraction
- SheetJS iwa-inspector type mappings
