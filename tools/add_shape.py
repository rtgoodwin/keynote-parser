#!/usr/bin/env python3
"""
Add a colored rectangle shape to a Keynote slide.

Usage:
    python add_shape.py <unpacked_dir> --x 100 --y 100 --width 200 --height 100 --color "#FF0000"
    python add_shape.py <unpacked_dir> --x 100 --y 100 --width 200 --height 100 --color "0.5,0.5,0.5"
"""

import argparse
import random
import yaml
from pathlib import Path


def generate_uuid():
    return {'lower': str(random.getrandbits(64)), 'upper': str(random.getrandbits(64))}


def parse_color(color_str: str) -> dict:
    """Parse color from hex (#RRGGBB) or rgb (r,g,b) format."""
    if color_str.startswith('#'):
        # Hex format
        hex_color = color_str.lstrip('#')
        r = int(hex_color[0:2], 16) / 255.0
        g = int(hex_color[2:4], 16) / 255.0
        b = int(hex_color[4:6], 16) / 255.0
    elif ',' in color_str:
        # RGB format (0-1 range)
        parts = color_str.split(',')
        r, g, b = float(parts[0]), float(parts[1]), float(parts[2])
    else:
        # Named colors
        colors = {
            'red': (1, 0, 0), 'green': (0, 1, 0), 'blue': (0, 0, 1),
            'yellow': (1, 1, 0), 'cyan': (0, 1, 1), 'magenta': (1, 0, 1),
            'white': (1, 1, 1), 'black': (0, 0, 0), 'orange': (1, 0.5, 0),
            'gray': (0.5, 0.5, 0.5), 'purple': (0.5, 0, 0.5)
        }
        r, g, b = colors.get(color_str.lower(), (0.5, 0.5, 0.5))
    
    return {'a': 1.0, 'r': r, 'g': g, 'b': b, 'model': 'rgb', 'rgbspace': 'srgb'}


def find_max_id(unpacked_dir: Path) -> int:
    max_id = 0
    for yaml_file in unpacked_dir.glob("Index/*.yaml"):
        data = yaml.safe_load(yaml_file.read_text())
        for chunk in data.get('chunks', []):
            for arch in chunk.get('archives', []):
                aid = int(arch['header'].get('identifier', 0))
                max_id = max(max_id, aid)
    return max_id


def find_stylesheet_id(unpacked_dir: Path) -> str:
    stylesheet_path = unpacked_dir / "Index/DocumentStylesheet.iwa.yaml"
    stylesheet = yaml.safe_load(stylesheet_path.read_text())
    for chunk in stylesheet.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'TSS.StylesheetArchive':
                    return arch['header'].get('identifier')
    return None


def find_slide_info(unpacked_dir: Path) -> dict:
    for yaml_file in unpacked_dir.glob("Index/Slide-*.yaml"):
        data = yaml.safe_load(yaml_file.read_text())
        for chunk in data.get('chunks', []):
            for arch in chunk.get('archives', []):
                for obj in arch.get('objects', []):
                    if obj.get('_pbtype') == 'KN.SlideArchive':
                        return {'path': yaml_file, 'id': arch['header'].get('identifier'), 'data': data}
    return None


def create_shape_archives(shape_id: str, style_id: str, caption_id: str, title_id: str,
                         slide_id: str, stylesheet_id: str,
                         x: float, y: float, width: float, height: float,
                         color: dict) -> list:
    """Create archives for a colored rectangle."""
    
    # Caption standin
    caption = {
        'header': {'_pbtype': 'TSP.ArchiveInfo', 'identifier': caption_id,
                   'messageInfos': [{'type': 3097, 'version': [10, 1, 0]}]},
        'objects': [{'_pbtype': 'TSD.StandinCaptionArchive'}]
    }
    
    # Title standin
    title = {
        'header': {'_pbtype': 'TSP.ArchiveInfo', 'identifier': title_id,
                   'messageInfos': [{'type': 3097, 'version': [10, 1, 0]}]},
        'objects': [{'_pbtype': 'TSD.StandinCaptionArchive'}]
    }
    
    # Style with fill color (TSD.ShapeStyleArchive)
    style = {
        'header': {'_pbtype': 'TSP.ArchiveInfo', 'identifier': style_id,
                   'messageInfos': [{'type': 3015, 'version': [1, 0, 5]}]},
        'objects': [{
            '_pbtype': 'TSD.ShapeStyleArchive',
            'overrideCount': 1,
            'shapeProperties': {
                'fill': {'color': color},
                'stroke': {
                    'cap': 'ButtCap', 'join': 'MiterJoin', 'miterLimit': 4.0,
                    'width': 0.0,  # No stroke
                    'pattern': {'type': 'TSDSolidPattern', 'count': 0, 'phase': 0.0,
                               'pattern': [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]}
                }
            },
            'super': {'stylesheet': {'identifier': stylesheet_id}}
        }]
    }
    
    # Shape (TSD.ShapeArchive)
    shape = {
        'header': {'_pbtype': 'TSP.ArchiveInfo', 'identifier': shape_id,
                   'messageInfos': [{
                       'objectReferences': [caption_id, title_id, style_id],
                       'type': 3004, 'version': [1, 0, 5]
                   }]},
        'objects': [{
            '_pbtype': 'TSD.ShapeArchive',
            'pathsource': {
                'bezierPathSource': {
                    'naturalSize': {'height': height, 'width': width},
                    'path': {
                        'elements': [
                            {'points': [{'x': 0.0, 'y': 0.0}], 'type': 'moveTo'},
                            {'points': [{'x': width, 'y': 0.0}], 'type': 'lineTo'},
                            {'points': [{'x': width, 'y': height}], 'type': 'lineTo'},
                            {'points': [{'x': 0.0, 'y': height}], 'type': 'lineTo'},
                            {'type': 'closeSubpath'}
                        ]
                    }
                },
                'horizontalFlip': False, 'verticalFlip': False
            },
            'style': {'identifier': style_id},
            'super': {
                'aspectRatioLocked': False,
                'caption': {'identifier': caption_id},
                'captionHidden': False,
                'geometry': {
                    'angle': 0.0, 'flags': 3,
                    'position': {'x': x, 'y': y},
                    'size': {'height': height, 'width': width}
                },
                'locked': False,
                'parent': {'identifier': slide_id},
                'title': {'identifier': title_id},
                'titleHidden': False
            }
        }]
    }
    
    return [caption, title, style, shape]


