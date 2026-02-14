#!/usr/bin/env python3
"""
Add a text box to a Keynote presentation.

Usage:
    python add_text_box.py <unpacked_dir> --text "Hello World" [options]

Options:
    --x, --y           Position (default: 200, 300)
    --width, --height  Size (default: 400, 100)
    --style            Style preset: title, heading, body, caption, small
                       Or a style ID like "4060464"

Examples:
    python tools/add_text_box.py ./unpacked --text "Big Title" --style title
    python tools/add_text_box.py ./unpacked --text "Body text" --style body
    python tools/add_text_box.py ./unpacked --text "Custom" --style 4060472
"""

import argparse
import random
import yaml
from pathlib import Path

# Style presets mapped to paragraph style IDs
# Based on Basic White theme styles
STYLE_PRESETS = {
    'title': {
        'para': '4060465',   # HelveticaNeue-Bold 85pt
        'desc': 'Large bold title'
    },
    'heading': {
        'para': '4060475',   # HelveticaNeue-Bold 36pt
        'desc': 'Section heading'
    },
    'body': {
        'para': '4061022',   # HelveticaNeue 24pt
        'desc': 'Regular body text'
    },
    'caption': {
        'para': '4061756',   # HelveticaNeue 13pt
        'desc': 'Small caption text'
    },
    'small': {
        'para': '4060521',   # HelveticaNeue 12pt
        'desc': 'Smallest text'
    },
    'huge': {
        'para': '4060471',   # HelveticaNeue-Bold 250pt
        'desc': 'Massive display text'
    }
}


def generate_uuid():
    """Generate a random UUID pair (128-bit as two 64-bit ints)."""
    return {
        'lower': str(random.getrandbits(64)),
        'upper': str(random.getrandbits(64))
    }


def find_max_id(unpacked_dir: Path) -> int:
    """Find the maximum archive ID in the presentation."""
    max_id = 0
    for yaml_file in unpacked_dir.glob("Index/*.yaml"):
        data = yaml.safe_load(yaml_file.read_text())
        for chunk in data.get('chunks', []):
            for arch in chunk.get('archives', []):
                aid = int(arch['header'].get('identifier', 0))
                max_id = max(max_id, aid)
    return max_id


def find_style_ids(unpacked_dir: Path, para_style_override: str = None) -> dict:
    """Find required style IDs from the stylesheet."""
    stylesheet_path = unpacked_dir / "Index/DocumentStylesheet.iwa.yaml"
    stylesheet = yaml.safe_load(stylesheet_path.read_text())
    
    result = {
        'paragraph_style': para_style_override,
        'list_style': None,
        'shape_style': None,
        'stylesheet': None
    }
    
    for chunk in stylesheet.get('chunks', []):
        for arch in chunk.get('archives', []):
            aid = arch['header'].get('identifier')
            for obj in arch.get('objects', []):
                pbtype = obj.get('_pbtype', '')
                if 'ParagraphStyleArchive' in pbtype and not result['paragraph_style']:
                    result['paragraph_style'] = aid
                if 'ListStyleArchive' in pbtype and not result['list_style']:
                    result['list_style'] = aid
                if 'ShapeStyleArchive' in pbtype and not result['shape_style']:
                    result['shape_style'] = aid
                if pbtype == 'TSS.StylesheetArchive' and not result['stylesheet']:
                    result['stylesheet'] = aid
    
    return result


def find_slide_info(unpacked_dir: Path) -> dict:
    """Find the main slide file and its archive ID."""
    for yaml_file in unpacked_dir.glob("Index/Slide-*.yaml"):
        data = yaml.safe_load(yaml_file.read_text())
        for chunk in data.get('chunks', []):
            for arch in chunk.get('archives', []):
                for obj in arch.get('objects', []):
                    if obj.get('_pbtype') == 'KN.SlideArchive':
                        return {
                            'path': yaml_file,
                            'id': arch['header'].get('identifier'),
                            'data': data
                        }
    return None


