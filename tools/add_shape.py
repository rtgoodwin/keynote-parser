#!/usr/bin/env python3
"""
Add shapes to a Keynote slide.

Usage:
    python add_shape.py <unpacked_dir> --type rect --x 100 --y 100 --width 200 --height 100 --color red
    python add_shape.py <unpacked_dir> --type rect --gradient "red,blue" --gradient-angle 45
    python add_shape.py <unpacked_dir> --type oval --x 100 --y 100 --width 200 --height 200 --color blue
    python add_shape.py <unpacked_dir> --type line --x 100 --y 100 --x2 300 --y2 200 --color black
    python add_shape.py <unpacked_dir> --type roundrect --x 100 --y 100 --width 200 --height 100 --radius 20 --color green

Shapes: rect, oval, circle, line, roundrect
Colors: hex (#FF0000), rgb (1,0,0), or names (red, blue, green, etc.)
"""

import argparse
import math
import random
import yaml
from pathlib import Path

# Optional: import layout utils for overlap checking
try:
    from layout_utils import Rect, get_existing_bounds, check_overlaps, check_bounds
    HAS_LAYOUT_UTILS = True
except ImportError:
    HAS_LAYOUT_UTILS = False


def generate_uuid():
    return {'lower': str(random.getrandbits(64)), 'upper': str(random.getrandbits(64))}


def opacity_value(value: str) -> float:
    """Validate opacity argument (0.0 to 1.0)."""
    opacity = float(value)
    if opacity < 0.0 or opacity > 1.0:
        raise argparse.ArgumentTypeError("opacity must be between 0.0 and 1.0")
    return opacity


def parse_color(color_str: str) -> dict:
    """Parse color from hex, rgb, or name."""
    if color_str.startswith('#'):
        hex_color = color_str.lstrip('#')
        r = int(hex_color[0:2], 16) / 255.0
        g = int(hex_color[2:4], 16) / 255.0
        b = int(hex_color[4:6], 16) / 255.0
    elif ',' in color_str:
        parts = color_str.split(',')
        r, g, b = float(parts[0]), float(parts[1]), float(parts[2])
    else:
        colors = {
            'red': (1, 0, 0), 'green': (0, 0.7, 0), 'blue': (0, 0, 1),
            'yellow': (1, 1, 0), 'cyan': (0, 1, 1), 'magenta': (1, 0, 1),
            'white': (1, 1, 1), 'black': (0, 0, 0), 'orange': (1, 0.5, 0),
            'gray': (0.5, 0.5, 0.5), 'purple': (0.5, 0, 0.5),
            'pink': (1, 0.7, 0.7), 'brown': (0.6, 0.3, 0),
        }
        r, g, b = colors.get(color_str.lower(), (0.5, 0.5, 0.5))
    return {'a': 1.0, 'r': r, 'g': g, 'b': b, 'model': 'rgb', 'rgbspace': 'srgb'}


def parse_gradient_colors(gradient_str: str) -> list:
    """Parse comma-separated gradient colors into stop colors."""
    parts = [part.strip() for part in gradient_str.split(',') if part.strip()]
    if len(parts) < 2:
        raise ValueError("gradient requires at least 2 colors (e.g. --gradient 'red,blue')")
    return [parse_color(part) for part in parts]


def build_gradient_fill(stop_colors: list, gradient_type: str, gradient_angle_deg: float,
                        width: float = 100, height: float = 100) -> dict:
    """Build TSD.GradientArchive fill object."""
    count = len(stop_colors)
    stops = []
    for idx, color in enumerate(stop_colors):
        fraction = idx / (count - 1)
        stops.append({'color': color, 'fraction': fraction, 'inflection': 0.5})

    gradient = {
        'advancedGradient': False,
        'opacity': 1.0,
        'stops': stops,
        'type': 'Linear' if gradient_type == 'linear' else 'Radial',
    }
    if gradient_type == 'linear':
        gradient['anglegradient'] = {'gradientangle': math.radians(gradient_angle_deg)}
    else:
        # Radial needs transformgradient with center point
        gradient['transformgradient'] = {
            'start': {'x': width / 2, 'y': height / 2},
            'end': {'x': width, 'y': height / 2},
            'baseNaturalSize': {'width': width, 'height': height}
        }

    return {'gradient': gradient}


def make_rect_path(width: float, height: float) -> list:
    """Create rectangle path elements."""
    return [
        {'points': [{'x': 0.0, 'y': 0.0}], 'type': 'moveTo'},
        {'points': [{'x': width, 'y': 0.0}], 'type': 'lineTo'},
        {'points': [{'x': width, 'y': height}], 'type': 'lineTo'},
        {'points': [{'x': 0.0, 'y': height}], 'type': 'lineTo'},
        {'type': 'closeSubpath'}
    ]


