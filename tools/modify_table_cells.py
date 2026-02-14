#!/usr/bin/env python3
"""
Modify table cell text values in a Keynote file.

Works by updating the DataList string entries. The table must already
have cells with text - this modifies existing values, not structure.

Usage:
    # Set cell at row 0, col 0 to "Hello"
    python modify_table_cells.py input.key output.key --set 0,0=Hello
    
    # Set multiple cells
    python modify_table_cells.py input.key output.key --set 0,0=Name --set 0,1=Value --set 1,0=Item1
    
    # Use JSON for bulk updates
    python modify_table_cells.py input.key output.key --json '{"0,0": "A", "0,1": "B", "1,0": "C"}'
    
    # List current cell values
    python modify_table_cells.py input.key --list
"""

import argparse
import json
import sys
import tempfile
import shutil
import subprocess
from pathlib import Path

import yaml


def find_datalist_with_strings(work_dir: Path) -> tuple[Path, dict] | None:
    """Find the DataList.iwa.yaml that contains string entries."""
    tables_dir = work_dir / "Index" / "Tables"
    if not tables_dir.exists():
        return None
    
    # Try DataList.iwa.yaml first (main one)
    main_dl = tables_dir / "DataList.iwa.yaml"
    if main_dl.exists():
        data = yaml.safe_load(main_dl.read_text())
        for chunk in data.get('chunks', []):
            for arch in chunk.get('archives', []):
                for obj in arch.get('objects', []):
                    if obj.get('_pbtype') == 'TST.TableDataList' and obj.get('listType') == 'STRING':
                        entries = obj.get('entries', [])
                        if any('string' in e for e in entries):
                            return main_dl, data
    
    # Check other DataList files
    for dl_path in sorted(tables_dir.glob("DataList*.yaml")):
        if dl_path == main_dl:
            continue
        data = yaml.safe_load(dl_path.read_text())
        for chunk in data.get('chunks', []):
            for arch in chunk.get('archives', []):
                for obj in arch.get('objects', []):
                    if obj.get('_pbtype') == 'TST.TableDataList' and obj.get('listType') == 'STRING':
                        entries = obj.get('entries', [])
                        if any('string' in e for e in entries):
                            return dl_path, data
    
    return None


def get_tile_cell_mapping(work_dir: Path) -> dict[tuple[int, int], int]:
    """
    Parse tile to map (row, col) -> string_key.
    
    Returns dict mapping (row_idx, col_idx) to the string key in DataList.
    """
    import struct
    import base64
    
    tables_dir = work_dir / "Index" / "Tables"
    tile_path = tables_dir / "Tile.iwa.yaml"
    
    if not tile_path.exists():
        # Try to find any Tile file
        tiles = list(tables_dir.glob("Tile*.yaml"))
        if not tiles:
            return {}
        tile_path = tiles[0]
    
    data = yaml.safe_load(tile_path.read_text())
    mapping = {}
    
    for chunk in data.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'TST.Tile':
                    for row_info in obj.get('rowInfos', []):
                        tile_row_idx = row_info.get('tileRowIndex', 0)
                        cell_count = row_info.get('cellCount', 0)
                        
                        # Decode cellStorageBuffer
                        storage_b64 = row_info.get('cellStorageBuffer', '')
                        if not storage_b64:
                            continue
                        
                        storage = base64.b64decode(storage_b64)
                        
                        # Decode cellOffsets to find cell positions
                        # Format: single uint16 per column, 0xFFFF = no cell
                        offsets_b64 = row_info.get('cellOffsets', '')
                        if offsets_b64:
                            offsets_data = base64.b64decode(offsets_b64)
                            num_cols = len(offsets_data) // 2
                            
                            for col_idx in range(num_cols):
                                byte_offset = struct.unpack_from('<H', offsets_data, col_idx * 2)[0]
                                
                                if byte_offset == 0xFFFF:
                                    continue
                                
                                # Read cell at byte_offset (24 bytes per cell)
                                if byte_offset + 24 <= len(storage):
                                    cell_data = struct.unpack_from('<IIIIII', storage, byte_offset)
                                    # cell_data[3] is string_key
                                    string_key = cell_data[3]
                                    if string_key > 0:
                                        # Map tile row index to actual row
                                        actual_row = tile_row_idx // 4 if tile_row_idx >= 4 else tile_row_idx
                                        mapping[(actual_row, col_idx)] = string_key
    
    return mapping


