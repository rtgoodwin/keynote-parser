# Style Dependency Breakdown

## Summary
- Total objects in DB: 1435
- Stylesheet objects: 670 (669 *StyleArchive)
- Stylesheet root archive: `4212`
- Direct stylesheet targets from non-stylesheet content: 372
- Direct *StyleArchive targets from non-stylesheet content: 371

Interpretation: direct references hit only part of the stylesheet, but transitive traversal from any style via `super.super.stylesheet` reaches the root and then fans out to all stylesheet objects.

## Ingress Sources (Top 12 by edge count)
| Source pbtype | Edges to stylesheet | Source archives | Unique stylesheet targets |
| --- | --- | --- | --- |
| TSWP.StorageArchive | 870 | 157 | 90 |
| KN.ClassicStylesheetRecordArchive | 429 | 9 | 47 |
| KN.ThemeArchive | 189 | 1 | 95 |
| TSCH.ChartStylePreset | 188 | 1 | 94 |
| TSWP.ShapeInfoArchive | 174 | 87 | 10 |
| KN.SlideArchive | 172 | 17 | 40 |
| TST.TableStyleNetworkArchive | 170 | 1 | 29 |
| KN.PlaceholderArchive | 120 | 60 | 11 |
| TST.TableModelArchive | 55 | 1 | 21 |
| TSD.ImageArchive | 6 | 3 | 2 |
| TSA.CaptionInfoArchive | 4 | 2 | 2 |
| TST.TableDataList | 4 | 1 | 2 |

## Document Anchors (Top 12 in `Index/Document.iwa.yaml`)
| from_id | pbtype | unique stylesheet targets | edges |
| --- | --- | --- | --- |
| 1984053 | KN.ThemeArchive | 95 | 189 |
| 2261602 | TSCH.ChartStylePreset | 94 | 188 |
| 2339371 | TST.TableStyleNetworkArchive | 29 | 170 |
| 4210 | KN.ShowArchive | 1 | 2 |

## Slide Closures
| Slide file | Direct seeds | Closure (full) | Closure (no root fanout) | Drawable seeds | Drawable closure (no root fanout) |
| --- | --- | --- | --- | --- | --- |
| Index/Slide-2265725.iwa.yaml | 16 | 670 | 21 | 3 | 9 |
| Index/Slide-2272367.iwa.yaml | 25 | 670 | 33 | 3 | 11 |
| Index/Slide-2280540.iwa.yaml | 15 | 670 | 21 | 3 | 9 |
| Index/Slide-2284667.iwa.yaml | 30 | 670 | 42 | 6 | 19 |
| Index/Slide-2313428.iwa.yaml | 29 | 670 | 41 | 6 | 19 |
| Index/Slide-2331633.iwa.yaml | 30 | 670 | 42 | 6 | 19 |
| Index/Slide-2337665.iwa.yaml | 12 | 670 | 16 | 2 | 7 |

## Template Slide Closures
| Template slide file | Direct seeds | Closure (full) | Closure (no root fanout) | Drawable seeds | Drawable closure (no root fanout) |
| --- | --- | --- | --- | --- | --- |
| Index/TemplateSlide-1983122-2.iwa.yaml | 42 | 670 | 58 | 8 | 19 |
| Index/TemplateSlide-1983123-2.iwa.yaml | 35 | 670 | 45 | 5 | 10 |
| Index/TemplateSlide-1983125-2.iwa.yaml | 43 | 670 | 52 | 11 | 19 |
| Index/TemplateSlide-1983126-2.iwa.yaml | 46 | 670 | 55 | 12 | 19 |
| Index/TemplateSlide-1983127-2.iwa.yaml | 35 | 670 | 45 | 5 | 12 |
| Index/TemplateSlide-1983128-2.iwa.yaml | 45 | 670 | 54 | 9 | 16 |
| Index/TemplateSlide-1983129-2.iwa.yaml | 43 | 670 | 52 | 8 | 14 |
| Index/TemplateSlide-1983130-2.iwa.yaml | 46 | 670 | 54 | 12 | 18 |

## Minimal Candidate from Existing Slides
- Candidate slide: `Index/Slide-2337665.iwa.yaml`
- Direct stylesheet seeds: 12
- Full closure size: 670
- No-root-fanout closure size: 16

### Candidate Closure by Type
| pbtype | count |
| --- | --- |
| TSWP.ParagraphStyleArchive | 6 |
| TSWP.ListStyleArchive | 5 |
| TSWP.ShapeStyleArchive | 3 |
| KN.SlideStyleArchive | 1 |
| TSS.StylesheetArchive | 1 |

