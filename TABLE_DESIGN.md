# Table Design Analysis

## 1. Cell Content Format (DataList)
Based on `Index/Tables/DataList-*.iwa.yaml`:
- **Format**: Key-Value pairs.
- **Structure**:
  ```yaml
  entries:
  - key: <ID>
    string: "<Content>"
  ```
- **Type**: `listType: STRING`
- **Purpose**: Decouples text content from cell geometry. Cells in `Tile` files reference these keys.

## 2. Table Structure (HeaderStorageBucket)
Based on `Index/Tables/HeaderStorageBucket-*.iwa.yaml`:
- **Purpose**: Defines dimensions and visibility of headers (rows/columns).
- **Structure**:
  ```yaml
  headers:
  - index: <Index>
    size: <Float> (e.g., 1740.0)
    numberOfCells: <Int>
    hidingState: <Int> (0 = visible)
  ```

## 3. "Crisp" Table Design Characteristics
Based on `Index/DocumentStylesheet.iwa.yaml` (TableStyleArchive):

A "crisp" table design in this deck follows these specific style rules:

### Colors
- **Strokes (Borders)**: Cerulean Blue (~#3697C6 / RGB 0.21, 0.59, 0.78).
- **Row Banding**: Light Grayish Blue (~#E3E5E8 / RGB 0.89, 0.90, 0.91).
  - `bandedRows: true`
  - `bandedFill`: Solid color.

### Borders & Strokes
- **Hierarchy**:
  - **Major Borders** (Header Borders, Top/Bottom Category): Width **2.0**, Solid Pattern.
  - **Minor Borders** (Internal Vertical, Bottom Category): Width **1.0** or **0.75**, Solid Pattern.
- **Cleanliness**:
  - Internal header horizontal separators are often **hidden** (`TSDEmptyPattern`, width 0.0 or 1.0 but transparent), creating a cleaner look that relies on background color or vertical dividers.
  - `headerRowHorizontalStroke`: Empty/Transparent.

### Typography
- **Font**: `SFHello-Regular` (Apple's corporate font).

### Summary
The "crisp" look is achieved by:
1.  High-contrast, consistent blue borders (~#3697C6).
2.  Subtle row banding for readability without clutter.
3.  Removing internal horizontal lines in headers to reduce visual noise.
4.  Using specific border widths (2.0 vs 0.75) to establish visual hierarchy.
