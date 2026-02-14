# Theme/Stylesheet Hierarchy (Minimal v22)

Source analyzed:
- `/private/tmp/SINGLE_SLIDE_BLANK_v22_body_single_drop_layer`

## Top-Level Graph

```text
KN.ShowArchive (4061722)
  ├─ theme -> KN.ThemeArchive (4060451)
  └─ stylesheet -> TSS.StylesheetArchive (4061725)

KN.ThemeArchive (4060451)
  └─ super.documentStylesheet -> TSS.StylesheetArchive (4061725)
```

Key evidence:
- `ShowArchive` links both theme and stylesheet: `Index/Document.iwa.yaml:301`, `Index/Document.iwa.yaml:303`
- `ThemeArchive` links to document stylesheet: `Index/Document.iwa.yaml:1161`

## 1) `parent_stylesheet` / stylesheet inheritance

External research mentions `Stylesheet -> parent_stylesheet` inheritance. In this v22 file, there is no explicit stylesheet-to-stylesheet parent field:
- No `parentStylesheet` or `parent_stylesheet` key found in `Index/*.yaml`.
- Only one `TSS.StylesheetArchive` exists: `4061725`.

So in this package, inheritance is represented as:
- Theme-to-stylesheet binding (`ThemeArchive.super.documentStylesheet`)
- Style-to-style parent variation chains (inside individual style archives), not stylesheet-to-stylesheet chaining.

## 2) `identifierToStyleMap` structure

`TSS.StylesheetArchive` is at `Index/DocumentStylesheet.iwa.yaml:550` with:
- `identifierToStyleMap` (named aliases): starts at `Index/DocumentStylesheet.iwa.yaml:552`
- `parentToChildrenStyleMap`: `Index/DocumentStylesheet.iwa.yaml:1862`
- `styles` (full style ID set): `Index/DocumentStylesheet.iwa.yaml:1885`
- category maps:
  - `stylesFor100`: `Index/DocumentStylesheet.iwa.yaml:2363`
  - `stylesFor101`: `Index/DocumentStylesheet.iwa.yaml:2394`
  - `stylesFor121`: `Index/DocumentStylesheet.iwa.yaml:2405`

Observed counts (v22):
- `identifierToStyleMap`: 436 entries
- `styles`: 477 entries
- `parentToChildrenStyleMap`: 4 parent nodes, 10 parent->child edges
- `stylesFor100/101/121`: 7 / 2 / 18 entries

Interpretation:
- `styles` is the complete style pool.
- `identifierToStyleMap` is the named lookup layer used by feature/style keys.
- `stylesFor*` are typed sub-registries for special domains (drop caps, caption paragraphs, motion backgrounds).

## 3) How theme provides base styles

`KN.ThemeArchive` carries preset references that point into stylesheet-owned style IDs:
- Caption presets: `4061021`, `4061022` (`Index/Document.iwa.yaml:494`)
- Motion background presets: `4061031`..`4061048` (`Index/Document.iwa.yaml:473`)
- Chart/table/text preset families under theme extensions (`Index/Document.iwa.yaml:492`)

Many of these are not in the top-level `identifierToStyleMap`, but are in:
- `stylesFor*` blocks, or
- direct theme preset lists.

This means theme base styles are provided through preset collections + stylesheet IDs, not only through the top alias map.

## 4) Style variation inheritance (parent->child)

Two places encode style inheritance:

1. Global parent-child index in stylesheet:
- `parent 4060501 -> children [4061073, 4061105]`
- `parent 4060507 -> children [4061053, 4061058, 4061063, 4061066, 4061168, 4061403]`
- `parent 4060479 -> child [4061068]`
- `parent 4060459 -> child [4061067]`
  (all at `Index/DocumentStylesheet.iwa.yaml:1862`)

2. Local `parent` pointers in style archives, each also bound to stylesheet `4061725`:
- `4061073` parent `4060501`, stylesheet `4061725` (`Index/DocumentStylesheet.iwa.yaml:83624`)
- `4061068` parent `4060479`, stylesheet `4061725` (`Index/DocumentStylesheet.iwa.yaml:83749`)
- `4061067` parent `4060459`, stylesheet `4061725` (`Index/DocumentStylesheet.iwa.yaml:83779`)

Template usage confirms style consumption from this stylesheet:
- Template slide references `4061052` (slide style), `4060466` (paragraph), `4060459` (list): `Index/TemplateSlide-4061050.iwa.yaml:7`

## Practical takeaway

- In this minimal v22 artifact, hierarchy is **theme + single stylesheet + style variation chains**.
- There is no explicit `parent_stylesheet` edge to prune; the critical boundaries are:
  - `ShowArchive.theme` and `ShowArchive.stylesheet`
  - `ThemeArchive.super.documentStylesheet`
  - intra-stylesheet parent/child style references and theme preset references.

## 5) bodyListStyles / bodyParagraphStyles Structure (External Analysis)

Third-party analysis of `TITLE_ONLY_SINGLE_SLIDE.key` revealed:

### Key Finding: Repeated Arrays Point to Same Root

```
TemplateSlide-4061050.iwa:
  bodyListStyles[0..4]      → ALL point to 4060459
  bodyParagraphStyles[0..4] → ALL point to 4060466
```

The per-level arrays don't contain different style objects per level.
Instead, **all levels reference the same root style map**.

### Root Style Maps Contain Identifier Dictionaries

Object `4060459` (list styles root) contains mappings like:
- `text-1-liststyle-Bullet` → style reference
- `text-1-liststyle-Numbered` → style reference  
- `text-2-liststyle-Image` → style reference

Level differentiation happens **inside** the style tree via these identifiers,
not by changing which root object the array points to.

### Implication for Tools

Our `add_text_box.py` works because we only need to reference ONE paragraph style
and ONE list style. The level-specific rendering is handled internally by Keynote
via the identifier lookup in the root style maps.