def create_text_box_archives(text: str, x: float, y: float, width: float, height: float,
                             storage_id: str, shape_id: str, caption_id: str, title_id: str,
                             slide_id: str, styles: dict) -> list:
    """Create the archive structures for a text box."""
    
    # StorageArchive - contains the text
    storage = {
        'header': {
            '_pbtype': 'TSP.ArchiveInfo',
            'identifier': storage_id,
            'messageInfos': [{
                'objectReferences': [styles['paragraph_style'], styles['list_style']],
                'type': 2001,
                'version': [1, 0, 5]
            }]
        },
        'objects': [{
            '_pbtype': 'TSWP.StorageArchive',
            'inDocument': True,
            'styleSheet': {'identifier': styles['stylesheet']},
            'tableDropCapStyle': {'entries': [{'characterIndex': 0}]},
            'tableLanguage': {'entries': [{'characterIndex': 0, 'object': 'en'}]},
            'tableListStyle': {'entries': [{'characterIndex': 0, 'object': {'identifier': styles['list_style']}}]},
            'tableParaBidi': {'entries': [{'characterIndex': 0, 'first': 0, 'second': 0}]},
            'tableParaData': {'entries': [{'characterIndex': 0, 'first': 0, 'second': 0}]},
            'tableParaStarts': {'entries': [{'characterIndex': 0, 'first': 0, 'second': 0}]},
            'tableParaStyle': {'entries': [{'characterIndex': 0, 'object': {'identifier': styles['paragraph_style']}}]},
            'text': [text]
        }]
    }
    
    # StandinCaptionArchive for caption
    caption = {
        'header': {
            '_pbtype': 'TSP.ArchiveInfo',
            'identifier': caption_id,
            'messageInfos': [{'type': 3097, 'version': [10, 1, 0]}]
        },
        'objects': [{'_pbtype': 'TSD.StandinCaptionArchive'}]
    }
    
    # StandinCaptionArchive for title
    title = {
        'header': {
            '_pbtype': 'TSP.ArchiveInfo',
            'identifier': title_id,
            'messageInfos': [{'type': 3097, 'version': [10, 1, 0]}]
        },
        'objects': [{'_pbtype': 'TSD.StandinCaptionArchive'}]
    }
    
    # ShapeInfoArchive - the text box container
    shape = {
        'header': {
            '_pbtype': 'TSP.ArchiveInfo',
            'identifier': shape_id,
            'messageInfos': [{
                'fieldInfos': [
                    {'path': {'path': [6]}, 'unknownFieldRule': 'IgnoreAndPreserve'},
                    {'path': {'path': [1, 1, 12]}, 'unknownFieldRule': 'IgnoreAndPreserve'},
                    {'path': {'path': [1, 1, 13]}, 'unknownFieldRule': 'IgnoreAndPreserve'}
                ],
                'objectReferences': [caption_id, title_id, styles['shape_style'], storage_id],
                'type': 2011,
                'version': [1, 0, 5]
            }]
        },
        'objects': [{
            '_pbtype': 'TSWP.ShapeInfoArchive',
            'deprecatedStorage': {'identifier': storage_id},
            'isTextBox': True,
            'ownedStorage': {'identifier': storage_id},
            'super': {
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
                    'horizontalFlip': False,
                    'verticalFlip': False
                },
                'strokePatternOffsetDistance': 0.0,
                'style': {'identifier': styles['shape_style']},
                'super': {
                    'aspectRatioLocked': False,
                    'caption': {'identifier': caption_id},
                    'captionHidden': False,
                    'geometry': {
                        'angle': 0.0,
                        'flags': 3,
                        'position': {'x': x, 'y': y},
                        'size': {'height': height, 'width': width}
                    },
                    'locked': False,
                    'parent': {'identifier': slide_id},
                    'title': {'identifier': title_id},
                    'titleHidden': False
                }
            }
        }]
    }
    
    return [storage, caption, title, shape]


def update_slide(slide_data: dict, shape_id: str) -> None:
    """Add the shape to the slide's ownedDrawables."""
    for chunk in slide_data.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'KN.SlideArchive':
                    # Add to ownedDrawables
                    if 'ownedDrawables' not in obj:
                        obj['ownedDrawables'] = []
                    obj['ownedDrawables'].append({'identifier': shape_id})
                    
                    # Add to drawablesZOrder
                    if 'drawablesZOrder' not in obj:
                        obj['drawablesZOrder'] = []
                    obj['drawablesZOrder'].append({'identifier': shape_id})
                    
                    # Update header objectReferences
                    msg_info = arch['header']['messageInfos'][0]
                    if 'objectReferences' not in msg_info:
                        msg_info['objectReferences'] = []
                    msg_info['objectReferences'].append(shape_id)
                    return