def update_slide(slide_data: dict, shape_id: str) -> None:
    for chunk in slide_data.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'KN.SlideArchive':
                    if 'ownedDrawables' not in obj:
                        obj['ownedDrawables'] = []
                    obj['ownedDrawables'].append({'identifier': shape_id})
                    if 'drawablesZOrder' not in obj:
                        obj['drawablesZOrder'] = []
                    obj['drawablesZOrder'].append({'identifier': shape_id})
                    msg_info = arch['header']['messageInfos'][0]
                    if 'objectReferences' not in msg_info:
                        msg_info['objectReferences'] = []
                    msg_info['objectReferences'].append(shape_id)
                    return


def update_metadata(unpacked_dir: Path, slide_id: str, new_ids: list, stylesheet_id: str) -> None:
    metadata_path = unpacked_dir / "Index/Metadata.iwa.yaml"
    metadata = yaml.safe_load(metadata_path.read_text())
    
    for chunk in metadata.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'TSP.PackageMetadata':
                    obj['lastObjectIdentifier'] = max(int(x) for x in new_ids)
                    for comp in obj.get('components', []):
                        if comp.get('identifier') == slide_id:
                            if 'objectUuidMapEntries' not in comp:
                                comp['objectUuidMapEntries'] = []
                            for new_id in new_ids:
                                comp['objectUuidMapEntries'].append({
                                    'identifier': new_id, 'uuid': generate_uuid()
                                })
                            break
    
    metadata_path.write_text(yaml.dump(metadata, default_flow_style=False,
                                        allow_unicode=True, sort_keys=False, width=1000000))


def add_shape(unpacked_dir: str, x: float, y: float, width: float, height: float,
              color_str: str = 'blue') -> None:
    unpacked_dir = Path(unpacked_dir)
    color = parse_color(color_str)
    
    print(f"Adding shape to {unpacked_dir}")
    print(f"  Position: ({x}, {y}), Size: {width}x{height}")
    print(f"  Color: RGB({color['r']:.2f}, {color['g']:.2f}, {color['b']:.2f})")
    
    stylesheet_id = find_stylesheet_id(unpacked_dir)
    slide_info = find_slide_info(unpacked_dir)
    if not slide_info:
        raise ValueError("Could not find slide")
    
    max_id = find_max_id(unpacked_dir)
    shape_id = str(max_id + 1)
    style_id = str(max_id + 2)
    caption_id = str(max_id + 3)
    title_id = str(max_id + 4)
    new_ids = [shape_id, style_id, caption_id, title_id]
    
    archives = create_shape_archives(
        shape_id, style_id, caption_id, title_id,
        slide_info['id'], stylesheet_id,
        x, y, width, height, color
    )
    
    slide_info['data']['chunks'][0]['archives'].extend(archives)
    update_slide(slide_info['data'], shape_id)
    slide_info['path'].write_text(yaml.dump(slide_info['data'], default_flow_style=False,
                                             allow_unicode=True, sort_keys=False, width=1000000))
    
    update_metadata(unpacked_dir, slide_info['id'], new_ids, stylesheet_id)
    print("✓ Shape added successfully!")


def main():
    parser = argparse.ArgumentParser(description='Add a colored rectangle to a Keynote slide')
    parser.add_argument('unpacked_dir', help='Path to unpacked Keynote directory')
    parser.add_argument('--x', type=float, default=100, help='X position')
    parser.add_argument('--y', type=float, default=100, help='Y position')
    parser.add_argument('--width', type=float, default=200, help='Width')
    parser.add_argument('--height', type=float, default=100, help='Height')
    parser.add_argument('--color', default='blue', help='Color: hex (#FF0000), rgb (1,0,0), or name (red)')
    
    args = parser.parse_args()
    add_shape(args.unpacked_dir, args.x, args.y, args.width, args.height, args.color)


if __name__ == '__main__':
    main()
