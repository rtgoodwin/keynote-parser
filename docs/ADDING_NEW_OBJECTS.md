# Adding New Objects to Keynote Presentations

## Breakthrough Discovery

Adding new objects (text boxes, shapes, etc.) requires **UUID registration** in `Metadata.iwa`.

## Required Steps

### 1. Create Archive Structures

```yaml
# StorageArchive (text content)
- header:
    identifier: 'NEW_STORAGE_ID'
    messageInfos:
    - type: 2001
      version: [1, 0, 5]
      objectReferences: ['PARA_STYLE_ID', 'LIST_STYLE_ID']
  objects:
  - _pbtype: TSWP.StorageArchive
    text: ['Your text here']
    styleSheet: {identifier: 'STYLESHEET_ID'}
    # ... table styles ...

# ShapeInfoArchive (text box container)
- header:
    identifier: 'NEW_SHAPE_ID'
    messageInfos:
    - type: 2011
      version: [1, 0, 5]
      objectReferences: ['CAPTION_ID', 'TITLE_ID', 'STYLE_ID', 'STORAGE_ID']
  objects:
  - _pbtype: TSWP.ShapeInfoArchive
    isTextBox: true
    ownedStorage: {identifier: 'STORAGE_ID'}
    # ... geometry, style ...
```

### 2. Add to Slide's Drawables

```yaml
# In SlideArchive
ownedDrawables:
  - {identifier: 'NEW_SHAPE_ID'}
drawablesZOrder:
  - {identifier: 'NEW_SHAPE_ID'}
```

### 3. Register UUIDs in Metadata.iwa (CRITICAL!)

For EACH new archive, add to the slide's component `objectUuidMapEntries`:

```yaml
# In TSP.PackageMetadata → components → (slide component)
objectUuidMapEntries:
  # existing entries...
  - identifier: 'NEW_STORAGE_ID'
    uuid: {lower: '<random_uint64>', upper: '<random_uint64>'}
  - identifier: 'NEW_SHAPE_ID'
    uuid: {lower: '<random_uint64>', upper: '<random_uint64>'}
  - identifier: 'NEW_CAPTION_ID'
    uuid: {lower: '<random_uint64>', upper: '<random_uint64>'}
  - identifier: 'NEW_TITLE_ID'
    uuid: {lower: '<random_uint64>', upper: '<random_uint64>'}
```

### 4. Add External Style References

If your new objects reference styles from the stylesheet, add to `externalReferences`:

```yaml
externalReferences:
  # existing refs...
  - componentIdentifier: '4061725'  # stylesheet
    objectIdentifier: 'PARA_STYLE_ID'
  - componentIdentifier: '4061725'
    objectIdentifier: 'LIST_STYLE_ID'
```

### 5. Update lastObjectIdentifier

```yaml
# In TSP.PackageMetadata
lastObjectIdentifier: 'HIGHEST_NEW_ID'
```

## UUID Generation

UUIDs are pairs of 64-bit integers. Generate randomly:

```python
import random
uuid = {
    'lower': str(random.getrandbits(64)),
    'upper': str(random.getrandbits(64))
}
```

## Working Example

See `/tmp/v13_add_text_meta_reg.key` for a working implementation.

## Why This Works

Keynote maintains a UUID registry for all objects. Without registration:
- Objects exist in the archive
- But Keynote's runtime can't properly track them
- Leading to crashes in text layout/rendering

With UUID registration, objects are fully integrated into Keynote's object graph.