def make_oval_path(width: float, height: float) -> list:
    """Create oval/ellipse path using cubic bezier curves."""
    # Magic number for circular bezier approximation: 0.552284749831
    k = 0.552284749831
    cx, cy = width / 2, height / 2
    rx, ry = width / 2, height / 2
    
    return [
        {'points': [{'x': cx, 'y': 0.0}], 'type': 'moveTo'},
        # Top-right quadrant
        {'points': [
            {'x': cx + rx * k, 'y': 0.0},
            {'x': width, 'y': cy - ry * k},
            {'x': width, 'y': cy}
        ], 'type': 'curveTo'},
        # Bottom-right quadrant
        {'points': [
            {'x': width, 'y': cy + ry * k},
            {'x': cx + rx * k, 'y': height},
            {'x': cx, 'y': height}
        ], 'type': 'curveTo'},
        # Bottom-left quadrant
        {'points': [
            {'x': cx - rx * k, 'y': height},
            {'x': 0.0, 'y': cy + ry * k},
            {'x': 0.0, 'y': cy}
        ], 'type': 'curveTo'},
        # Top-left quadrant
        {'points': [
            {'x': 0.0, 'y': cy - ry * k},
            {'x': cx - rx * k, 'y': 0.0},
            {'x': cx, 'y': 0.0}
        ], 'type': 'curveTo'},
        {'type': 'closeSubpath'}
    ]


def make_line_path(x2: float, y2: float) -> list:
    """Create line path (from origin to x2,y2)."""
    return [
        {'points': [{'x': 0.0, 'y': 0.0}], 'type': 'moveTo'},
        {'points': [{'x': x2, 'y': y2}], 'type': 'lineTo'},
    ]


def make_roundrect_path(width: float, height: float, radius: float) -> list:
    """Create rounded rectangle path."""
    r = min(radius, width / 2, height / 2)
    k = 0.552284749831  # Bezier constant for quarter circle
    
    return [
        {'points': [{'x': r, 'y': 0.0}], 'type': 'moveTo'},
        # Top edge
        {'points': [{'x': width - r, 'y': 0.0}], 'type': 'lineTo'},
        # Top-right corner
        {'points': [
            {'x': width - r + r * k, 'y': 0.0},
            {'x': width, 'y': r - r * k},
            {'x': width, 'y': r}
        ], 'type': 'curveTo'},
        # Right edge
        {'points': [{'x': width, 'y': height - r}], 'type': 'lineTo'},
        # Bottom-right corner
        {'points': [
            {'x': width, 'y': height - r + r * k},
            {'x': width - r + r * k, 'y': height},
            {'x': width - r, 'y': height}
        ], 'type': 'curveTo'},
        # Bottom edge
        {'points': [{'x': r, 'y': height}], 'type': 'lineTo'},
        # Bottom-left corner
        {'points': [
            {'x': r - r * k, 'y': height},
            {'x': 0.0, 'y': height - r + r * k},
            {'x': 0.0, 'y': height - r}
        ], 'type': 'curveTo'},
        # Left edge
        {'points': [{'x': 0.0, 'y': r}], 'type': 'lineTo'},
        # Top-left corner
        {'points': [
            {'x': 0.0, 'y': r - r * k},
            {'x': r - r * k, 'y': 0.0},
            {'x': r, 'y': 0.0}
        ], 'type': 'curveTo'},
        {'type': 'closeSubpath'}
    ]


def make_triangle_path(width: float, height: float) -> list:
    """Create triangle path (pointing up)."""
    return [
        {'points': [{'x': width / 2, 'y': 0.0}], 'type': 'moveTo'},
        {'points': [{'x': width, 'y': height}], 'type': 'lineTo'},
        {'points': [{'x': 0.0, 'y': height}], 'type': 'lineTo'},
        {'type': 'closeSubpath'}
    ]


def make_star_path(width: float, height: float, points: int = 5) -> list:
    """Create star path."""
    cx, cy = width / 2, height / 2
    outer_r = min(width, height) / 2
    inner_r = outer_r * 0.4
    
    elements = []
    for i in range(points * 2):
        angle = (i * math.pi / points) - math.pi / 2
        r = outer_r if i % 2 == 0 else inner_r
        px = cx + r * math.cos(angle)
        py = cy + r * math.sin(angle)
        if i == 0:
            elements.append({'points': [{'x': px, 'y': py}], 'type': 'moveTo'})
        else:
            elements.append({'points': [{'x': px, 'y': py}], 'type': 'lineTo'})
    elements.append({'type': 'closeSubpath'})
    return elements