def list_cells(work_dir: Path) -> list[dict]:
    """List all cells with their row, col, key, and value."""
    result = find_datalist_with_strings(work_dir)
    if not result:
        return []
    
    dl_path, data = result
    
    # Build key -> string mapping
    key_to_string = {}
    for chunk in data.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'TST.TableDataList' and obj.get('listType') == 'STRING':
                    for entry in obj.get('entries', []):
                        if 'string' in entry:
                            key_to_string[entry['key']] = entry['string']
    
    # Get tile mapping
    cell_mapping = get_tile_cell_mapping(work_dir)
    
    cells = []
    for (row, col), key in sorted(cell_mapping.items()):
        value = key_to_string.get(key, '<unknown>')
        cells.append({'row': row, 'col': col, 'key': key, 'value': value})
    
    return cells


def modify_cells(work_dir: Path, updates: dict[tuple[int, int], str]) -> int:
    """
    Modify cell values by (row, col).
    Returns number of cells modified.
    """
    result = find_datalist_with_strings(work_dir)
    if not result:
        print("ERROR: No DataList with strings found", file=sys.stderr)
        return 0
    
    dl_path, data = result
    
    # Get tile mapping
    cell_mapping = get_tile_cell_mapping(work_dir)
    
    # Map (row, col) -> key
    rc_to_key = {rc: key for rc, key in cell_mapping.items()}
    
    modified_count = 0
    
    for chunk in data.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'TST.TableDataList' and obj.get('listType') == 'STRING':
                    for entry in obj.get('entries', []):
                        key = entry.get('key')
                        # Find which (row, col) this key corresponds to
                        for (row, col), k in rc_to_key.items():
                            if k == key and (row, col) in updates:
                                old_val = entry.get('string', '')
                                new_val = updates[(row, col)]
                                entry['string'] = new_val
                                print(f"  Cell ({row},{col}): '{old_val}' -> '{new_val}'")
                                modified_count += 1
    
    if modified_count > 0:
        dl_path.write_text(yaml.dump(data, default_flow_style=False))
    
    return modified_count


def main():
    parser = argparse.ArgumentParser(description="Modify table cell text in Keynote files")
    parser.add_argument("input", help="Input .key file")
    parser.add_argument("output", nargs="?", help="Output .key file (required for modifications)")
    parser.add_argument("--set", action="append", metavar="ROW,COL=VALUE",
                        help="Set cell at row,col to value (can repeat)")
    parser.add_argument("--json", metavar="JSON",
                        help='JSON object mapping "row,col" to value')
    parser.add_argument("--list", action="store_true",
                        help="List current cell values")
    
    args = parser.parse_args()
    
    input_path = Path(args.input)
    if not input_path.exists():
        print(f"ERROR: Input file not found: {input_path}", file=sys.stderr)
        sys.exit(1)
    
    # Create temp work directory
    with tempfile.TemporaryDirectory() as tmpdir:
        work_dir = Path(tmpdir) / "unpacked"
        
        # Unpack
        subprocess.run(
            ["keynote-parser", "unpack", str(input_path), "-o", str(work_dir)],
            capture_output=True, check=True
        )
        
        if args.list:
            cells = list_cells(work_dir)
            if not cells:
                print("No table cells found")
            else:
                print("Table cells:")
                for c in cells:
                    print(f"  ({c['row']},{c['col']}) key={c['key']}: {c['value']!r}")
            return
        
        # Build updates dict
        updates = {}
        
        if args.set:
            for s in args.set:
                if '=' not in s:
                    print(f"ERROR: Invalid --set format: {s} (expected ROW,COL=VALUE)", file=sys.stderr)
                    sys.exit(1)
                rc, val = s.split('=', 1)
                if ',' not in rc:
                    print(f"ERROR: Invalid cell reference: {rc} (expected ROW,COL)", file=sys.stderr)
                    sys.exit(1)
                row, col = rc.split(',')
                updates[(int(row), int(col))] = val
        
        if args.json:
            j = json.loads(args.json)
            for rc, val in j.items():
                row, col = rc.split(',')
                updates[(int(row), int(col))] = val
        
        if not updates:
            print("ERROR: No updates specified. Use --set or --json", file=sys.stderr)
            sys.exit(1)
        
        if not args.output:
            print("ERROR: Output file required for modifications", file=sys.stderr)
            sys.exit(1)
        
        # Modify
        print(f"Modifying {len(updates)} cell(s)...")
        modified = modify_cells(work_dir, updates)
        
        if modified == 0:
            print("WARNING: No cells were modified (cells might not exist yet)")
        
        # Pack
        output_path = Path(args.output)
        subprocess.run(
            ["keynote-parser", "pack", str(work_dir), "-o", str(output_path)],
            capture_output=True, check=True
        )
        
        print(f"Saved: {output_path}")


if __name__ == "__main__":
    main()
