#!/usr/bin/env python3
"""
Resize objects on a Keynote slide.

Usage:
    python resize_object.py <unpacked_dir> --id <obj_id> --width 200 --height 150
    python resize_object.py <unpacked_dir> --id <obj_id> --scale 1.5  # scale uniformly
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
    if 'super' in obj and 'geometry' in obj['super']:
        return obj['super']['geometry']
    if 'geometry' in obj:
        return obj['geometry']
    return None


def resize_object(unpacked_dir: str, obj_id: str, 
                  width: float = None, height: float = None,
                  scale: float = None) -> None:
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
    
    size = geometry.get('size', {})
    old_w = size.get('width', 100)
    old_h = size.get('height', 100)
    
    # Calculate new size
    if scale is not None:
        new_w = old_w * scale
        new_h = old_h * scale
    else:
        new_w = width if width is not None else old_w
        new_h = height if height is not None else old_h
    
    # Update size
    geometry['size'] = {'width': new_w, 'height': new_h}
    
    # Also update pathsource.bezierPathSource.naturalSize if shape
    if 'pathsource' in obj:
        ps = obj['pathsource']
        if 'bezierPathSource' in ps:
            ps['bezierPathSource']['naturalSize'] = {'width': new_w, 'height': new_h}
    
    # Save
    slide_path.write_text(yaml.dump(slide_data, default_flow_style=False,
                                    allow_unicode=True, sort_keys=False, width=1000000))
    
    print(f"✓ Resized {obj_id}: {old_w:.0f}x{old_h:.0f} → {new_w:.0f}x{new_h:.0f}")


def main():
    parser = argparse.ArgumentParser(description='Resize objects on a Keynote slide')
    parser.add_argument('unpacked_dir', help='Path to unpacked Keynote directory')
    parser.add_argument('--id', required=True, help='Object ID to resize')
    parser.add_argument('--width', '-w', type=float, help='New width')
    parser.add_argument('--height', '-H', type=float, help='New height')
    parser.add_argument('--scale', '-s', type=float, help='Scale factor (uniform)')
    
    args = parser.parse_args()
    
    if args.width is None and args.height is None and args.scale is None:
        print("Specify --width/--height or --scale")
        return
    
    resize_object(args.unpacked_dir, args.id, args.width, args.height, args.scale)


if __name__ == '__main__':
    main()
