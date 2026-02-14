#!/usr/bin/env python3
"""
Proof-of-concept: Create table Tile from scratch.

This creates a NEW Tile with custom cell encoding and a NEW DataList,
then wires them into an existing TableModel.

Usage:
    python tools/create_table_tile.py UNPACKED_DIR --rows 3 --cols 3 --text "A|B|C;D|E|F;G|H|I"
"""

import argparse
import base64
import struct
import yaml
from pathlib import Path


def find_file_by_pattern(unpacked_path: Path, pattern: str) -> Path:
    """Find file with optional ID suffix."""
    exact = unpacked_path / pattern
    if exact.exists():
        return exact
    base = pattern.replace(".iwa.yaml", "")
    matches = list(unpacked_path.glob(f"{base}*.iwa.yaml"))
    if matches:
        return matches[0]
    raise FileNotFoundError(f"No file matching {pattern}")


def find_max_id(unpacked_path: Path) -> int:
    """Find maximum object ID in use."""
    max_id = 0
    for yaml_file in unpacked_path.glob("**/*.yaml"):
        try:
            data = yaml.safe_load(yaml_file.read_text())
            for chunk in data.get("chunks", []):
                for arch in chunk.get("archives", []):
                    aid = arch.get("header", {}).get("identifier")
                    if aid:
                        max_id = max(max_id, int(aid))
        except:
            pass
    return max_id


def encode_cell(string_key: int, style_key: int = 5) -> bytes:
    """Encode a single cell (24 bytes).
    
    Format:
      uint32 cell_type  = 0x0305 (text cell)
      uint32 reserved   = 0
      uint32 flags      = 0x21008 (has_string | has_style)
      uint32 string_key = DataList key
      uint32 style_key  = style index
      uint32 refcount   = 1
    """
    return struct.pack('<IIIIII', 
        0x0305,      # cell_type: text cell
        0,           # reserved
        0x21008,     # flags: has string, has style
        string_key,  # string DataList key
        style_key,   # style key
        1            # refcount
    )


def encode_cell_offsets(num_cells: int, cell_size: int = 24) -> bytes:
    """Encode cellOffsets array.
    
    Format: pairs of (byte_offset, 0xFFFF) as uint16, padded to 510 bytes.
    """
    offsets = []
    for i in range(num_cells):
        offsets.append(i * cell_size)  # byte offset
        offsets.append(0xFFFF)         # marker
    
    # Pad to 255 pairs (510 bytes) with 0xFFFF
    while len(offsets) < 255 * 2:
        offsets.append(0xFFFF)
    
    return struct.pack('<' + 'H' * len(offsets), *offsets)


def create_tile(rows: int, cols: int, string_keys: list[list[int]]) -> dict:
    """Create a TST.Tile object with cell data.
    
    Args:
        rows: number of rows
        cols: number of columns  
        string_keys: 2D array of DataList keys for each cell
    
    Returns:
        TST.Tile object dict
    """
    row_infos = []
    
    for row_idx in range(rows):
        # Encode all cells in this row
        cell_buffer = b''
        for col_idx in range(cols):
            key = string_keys[row_idx][col_idx]
            cell_buffer += encode_cell(key)
        
        cell_offsets = encode_cell_offsets(cols)
        
        row_infos.append({
            'cellCount': cols,
            'cellOffsets': base64.b64encode(cell_offsets).decode('ascii'),
            'cellOffsetsPreBnc': base64.b64encode(cell_offsets).decode('ascii'),
            'cellStorageBuffer': base64.b64encode(cell_buffer).decode('ascii'),
            'cellStorageBufferPreBnc': base64.b64encode(b'\x04' + b'\x00' * 15 * cols).decode('ascii'),
            'storageVersion': 5,
            'tileRowIndex': row_idx * 4,  # Keynote uses row * 4
        })
    
    return {
        '_pbtype': 'TST.Tile',
        'lastSavedInBNC': True,
        'maxColumn': cols - 1,
        'maxRow': rows - 1,
        'numCells': rows * cols,
        'numrows': rows,
        'rowInfos': row_infos,
        'storageVersion': 5,
    }


def create_string_datalist(texts: list[str]) -> dict:
    """Create a TST.TableDataList with string entries.
    
    Args:
        texts: list of strings (flat, row-major order)
    
    Returns:
        TST.TableDataList object dict
    """
    entries = []
    for i, text in enumerate(texts, start=1):
        entries.append({
            'key': i,
            'refcount': 1,
            'string': text,
        })
    
    return {
        '_pbtype': 'TST.TableDataList',
        'entries': entries,
        'listType': 'STRING',
        'nextListID': len(texts) + 1,
    }


def create_archive(identifier: str, obj: dict, msg_type: int) -> dict:
    """Create an archive wrapper for an object."""
    return {
        'header': {
            '_pbtype': 'TSP.ArchiveInfo',
            'identifier': identifier,
            'messageInfos': [{
                'type': msg_type,
                'version': [1, 0, 5],
            }],
        },
        'objects': [obj],
    }