def update_metadata(unpacked_dir: Path, slide_id: str, new_ids: list, styles: dict) -> None:
    """Update Metadata.iwa with UUIDs and external references."""
    metadata_path = unpacked_dir / "Index/Metadata.iwa.yaml"
    metadata = yaml.safe_load(metadata_path.read_text())
    
    for chunk in metadata.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'TSP.PackageMetadata':
                    # Update lastObjectIdentifier
                    obj['lastObjectIdentifier'] = max(new_ids)
                    
                    # Find the slide component and add UUIDs + external refs
                    for comp in obj.get('components', []):
                        if comp.get('identifier') == slide_id:
                            # Add UUIDs for new objects
                            if 'objectUuidMapEntries' not in comp:
                                comp['objectUuidMapEntries'] = []
                            for new_id in new_ids:
                                comp['objectUuidMapEntries'].append({
                                    'identifier': new_id,
                                    'uuid': generate_uuid()
                                })
                            
                            # Add external references for styles
                            if 'externalReferences' not in comp:
                                comp['externalReferences'] = []
                            
                            # Add refs to paragraph and list styles
                            for style_id in [styles['paragraph_style'], styles['list_style'], styles['shape_style']]:
                                ref = {
                                    'componentIdentifier': styles['stylesheet'],
                                    'objectIdentifier': style_id
                                }
                                if ref not in comp['externalReferences']:
                                    comp['externalReferences'].append(ref)
                            
                            break
    
    metadata_path.write_text(yaml.dump(metadata, default_flow_style=False, 
                                        allow_unicode=True, sort_keys=False, width=1000000))


def list_styles():
    """Print available style presets."""
    print("Available style presets:\n")
    for name, info in STYLE_PRESETS.items():
        print(f"  {name:12} - {info['desc']} (ID: {info['para']})")
    print("\nOr use a numeric style ID directly (e.g., --style 4060472)")


def add_text_box(unpacked_dir: str, text: str, x: float = 200, y: float = 300,
                 width: float = 400, height: float = 100, style: str = 'body') -> None:
    """Add a text box to an unpacked Keynote presentation."""
    unpacked_dir = Path(unpacked_dir)
    
    # Resolve style
    para_style = None
    if style in STYLE_PRESETS:
        para_style = STYLE_PRESETS[style]['para']
        style_desc = STYLE_PRESETS[style]['desc']
    elif style.isdigit():
        para_style = style
        style_desc = f"Custom style ID {style}"
    else:
        print(f"Unknown style: {style}")
        list_styles()
        return
    
    print(f"Adding text box to {unpacked_dir}")
    print(f"  Text: '{text[:50]}{'...' if len(text) > 50 else ''}'")
    print(f"  Style: {style} ({style_desc})")
    print(f"  Position: ({x}, {y}), Size: {width}x{height}")
    
    # Find style IDs
    styles = find_style_ids(unpacked_dir, para_style)
    
    # Find slide info
    slide_info = find_slide_info(unpacked_dir)
    if not slide_info:
        raise ValueError("Could not find slide in presentation")
    
    # Generate new IDs
    max_id = find_max_id(unpacked_dir)
    storage_id = str(max_id + 1)
    shape_id = str(max_id + 2)
    caption_id = str(max_id + 3)
    title_id = str(max_id + 4)
    new_ids = [storage_id, shape_id, caption_id, title_id]
    
    # Create archives
    archives = create_text_box_archives(
        text, x, y, width, height,
        storage_id, shape_id, caption_id, title_id,
        slide_info['id'], styles
    )
    
    # Add archives to slide file
    slide_info['data']['chunks'][0]['archives'].extend(archives)
    
    # Update slide's ownedDrawables
    update_slide(slide_info['data'], shape_id)
    
    # Save slide
    slide_info['path'].write_text(yaml.dump(slide_info['data'], default_flow_style=False,
                                             allow_unicode=True, sort_keys=False, width=1000000))
    
    # Update Metadata.iwa
    update_metadata(unpacked_dir, slide_info['id'], new_ids, styles)
    
    print("✓ Text box added successfully!")


def main():
    parser = argparse.ArgumentParser(
        description='Add a text box to a Keynote presentation',
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Style presets:
  title    - Large bold (85pt)
  heading  - Section heading (36pt bold)
  body     - Regular text (24pt)
  caption  - Small text (13pt)
  small    - Smallest (12pt)
  huge     - Massive display (250pt)

Or use a numeric style ID from the stylesheet.
        """
    )
    parser.add_argument('unpacked_dir', nargs='?', help='Path to unpacked Keynote directory')
    parser.add_argument('--text', help='Text content for the text box')
    parser.add_argument('--x', type=float, default=200, help='X position (default: 200)')
    parser.add_argument('--y', type=float, default=300, help='Y position (default: 300)')
    parser.add_argument('--width', type=float, default=400, help='Width (default: 400)')
    parser.add_argument('--height', type=float, default=100, help='Height (default: 100)')
    parser.add_argument('--style', default='body', help='Style preset or ID (default: body)')
    parser.add_argument('--list-styles', action='store_true', help='List available style presets')
    
    args = parser.parse_args()
    
    if args.list_styles:
        list_styles()
        return
    
    if not args.unpacked_dir or not args.text:
        parser.print_help()
        return
    
    add_text_box(args.unpacked_dir, args.text, args.x, args.y, args.width, args.height, args.style)


if __name__ == '__main__':
    main()
