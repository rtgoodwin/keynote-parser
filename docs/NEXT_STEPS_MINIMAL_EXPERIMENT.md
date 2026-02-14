# Next Steps: Minimal Stylesheet Experiment

## Context
Previous analysis (`docs/style_dependency_breakdown.md`) found that:
- Full stylesheet has 670 style objects
- **Minimal slide needs only 16 styles** (no-root-fanout closure)
- **Drawable-only needs only 7 styles** for basic shapes

## Your Mission: Execute the Pruning Experiment

### Goal
Create a minimal .key file that Keynote can open, with a pruned stylesheet.

### The 7 Required Style Objects (Drawable Closure)
```
1983249  KN.SlideStyleArchive
4212     TSS.StylesheetArchive (root - must keep but prune contents)
1984294  TSWP.ListStyleArchive
1984399  TSWP.ListStyleArchive  
1983415  TSWP.ParagraphStyleArchive
1983933  TSWP.ShapeStyleArchive
1984065  TSWP.ShapeStyleArchive
```

### Step-by-Step Process

#### Step 1: Create Working Copy
```bash
cd ~/keynote-parser
cp -r test_data/simple_unpacked /tmp/minimal_experiment
cd /tmp/minimal_experiment
```

#### Step 2: Prune Slides (Keep Only Slide-2337665)
Edit `Index/Document.iwa.yaml`:
- In ShowArchive.slideTree.slides, keep only `identifier: '2337709'` (SlideNode for 2337665)
- Remove other slide identifiers

Delete other slide files:
```bash
rm Index/Slide-2265725.iwa.yaml Index/Slide-2272367.iwa.yaml Index/Slide-2280540.iwa.yaml
rm Index/Slide-2284667.iwa.yaml Index/Slide-2313428.iwa.yaml Index/Slide-2331633.iwa.yaml
rm Index/Slide.iwa.yaml  # Keep only Slide-2337665.iwa.yaml
```

#### Step 3: Remove Template Slides
```bash
rm Index/TemplateSlide*.iwa.yaml
```
Update Document.iwa.yaml to remove templateSlide references.

#### Step 4: Prune Stylesheet (THE KEY STEP)
Edit `Index/DocumentStylesheet.iwa.yaml`:

1. Find the header section and update `objectReferences` to only include the 7 required IDs
2. Delete all archive blocks EXCEPT those with identifiers in the minimal set
3. Update `identifierToStyleMap` to only reference kept styles
4. Update `styles` array to only reference kept styles
5. Update `parentToChildrenStyleMap` for kept hierarchy

**Use this Python helper:**
```python
import yaml

KEEP_IDS = {'4212', '1983249', '1984294', '1984399', '1983415', '1983933', '1984065'}

with open('Index/DocumentStylesheet.iwa.yaml') as f:
    data = yaml.safe_load(f)

# Filter archives to only kept IDs
for chunk in data['chunks']:
    chunk['archives'] = [
        arch for arch in chunk['archives']
        if arch['header'].get('identifier') in KEEP_IDS
    ]

# TODO: Also filter the stylesheet root's internal references

with open('Index/DocumentStylesheet.iwa.yaml', 'w') as f:
    yaml.dump(data, f, default_flow_style=False, allow_unicode=True)
```

#### Step 5: Update Metadata
Edit `Index/Metadata.iwa.yaml`:
- Remove component entries for deleted files

#### Step 6: Pack and Test
```bash
keynote-parser pack /tmp/minimal_experiment -o /tmp/minimal_test.key
open /tmp/minimal_test.key  # Test in Keynote
```

### Success Criteria
- [ ] `keynote-parser pack` succeeds
- [ ] Keynote opens the file without errors
- [ ] Slide displays (even if imperfectly)

### Fallback: If Keynote Rejects
1. Check Console.app for Keynote error messages
2. Try keeping more styles (the 16-style closure instead of 7)
3. Document which validation failed

### Expected Outcome
Either:
- **Success**: Minimal stylesheet works → Document the recipe
- **Failure with clear error**: Document what Keynote validates at runtime

### Files to Modify
1. `Index/Document.iwa.yaml` - Remove slide/template references
2. `Index/DocumentStylesheet.iwa.yaml` - Prune to 7 styles
3. `Index/Metadata.iwa.yaml` - Update component list
4. Delete unused `Index/Slide-*.iwa.yaml` and `Index/TemplateSlide-*.iwa.yaml`

### Reference
See `docs/style_dependency_breakdown.md` for the full analysis including:
- Drawable Internal Dependency Edges (shows which styles reference which)
- Ingress Sources (shows what content types need which styles)

## 2026-02-13 Runtime Findings (Important)

