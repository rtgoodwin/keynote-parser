#!/usr/bin/env python3
"""
Reorder objects on a Keynote slide (z-order control).

Usage:
    # List objects with indices
    python reorder_objects.py <unpacked_dir> --list
    
    # Move object to front (top)
    python reorder_objects.py <unpacked_dir> --id 4061977 --to-front
    
    # Move object to back (bottom)
    python reorder_objects.py <unpacked_dir> --id 4061977 --to-back
    
    # Move object to specific index (0=back)
    python reorder_objects.py <unpacked_dir> --id 4061977 --index 2
    
    # Swap two objects
    python reorder_objects.py <unpacked_dir> --swap 4061977 4061981
"""

import argparse
import yaml
from pathlib import Path


def find_slide(unpacked_dir: Path) -> tuple:
    """Find slide file and return (path, data, slide_archive_obj)."""
    for yaml_file in unpacked_dir.glob("Index/Slide-*.yaml"):
        data = yaml.safe_load(yaml_file.read_text())
        for chunk in data.get('chunks', []):
            for arch in chunk.get('archives', []):
                for obj in arch.get('objects', []):
                    if obj.get('_pbtype') == 'KN.SlideArchive':
                        return yaml_file, data, obj
    return None, None, None


def get_object_info(unpacked_dir: Path, obj_id: str) -> dict:
    """Get basic info about an object by ID."""
    for yaml_file in unpacked_dir.glob("Index/*.yaml"):
        data = yaml.safe_load(yaml_file.read_text())
        for chunk in data.get('chunks', []):
            for arch in chunk.get('archives', []):
                if arch['header'].get('identifier') == obj_id:
                    for obj in arch.get('objects', []):
                        pbtype = obj.get('_pbtype', 'Unknown')
                        # Try to get position
                        geo = obj.get('super', {}).get('geometry', obj.get('geometry', {}))
                        pos = geo.get('position', {})
                        return {
                            'id': obj_id,
                            'type': pbtype.split('.')[-1],
                            'x': pos.get('x', '?'),
                            'y': pos.get('y', '?')
                        }
    return {'id': obj_id, 'type': 'Unknown', 'x': '?', 'y': '?'}


def list_objects(unpacked_dir: Path):
    """List all objects in z-order."""
    path, data, slide = find_slide(unpacked_dir)
    if not slide:
        print("No slide found")
        return
    
    z_order = slide.get('drawablesZOrder', [])
    print(f"Objects in z-order (0=back, {len(z_order)-1}=front):\n")
    print(f"{'Index':<6} {'ID':<12} {'Type':<20} {'Position'}")
    print("-" * 55)
    for i, item in enumerate(z_order):
        obj_id = item.get('identifier')
        info = get_object_info(unpacked_dir, obj_id)
        pos = f"({info['x']}, {info['y']})" if info['x'] != '?' else ""
        print(f"{i:<6} {obj_id:<12} {info['type']:<20} {pos}")


def save_slide(path: Path, data: dict):
    """Save slide data back to file."""
    path.write_text(yaml.dump(data, default_flow_style=False,
                              allow_unicode=True, sort_keys=False, width=1000000))


def move_to_front(unpacked_dir: Path, obj_id: str):
    """Move object to front (top of stack)."""
    path, data, slide = find_slide(unpacked_dir)
    z_order = slide.get('drawablesZOrder', [])
    
    # Find and remove
    for i, item in enumerate(z_order):
        if item.get('identifier') == obj_id:
            z_order.pop(i)
            z_order.append({'identifier': obj_id})
            save_slide(path, data)
            print(f"✓ Moved {obj_id} to front (index {len(z_order)-1})")
            return
    print(f"Object {obj_id} not found in z-order")


def move_to_back(unpacked_dir: Path, obj_id: str):
    """Move object to back (bottom of stack)."""
    path, data, slide = find_slide(unpacked_dir)
    z_order = slide.get('drawablesZOrder', [])
    
    for i, item in enumerate(z_order):
        if item.get('identifier') == obj_id:
            z_order.pop(i)
            z_order.insert(0, {'identifier': obj_id})
            save_slide(path, data)
            print(f"✓ Moved {obj_id} to back (index 0)")
            return
    print(f"Object {obj_id} not found in z-order")


def move_to_index(unpacked_dir: Path, obj_id: str, index: int):
    """Move object to specific index."""
    path, data, slide = find_slide(unpacked_dir)
    z_order = slide.get('drawablesZOrder', [])
    
    for i, item in enumerate(z_order):
        if item.get('identifier') == obj_id:
            z_order.pop(i)
            index = max(0, min(index, len(z_order)))
            z_order.insert(index, {'identifier': obj_id})
            save_slide(path, data)
            print(f"✓ Moved {obj_id} to index {index}")
            return
    print(f"Object {obj_id} not found in z-order")


def swap_objects(unpacked_dir: Path, id1: str, id2: str):
    """Swap z-order of two objects."""
    path, data, slide = find_slide(unpacked_dir)
    z_order = slide.get('drawablesZOrder', [])
    
    idx1 = idx2 = None
    for i, item in enumerate(z_order):
        if item.get('identifier') == id1:
            idx1 = i
        elif item.get('identifier') == id2:
            idx2 = i
    
    if idx1 is None:
        print(f"Object {id1} not found")
        return
    if idx2 is None:
        print(f"Object {id2} not found")
        return
    
    z_order[idx1], z_order[idx2] = z_order[idx2], z_order[idx1]
    save_slide(path, data)
    print(f"✓ Swapped {id1} (now at {idx2}) and {id2} (now at {idx1})")


def main():
    parser = argparse.ArgumentParser(description='Reorder objects on a Keynote slide')
    parser.add_argument('unpacked_dir', help='Path to unpacked Keynote directory')
    parser.add_argument('--list', '-l', action='store_true', help='List objects in z-order')
    parser.add_argument('--id', help='Object ID to move')
    parser.add_argument('--to-front', action='store_true', help='Move to front')
    parser.add_argument('--to-back', action='store_true', help='Move to back')
    parser.add_argument('--index', type=int, help='Move to specific index')
    parser.add_argument('--swap', nargs=2, metavar=('ID1', 'ID2'), help='Swap two objects')
    
    args = parser.parse_args()
    unpacked_dir = Path(args.unpacked_dir)
    
    if args.list:
        list_objects(unpacked_dir)
    elif args.swap:
        swap_objects(unpacked_dir, args.swap[0], args.swap[1])
    elif args.id:
        if args.to_front:
            move_to_front(unpacked_dir, args.id)
        elif args.to_back:
            move_to_back(unpacked_dir, args.id)
        elif args.index is not None:
            move_to_index(unpacked_dir, args.id, args.index)
        else:
            print("Specify --to-front, --to-back, or --index")
    else:
        list_objects(unpacked_dir)


if __name__ == '__main__':
    main()