def make_arrow_path(width: float, height: float) -> list:
    """Create right-pointing arrow."""
    hw = height / 2
    aw = width * 0.6  # Arrow body width
    return [
        {'points': [{'x': 0.0, 'y': hw * 0.5}], 'type': 'moveTo'},
        {'points': [{'x': aw, 'y': hw * 0.5}], 'type': 'lineTo'},
        {'points': [{'x': aw, 'y': 0.0}], 'type': 'lineTo'},
        {'points': [{'x': width, 'y': hw}], 'type': 'lineTo'},
        {'points': [{'x': aw, 'y': height}], 'type': 'lineTo'},
        {'points': [{'x': aw, 'y': hw * 1.5}], 'type': 'lineTo'},
        {'points': [{'x': 0.0, 'y': hw * 1.5}], 'type': 'lineTo'},
        {'type': 'closeSubpath'}
    ]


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
                         path_elements: list, fill: dict,
                         stroke_width: float = 0, stroke_color: dict = None,
                         opacity: float = 1.0, angle: float = 0.0) -> list:
    """Create archives for a shape."""
    if stroke_color is None:
        stroke_color = parse_color('black')

    shape_properties = {
        'fill': fill,
        'stroke': {
            'cap': 'ButtCap', 'join': 'MiterJoin', 'miterLimit': 4.0,
            'width': stroke_width,
            'color': stroke_color,
            'pattern': {'type': 'TSDSolidPattern', 'count': 0, 'phase': 0.0,
                       'pattern': [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]}
        }
    }
    override_count = 2 if stroke_width > 0 else 1
    if opacity != 1.0:
        shape_properties['opacity'] = opacity
        override_count += 1
    
    caption = {
        'header': {'_pbtype': 'TSP.ArchiveInfo', 'identifier': caption_id,
                   'messageInfos': [{'type': 3097, 'version': [10, 1, 0]}]},
        'objects': [{'_pbtype': 'TSD.StandinCaptionArchive'}]
    }
    
    title = {
        'header': {'_pbtype': 'TSP.ArchiveInfo', 'identifier': title_id,
                   'messageInfos': [{'type': 3097, 'version': [10, 1, 0]}]},
        'objects': [{'_pbtype': 'TSD.StandinCaptionArchive'}]
    }
    
    style = {
        'header': {'_pbtype': 'TSP.ArchiveInfo', 'identifier': style_id,
                   'messageInfos': [{'type': 3015, 'version': [1, 0, 5]}]},
        'objects': [{
            '_pbtype': 'TSD.ShapeStyleArchive',
            'overrideCount': override_count,
            'shapeProperties': shape_properties,
            'super': {'stylesheet': {'identifier': stylesheet_id}}
        }]
    }
    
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
                    'path': {'elements': path_elements}
                },
                'horizontalFlip': False, 'verticalFlip': False
            },
            'style': {'identifier': style_id},
            'super': {
                'aspectRatioLocked': False,
                'caption': {'identifier': caption_id},
                'captionHidden': False,
                'geometry': {
                    'angle': angle, 'flags': 3,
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


def update_metadata(unpacked_dir: Path, slide_id: str, new_ids: list) -> None:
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


def add_shape(unpacked_dir: str, shape_type: str, x: float, y: float, 
              width: float, height: float, color_str: str = 'blue',
              gradient: str = None, gradient_type: str = 'linear', gradient_angle: float = 0.0,
              x2: float = None, y2: float = None, radius: float = 20,
              stroke_width: float = 0.0, stroke_color_str: str = 'black',
              opacity: float = 1.0, angle: float = 0.0) -> None:
    unpacked_dir = Path(unpacked_dir)
    color = parse_color(color_str)
    gradient_colors = parse_gradient_colors(gradient) if gradient else None
    fill = build_gradient_fill(gradient_colors, gradient_type, gradient_angle, width, height) if gradient_colors else {'color': color}
    stroke_color = parse_color(stroke_color_str)
    
    # Build path based on shape type
    shape_type = shape_type.lower()
    if shape_type == 'rect' or shape_type == 'rectangle':
        path_elements = make_rect_path(width, height)
    elif shape_type == 'oval' or shape_type == 'ellipse':
        path_elements = make_oval_path(width, height)
    elif shape_type == 'circle':
        # Force square for circle
        size = min(width, height)
        width = height = size
        path_elements = make_oval_path(size, size)
    elif shape_type == 'line':
        # Line from (x,y) to (x2,y2)
        lw = (x2 or width) - 0  # Relative coords
        lh = (y2 or height) - 0
        width = abs(lw) or 1
        height = abs(lh) or 1
        path_elements = make_line_path(lw, lh)
    elif shape_type == 'roundrect' or shape_type == 'roundedrect':
        path_elements = make_roundrect_path(width, height, radius)
    elif shape_type == 'triangle':
        path_elements = make_triangle_path(width, height)
    elif shape_type == 'star':
        path_elements = make_star_path(width, height)
    elif shape_type == 'arrow':
        path_elements = make_arrow_path(width, height)
    else:
        print(f"Unknown shape type: {shape_type}")
        print("Available: rect, oval, circle, line, roundrect, triangle, star, arrow")
        return
    
    print(f"Adding {shape_type} to {unpacked_dir}")
    print(f"  Position: ({x}, {y}), Size: {width:.0f}x{height:.0f}")
    if gradient_colors:
        print(f"  Gradient: {len(gradient_colors)} stops ({gradient_type}, angle={gradient_angle:.2f}°)")
    else:
        print(f"  Color: RGB({color['r']:.2f}, {color['g']:.2f}, {color['b']:.2f})")
    print(f"  Stroke width: {stroke_width}")
    print(f"  Stroke color: RGB({stroke_color['r']:.2f}, {stroke_color['g']:.2f}, {stroke_color['b']:.2f})")
    print(f"  Opacity: {opacity:.2f}")
    print(f"  Angle: {angle:.2f}°")
    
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
        x, y, width, height, path_elements, fill, stroke_width, stroke_color, opacity, angle
    )
    
    slide_info['data']['chunks'][0]['archives'].extend(archives)
    update_slide(slide_info['data'], shape_id)
    slide_info['path'].write_text(yaml.dump(slide_info['data'], default_flow_style=False,
                                             allow_unicode=True, sort_keys=False, width=1000000))
    
    update_metadata(unpacked_dir, slide_info['id'], new_ids)
    print("✓ Shape added successfully!")


def main():
    parser = argparse.ArgumentParser(
        description='Add shapes to a Keynote slide',
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Shape types:
  rect, rectangle    - Rectangle
  oval, ellipse      - Oval/ellipse  
  circle             - Circle (width=height)
  line               - Line (use --x2, --y2 for endpoint)
  roundrect          - Rounded rectangle (use --radius)
  triangle           - Triangle pointing up
  star               - 5-pointed star
  arrow              - Right-pointing arrow
        """
    )
    parser.add_argument('unpacked_dir', help='Path to unpacked Keynote directory')
    parser.add_argument('--type', '-t', default='rect', help='Shape type')
    parser.add_argument('--x', type=float, default=100, help='X position')
    parser.add_argument('--y', type=float, default=100, help='Y position')
    parser.add_argument('--width', '-w', type=float, default=200, help='Width')
    parser.add_argument('--height', '-H', type=float, default=100, help='Height')
    parser.add_argument('--x2', type=float, help='Line end X (for line type)')
    parser.add_argument('--y2', type=float, help='Line end Y (for line type)')
    parser.add_argument('--radius', '-r', type=float, default=20, help='Corner radius (for roundrect)')
    parser.add_argument('--color', '-c', default='blue', help='Fill color')
    parser.add_argument('--gradient', default=None, help='Gradient colors, e.g. "red,blue" or "red,yellow,blue"')
    parser.add_argument('--gradient-type', choices=['linear', 'radial'], default='linear',
                        help='Gradient type (default: linear)')
    parser.add_argument('--gradient-angle', type=float, default=0.0,
                        help='Linear gradient angle in degrees')
    parser.add_argument('--stroke-width', type=float, default=0.0, help='Stroke width (0 disables visible border)')
    parser.add_argument('--stroke-color', default='black', help='Stroke color')
    parser.add_argument('--opacity', type=opacity_value, default=1.0, help='Opacity (0.0-1.0)')
    parser.add_argument('--angle', '--rotation', dest='angle', type=float, default=0.0,
                        help='Rotation angle in degrees')
    
    args = parser.parse_args()
    add_shape(args.unpacked_dir, args.type, args.x, args.y, args.width, args.height,
              args.color, args.gradient, args.gradient_type, args.gradient_angle,
              args.x2, args.y2, args.radius,
              args.stroke_width, args.stroke_color, args.opacity, args.angle)


if __name__ == '__main__':
    main()