def main():
    parser = argparse.ArgumentParser(description='Create table tile from scratch')
    parser.add_argument('unpacked_dir', help='Path to unpacked Keynote')
    parser.add_argument('--rows', type=int, default=2, help='Number of rows')
    parser.add_argument('--cols', type=int, default=2, help='Number of columns')
    parser.add_argument('--text', default='A|B;C|D', 
                        help='Cell text matrix (| = col sep, ; = row sep)')
    args = parser.parse_args()
    
    unpacked = Path(args.unpacked_dir)
    
    # Parse text matrix
    text_rows = args.text.split(';')
    texts_2d = [row.split('|') for row in text_rows]
    
    # Ensure dimensions match
    actual_rows = len(texts_2d)
    actual_cols = max(len(row) for row in texts_2d)
    
    # Pad if needed
    for row in texts_2d:
        while len(row) < actual_cols:
            row.append('')
    
    rows = args.rows if args.rows >= actual_rows else actual_rows
    cols = args.cols if args.cols >= actual_cols else actual_cols
    
    # Flatten for DataList
    flat_texts = []
    for row in texts_2d:
        for text in row:
            flat_texts.append(text)
    
    # Create string keys (1-indexed, row-major)
    string_keys = []
    key = 1
    for r in range(rows):
        row_keys = []
        for c in range(cols):
            row_keys.append(key)
            key += 1
        string_keys.append(row_keys)
    
    # Allocate new IDs
    max_id = find_max_id(unpacked)
    new_tile_id = str(max_id + 1)
    new_datalist_id = str(max_id + 2)
    
    print(f"Creating {rows}x{cols} table tile")
    print(f"  New Tile ID: {new_tile_id}")
    print(f"  New DataList ID: {new_datalist_id}")
    print(f"  Cell texts: {flat_texts}")
    
    # Create new Tile
    tile_obj = create_tile(rows, cols, string_keys)
    tile_arch = create_archive(new_tile_id, tile_obj, 6002)  # TST.Tile = 6002
    
    # Create new DataList
    datalist_obj = create_string_datalist(flat_texts)
    datalist_arch = create_archive(new_datalist_id, datalist_obj, 6005)  # TST.TableDataList = 6005
    
    # Write new Tile file
    tile_path = unpacked / "Index" / "Tables" / f"Tile-{new_tile_id}.iwa.yaml"
    tile_data = {'chunks': [{'archives': [tile_arch]}]}
    tile_path.write_text(yaml.dump(tile_data, default_flow_style=False, allow_unicode=True))
    print(f"  Created: {tile_path}")
    
    # Write new DataList file
    dl_path = unpacked / "Index" / "Tables" / f"DataList-{new_datalist_id}.iwa.yaml"
    dl_data = {'chunks': [{'archives': [datalist_arch]}]}
    dl_path.write_text(yaml.dump(dl_data, default_flow_style=False, allow_unicode=True))
    print(f"  Created: {dl_path}")
    
    # Now update TableModel to use our new Tile and DataList
    calc_path = find_file_by_pattern(unpacked, "Index/CalculationEngine.iwa.yaml")
    calc_data = yaml.safe_load(calc_path.read_text())
    
    updated = False
    for chunk in calc_data.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'TST.TableModelArchive':
                    # Update tile reference
                    data_store = obj.get('baseDataStore', {})
                    tiles = data_store.get('tiles', {})
                    if 'tiles' in tiles and tiles['tiles']:
                        old_tile = tiles['tiles'][0].get('tile', {}).get('identifier')
                        tiles['tiles'][0]['tile'] = {'identifier': new_tile_id}
                        print(f"  Updated tile ref: {old_tile} -> {new_tile_id}")
                    
                    # Update stringTable reference
                    old_string = data_store.get('stringTable', {}).get('identifier')
                    data_store['stringTable'] = {'identifier': new_datalist_id}
                    print(f"  Updated stringTable ref: {old_string} -> {new_datalist_id}")
                    
                    # Update row count
                    obj['numberOfRows'] = rows
                    obj['numberOfColumns'] = cols
                    
                    updated = True
                    break
    
    if updated:
        calc_path.write_text(yaml.dump(calc_data, default_flow_style=False, allow_unicode=True))
        print(f"  Updated: {calc_path}")
    else:
        print("  WARNING: Could not find TableModelArchive to update")
    
    # Update Metadata with new file references
    meta_path = find_file_by_pattern(unpacked, "Index/Metadata.iwa.yaml")
    meta_data = yaml.safe_load(meta_path.read_text())
    
    # Find PackageMetadata and update lastObjectIdentifier
    for chunk in meta_data.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'TSP.PackageMetadata':
                    old_max = obj.get('lastObjectIdentifier', 0)
                    obj['lastObjectIdentifier'] = str(max(int(old_max), int(new_datalist_id)))
                    print(f"  Updated lastObjectIdentifier: {old_max} -> {obj['lastObjectIdentifier']}")
    
    meta_path.write_text(yaml.dump(meta_data, default_flow_style=False, allow_unicode=True))
    
    print("\n✓ Seed-free tile created! Pack and test with Keynote.")


if __name__ == '__main__':
    main()
