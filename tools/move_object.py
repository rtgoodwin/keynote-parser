#!/usr/bin/env python3
"""
Move/reposition objects on a Keynote slide.

Usage:
    python move_object.py <unpacked_dir> --id <obj_id> --x 200 --y 150
    python move_object.py <unpacked_dir> --id <obj_id> --dx 50 --dy -20  # relative move
"""

import argparse
import yaml
from pathlib import Path


def find_slide(unpacked_dir: Path) -> tuple:
    """Find slide file and return (path, data)."""
    for yaml_file in unpacked_dir.glob("Index/Slide-*.yaml"):
        data = yaml.safe_load(yaml_file.read_text())
        return yaml_file, data
    return None, None


def find_object_archive(data: dict, obj_id: str) -> tuple:
    """Find archive containing the object and return (archive, object)."""
    for chunk in data.get('chunks', []):
        for arch in chunk.get('archives', []):
            if arch['header'].get('identifier') == obj_id:
                for obj in arch.get('objects', []):
                    return arch, obj
    return None, None


def get_geometry(obj: dict) -> dict:
    """Get geometry from object (handles different nesting levels)."""
    # Try super.geometry first (shapes, images)
    if 'super' in obj and 'geometry' in obj['super']:
        return obj['super']['geometry']
    # Try direct geometry (some objects)
    if 'geometry' in obj:
        return obj['geometry']
    return None


def move_object(unpacked_dir: str, obj_id: str, 
                x: float = None, y: float = None,
                dx: float = None, dy: float = None) -> None:
    unpacked_dir = Path(unpacked_dir)
    
    slide_path, slide_data = find_slide(unpacked_dir)
    if not slide_data:
        print("No slide found")
        return
    
    arch, obj = find_object_archive(slide_data, obj_id)
    if not obj:
        print(f"Object {obj_id} not found")
        return
    
    geometry = get_geometry(obj)
    if not geometry:
        print(f"Object {obj_id} has no geometry")
        return
    
    pos = geometry.get('position', {})
    old_x = pos.get('x', 0)
    old_y = pos.get('y', 0)
    
    # Calculate new position
    if x is not None:
        new_x = x
    elif dx is not None:
        new_x = old_x + dx
    else:
        new_x = old_x
        
    if y is not None:
        new_y = y
    elif dy is not None:
        new_y = old_y + dy
    else:
        new_y = old_y
    
    # Update position
    geometry['position'] = {'x': new_x, 'y': new_y}
    
    # Save
    slide_path.write_text(yaml.dump(slide_data, default_flow_style=False,
                                    allow_unicode=True, sort_keys=False, width=1000000))
    
    print(f"✓ Moved {obj_id}: ({old_x:.1f}, {old_y:.1f}) → ({new_x:.1f}, {new_y:.1f})")


def main():
    parser = argparse.ArgumentParser(description='Move objects on a Keynote slide')
    parser.add_argument('unpacked_dir', help='Path to unpacked Keynote directory')
    parser.add_argument('--id', required=True, help='Object ID to move')
    parser.add_argument('--x', type=float, help='New X position (absolute)')
    parser.add_argument('--y', type=float, help='New Y position (absolute)')
    parser.add_argument('--dx', type=float, help='X offset (relative)')
    parser.add_argument('--dy', type=float, help='Y offset (relative)')
    
    args = parser.parse_args()
    
    if args.x is None and args.y is None and args.dx is None and args.dy is None:
        print("Specify --x/--y (absolute) or --dx/--dy (relative)")
        return
    
    move_object(args.unpacked_dir, args.id, args.x, args.y, args.dx, args.dy)


if __name__ == '__main__':
    main()