### Candidate Closure IDs
| archive_id | pbtype |
| --- | --- |
| 1983249 | KN.SlideStyleArchive |
| 4212 | TSS.StylesheetArchive |
| 1983254 | TSWP.ListStyleArchive |
| 1983641 | TSWP.ListStyleArchive |
| 1984025 | TSWP.ListStyleArchive |
| 1984294 | TSWP.ListStyleArchive |
| 1984399 | TSWP.ListStyleArchive |
| 1983403 | TSWP.ParagraphStyleArchive |
| 1983415 | TSWP.ParagraphStyleArchive |
| 1983745 | TSWP.ParagraphStyleArchive |
| 1983991 | TSWP.ParagraphStyleArchive |
| 1984398 | TSWP.ParagraphStyleArchive |
| 2031839 | TSWP.ParagraphStyleArchive |
| 1983692 | TSWP.ShapeStyleArchive |
| 1983933 | TSWP.ShapeStyleArchive |
| 1984065 | TSWP.ShapeStyleArchive |

## Drawable-Only Candidate (Rectangle-Oriented)
- Candidate slide: `Index/Slide-2337665.iwa.yaml`
- Drawable seeds: 2
- Drawable no-root-fanout closure: 7

### Drawable Closure IDs
| archive_id | pbtype |
| --- | --- |
| 1983249 | KN.SlideStyleArchive |
| 4212 | TSS.StylesheetArchive |
| 1984294 | TSWP.ListStyleArchive |
| 1984399 | TSWP.ListStyleArchive |
| 1983415 | TSWP.ParagraphStyleArchive |
| 1983933 | TSWP.ShapeStyleArchive |
| 1984065 | TSWP.ShapeStyleArchive |

### Drawable Internal Dependency Edges
| from_id | from_type | field_path | to_id | to_type |
| --- | --- | --- | --- | --- |
| 1983415 | TSWP.ParagraphStyleArchive | paraProperties.listStyle | 1984294 | TSWP.ListStyleArchive |
| 1983933 | TSWP.ShapeStyleArchive | super.super.parent | 1984065 | TSWP.ShapeStyleArchive |
| 1984065 | TSWP.ShapeStyleArchive | shapeProperties.paragraphStyle | 1983415 | TSWP.ParagraphStyleArchive |
| 1984294 | TSWP.ListStyleArchive | super.parent | 1984399 | TSWP.ListStyleArchive |
| 4212 | TSS.StylesheetArchive | identifierToStyleMap[151].style | 1983249 | KN.SlideStyleArchive |
| 4212 | TSS.StylesheetArchive | identifierToStyleMap[468].style | 1984399 | TSWP.ListStyleArchive |
| 4212 | TSS.StylesheetArchive | identifierToStyleMap[471].style | 1983415 | TSWP.ParagraphStyleArchive |
| 4212 | TSS.StylesheetArchive | parentToChildrenStyleMap[21].children[2] | 1983933 | TSWP.ShapeStyleArchive |
| 4212 | TSS.StylesheetArchive | parentToChildrenStyleMap[21].parent | 1984065 | TSWP.ShapeStyleArchive |
| 4212 | TSS.StylesheetArchive | parentToChildrenStyleMap[2].parent | 1983415 | TSWP.ParagraphStyleArchive |
| 4212 | TSS.StylesheetArchive | parentToChildrenStyleMap[30].children[6] | 1984294 | TSWP.ListStyleArchive |
| 4212 | TSS.StylesheetArchive | parentToChildrenStyleMap[30].parent | 1984399 | TSWP.ListStyleArchive |
| 4212 | TSS.StylesheetArchive | styles[248] | 1983933 | TSWP.ShapeStyleArchive |
| 4212 | TSS.StylesheetArchive | styles[286] | 1984065 | TSWP.ShapeStyleArchive |
| 4212 | TSS.StylesheetArchive | styles[28] | 1983249 | KN.SlideStyleArchive |
| 4212 | TSS.StylesheetArchive | styles[367] | 1984294 | TSWP.ListStyleArchive |
| 4212 | TSS.StylesheetArchive | styles[405] | 1984399 | TSWP.ListStyleArchive |
| 4212 | TSS.StylesheetArchive | styles[86] | 1983415 | TSWP.ParagraphStyleArchive |

## Practical Pruning Order
1. Keep only one real slide and delete template slides (`Index/TemplateSlide-*`) from `Document.iwa` references.
2. Remove placeholder text/storage objects from the kept slide to eliminate `TSWP.StorageArchive -> stylesheet` edges.
3. Retain only the no-root-fanout closure IDs for that slide plus the stylesheet root.
4. Rebuild the stylesheet root header/objectReferences so it references only retained style objects.
5. Pack and validate with `keynote-parser unpack/pack`; then open in Keynote to test runtime validation behavior.