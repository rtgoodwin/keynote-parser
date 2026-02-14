# Minimum Metadata Requirements for New Slide Objects

## Scope
These requirements are for adding new slide-local objects (example: a new text box with archives `4061977`-`4061980`) in IWA-based `.key` files.

## Where to register metadata
Edit `Index/Metadata.iwa.yaml`, archive `identifier: '2'` (`TSP.PackageMetadata`), under the slide component:
- `components[].identifier: '4061487'`
- `components[].locator: Slide-4061487`

## Minimum required registration (open-time)
`externalReferences` must include required stylesheet/style object references used by the new object graph.

For the tested text box case, the critical entry is:
- `componentIdentifier: '4061725'`
- `objectIdentifier: '4061073'` (text shape style)

Without this style registration, Keynote crashed on open.

## UUID map requirement
For open-time validity, `objectUuidMapEntries` for new object IDs were **not required** in isolation tests.

Tested IDs:
- `4061977`, `4061978`, `4061979`, `4061980`

## Clean isolation result
Variant: `/tmp/v13_add_text_extonly_clean.key`
- Metadata setup:
  - Added `externalReferences` for `4061073`
  - Removed UUID entries for `4061977`-`4061980`
- Open validation rule:
  1. Keynote process remains running
  2. AppleScript document list contains target file
  3. No new crash report file
- Result: **PASS 5/5 runs**

## Practical guidance
- Required for initial open: register style dependencies in slide component `externalReferences`.
- Recommended (but not proven required for open): also register new objects in `objectUuidMapEntries` for long-term save/collaboration consistency.