### What was validated
- `test_data/simple_unpacked` roundtrip (`pack` -> `open`) does **not** emit `TSPersistence Code=7` in current tests.
- Multiple minimal variants (`v18+`) still fail with:
  - `Object [...] was not unarchived`
  - `Could not read document object ... code=259 ... [MissingObject]`
  - `Import document error ... TSPersistence Code=7`

### Key observation
- Failure persists even when `DocumentStylesheet.iwa.yaml` is restored to full source content.
- Adding back `Index/Tables/*` and `Index/TemplateSlide*` did not remove the same `MissingObject` signature.
- This indicates the current hard boundary is **not just stylesheet count**; `Document.iwa` / `KN.ThemeArchive` pruning is also breaking runtime object materialization.

### Concrete failing object set (stable signal)
- `TSDShapeStyle-1983781`
- `TSDShapeStyle-1983780`
- `TSDShapeStyle-1996665`
- `TSDMediaStyle-1984186`
- `TSDMediaStyle-1983799`
- `TSDShapeStyle-1983737`
- `TSWPCharacterStyle-1984084`
- `TSWPParagraphStyle-1984323`
- `TSWPDropCapStyle-2028377`
- `TSWPParagraphStyle-2031795`

### Updated next step
1. Keep `KN.ThemeArchive` semantics unchanged from source as long as possible.
2. Isolate minimal slide/file pruning first (with full theme+stylesheet), then prune theme/style in smaller deltas.
3. Continue using runtime log signature above as the pass/fail gate (not just dangling-ref checks).

## New Native Baseline (2026-02-14)

Use `SINGLE_SLIDE_BLANK.key` as the primary baseline for next pruning attempts.

Why:
- Single real slide
- No owned drawables on the slide
- Valid unpacked graph with `dangling archive refs = 0`
- Smaller than placeholder/title variants while preserving a Keynote-native valid theme graph

### Working Reduced Baseline
Built and validated:
- `/private/tmp/SINGLE_SLIDE_BLANK_v4_drop_doc_aux.key`

What has already been removed safely:
- `calculationEngine` reference + `Index/CalculationEngine.iwa.yaml`
- `viewState` reference + `Index/ViewState.iwa.yaml`
- `annotationAuthorStorage` reference + `Index/AnnotationAuthorStorage.iwa.yaml`
- `customFormatList` and `functionBrowserState` document-level refs/archives

This is the current launch point for deeper theme/template/style pruning.

## Native Template/Theme Pruning Results (2026-02-14)

### Open Validation Rule (strict)
Treat a variant as **PASS** only if all are true:
1. `Keynote` process stays running after open.
2. AppleScript document list contains the exact target `.key` file.
3. No new `~/Library/Logs/DiagnosticReports/Keynote-*.ips` crash file is created.

### Hard Invariants Confirmed
- `v7_notemplates` (`/private/tmp/SINGLE_SLIDE_BLANK_v7_notemplates.key`) => **FAIL**
  - Keynote aborts/crashes when all templates are removed.
- `v8_theme_template_only` (kept theme template but removed `Slide.templateSlide`) => **FAIL**
  - Slide-level `templateSlide` linkage is required.

### Template Subgraph Pruning (from stable `v6`)
- `v9_template_stripped` => **PASS**
  - Removed 18 archives from `TemplateSlide-4061050.iwa.yaml` (placeholder/shape/storage subtree).
  - Kept `KN.SlideArchive` template root + required core fields.
- `v10_drop_body_styles` => **FAIL (crash)**
  - Crash report shows `NSInvalidArgumentException`:
    - `*** -[__NSPlaceholderArray initWithObjects:count:]: attempt to insert nil object from objects[0]`
  - Interpretation: body style arrays cannot be removed completely.
- `v11_drop_guide` => **PASS**
  - `userDefinedGuideStorage` removable.
- `v12_drop_classic` => **PASS**
  - `classicStylesheetRecord` removable.
- `v13_drop_guide_classic` => **PASS**
  - Both above removals together are safe.
- `v15_body_arrays_single` => **PASS**
  - `bodyParagraphStyles` and `bodyListStyles` can be trimmed to one entry each.
- `v22_body_single_drop_layer` => **PASS**
  - Also safe to remove `slideObjectsLayerWithTemplate` after body arrays are trimmed.

### Current Best Artifact
- `/private/tmp/SINGLE_SLIDE_BLANK_v22_body_single_drop_layer.key`
- Unpacked tree: `Defined archive IDs: 533` (down from native blank `926`)
- Validator: `dangling archive refs = 0`
- Runtime: opens in Keynote with strict pass rule above.
