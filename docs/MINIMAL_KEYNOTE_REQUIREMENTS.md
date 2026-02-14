# Minimal Keynote Presentation Requirements

## Validated Constraints (as of v6)

### REQUIRED Files (6 total)
```
Index/Document.iwa
Index/DocumentMetadata.iwa
Index/DocumentStylesheet.iwa
Index/Metadata.iwa
Index/Slide-XXXXXX.iwa
Index/TemplateSlide-XXXXXX.iwa   ← At least ONE required
```

### SAFELY REMOVABLE
- `Index/CalculationEngine.iwa` ✓
- `Index/ViewState.iwa` ✓
- `Index/AnnotationAuthorStorage.iwa` ✓
- All but 1 `Index/TemplateSlide-*.iwa` files ✓

### HARD CONSTRAINTS
1. **At least one template slide** - Removing all templates crashes Keynote
2. **Slide must reference template** - `templateSlide: {identifier: 'X'}` required
3. **Theme templates array** - Must contain at least the referenced template

## Size Reduction Achieved
| Variant | Size | Index Files | Status |
|---------|------|-------------|--------|
| Original | 450KB | 25 | ✅ |
| v4 (doc infra) | 448KB | 22 | ✅ |
| v5 (2 templates) | 422KB | 7 | ✅ |
| v6 (1 template) | 420KB | 6 | ✅ MINIMUM |
| v7 (0 templates) | 419KB | 5 | ❌ CRASH |

## Next Investigation Areas
1. Template slide internal content (placeholders, etc.)
2. Theme object references (107 total, 91 potentially unused)
3. Stylesheet pruning (478 archives, only 16 directly used)

## Key Insight
The stylesheet maintains internal maps that transitively connect all 478 style
archives. However, Keynote may only validate styles actually used at render time,
not the full internal graph. Empirical testing required.

## v9 Finding: Template Content Strippable

The template slide FILE must exist and be referenced, but its internal content
(placeholders, shapes, storage archives) can be removed.

### Template Archives in v6 (before stripping)
```
  8  TSD.StandinCaptionArchive  ← REMOVED in v9
  5  TSWP.StorageArchive        ← REMOVED in v9
  4  KN.PlaceholderArchive      ← REMOVED in v9
  1  KN.SlideArchive            ← KEPT (required)
  1  TSWP.ShapeInfoArchive      ← REMOVED in v9
  1  TSD.GuideStorageArchive    ← Status TBD
  1  KN.ClassicStylesheetRecordArchive ← Status TBD
```

### v9 Result
- Removed 18 archives from template
- Size: 420KB → 419KB (~1KB savings)
- **Keynote opens successfully** ✅

### Next Target: Stylesheet
The stylesheet contains 478 archives (~2MB YAML) but only 16 are directly
referenced by content. However, internal maps connect all archives transitively.
Testing whether Keynote validates the full graph or only render-time usage.

## v10-v14 Template Field Testing

Agent tested removing individual template fields from v9:

| Field | Removable? |
|-------|------------|
| `bodyParagraphStyles` / `bodyListStyles` | ❌ No - crashes |
| `userDefinedGuideStorage` | ✅ Yes |
| `classicStylesheetRecord` | ✅ Yes |
| `style` reference | ❌ No - pack fails |

### v13: Best Minimal Template
Removed both guide storage and classicStylesheetRecord from template.
