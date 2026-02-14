#!/usr/bin/env python3
"""
Add an image to a Keynote presentation.

Usage:
    python add_image.py <unpacked_dir> --image /path/to/image.jpg [options]

Options:
    --x, --y           Position (default: 200, 200)
    --width, --height  Size (default: auto from image)

Example:
    python tools/add_image.py ./unpacked --image photo.jpg --x 100 --y 100 --width 400
"""

import argparse
import hashlib
import base64
import copy
import random
import shutil
import yaml
from pathlib import Path
from PIL import Image


def generate_uuid():
    """Generate a random UUID pair."""
    return {
        'lower': str(random.getrandbits(64)),
        'upper': str(random.getrandbits(64))
    }


def opacity_value(value: str) -> float:
    """Validate opacity argument (0.0 to 1.0)."""
    opacity = float(value)
    if opacity < 0.0 or opacity > 1.0:
        raise argparse.ArgumentTypeError("opacity must be between 0.0 and 1.0")
    return opacity


def get_image_info(image_path: Path) -> dict:
    """Get image dimensions and digest."""
    with Image.open(image_path) as img:
        width, height = img.size
    
    # Calculate digest (base64 of SHA-1)
    with open(image_path, 'rb') as f:
        digest = base64.b64encode(hashlib.sha1(f.read()).digest()).decode()
    
    return {
        'width': width,
        'height': height,
        'digest': digest,
        'suffix': image_path.suffix.lower()
    }


def find_max_id(unpacked_dir: Path) -> int:
    """Find the maximum archive ID."""
    max_id = 0
    for yaml_file in unpacked_dir.glob("Index/*.yaml"):
        data = yaml.safe_load(yaml_file.read_text())
        for chunk in data.get('chunks', []):
            for arch in chunk.get('archives', []):
                aid = int(arch['header'].get('identifier', 0))
                max_id = max(max_id, aid)
    return max_id


def find_media_style_id(unpacked_dir: Path) -> str:
    """Find a MediaStyleArchive ID from the stylesheet."""
    stylesheet_path = unpacked_dir / "Index/DocumentStylesheet.iwa.yaml"
    stylesheet = yaml.safe_load(stylesheet_path.read_text())
    
    for chunk in stylesheet.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'TSD.MediaStyleArchive':
                    return arch['header'].get('identifier')
    return None


def find_stylesheet_archive_by_id(unpacked_dir: Path, archive_id: str) -> dict:
    """Find an archive in DocumentStylesheet by ID."""
    stylesheet_path = unpacked_dir / "Index/DocumentStylesheet.iwa.yaml"
    stylesheet = yaml.safe_load(stylesheet_path.read_text())

    for chunk in stylesheet.get('chunks', []):
        for arch in chunk.get('archives', []):
            if arch.get('header', {}).get('identifier') == archive_id:
                return copy.deepcopy(arch)
    return None


def create_media_style_opacity_override(base_style_archive: dict, new_style_id: str,
                                        opacity: float) -> dict:
    """Clone a media style archive and override opacity."""
    style_archive = copy.deepcopy(base_style_archive)
    style_archive['header']['identifier'] = new_style_id

    if not style_archive.get('objects'):
        return style_archive

    style_obj = style_archive['objects'][0]
    media_props = style_obj.setdefault('mediaProperties', {})
    had_opacity = 'opacity' in media_props
    media_props['opacity'] = opacity
    if not had_opacity:
        style_obj['overrideCount'] = style_obj.get('overrideCount', 0) + 1

    return style_archive


def find_stylesheet_id(unpacked_dir: Path) -> str:
    """Find the stylesheet ID."""
    stylesheet_path = unpacked_dir / "Index/DocumentStylesheet.iwa.yaml"
    stylesheet = yaml.safe_load(stylesheet_path.read_text())
    
    for chunk in stylesheet.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'TSS.StylesheetArchive':
                    return arch['header'].get('identifier')
    return None


def find_slide_info(unpacked_dir: Path) -> dict:
    """Find the main slide file."""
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


def copy_image_to_data(unpacked_dir: Path, image_path: Path, data_id: str) -> str:
    """Copy image to Data folder with proper naming."""
    data_dir = unpacked_dir / "Data"
    data_dir.mkdir(exist_ok=True)
    
    # Name format: originalname-{data_id}.ext
    dest_name = f"{image_path.stem}-{data_id}{image_path.suffix}"
    dest_path = data_dir / dest_name
    shutil.copy2(image_path, dest_path)
    
    return dest_name


def register_image_data(unpacked_dir: Path, data_id: str, image_info: dict, filename: str) -> None:
    """Register the image in Metadata.iwa datas array."""
    metadata_path = unpacked_dir / "Index/Metadata.iwa.yaml"
    metadata = yaml.safe_load(metadata_path.read_text())
    
    for chunk in metadata.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'TSP.PackageMetadata':
                    if 'datas' not in obj:
                        obj['datas'] = []
                    
                    obj['datas'].append({
                        'attributes': {
                            '[TSD.ImageDataAttributes.image_data_attributes]': {
                                'pixelSize': {
                                    'height': float(image_info['height']),
                                    'width': float(image_info['width'])
                                },
                                'shouldBeInterpretedAsGenericIfUntagged': False
                            }
                        },
                        'digest': image_info['digest'],
                        'documentResourceLocator': '',
                        'fileName': filename,
                        'identifier': data_id,
                        'preferredFileName': filename
                    })
                    break
    
    metadata_path.write_text(yaml.dump(metadata, default_flow_style=False,
                                        allow_unicode=True, sort_keys=False, width=1000000))


def create_image_archive(image_id: str, caption_id: str, title_id: str,
                        data_id: str, slide_id: str, style_id: str,
                        x: float, y: float, width: float, height: float,
                        orig_width: float, orig_height: float,
                        angle: float = 0.0) -> list:
    """Create ImageArchive structure."""
    
    # Caption standin
    caption = {
        'header': {
            '_pbtype': 'TSP.ArchiveInfo',
            'identifier': caption_id,
            'messageInfos': [{'type': 3097, 'version': [10, 1, 0]}]
        },
        'objects': [{'_pbtype': 'TSD.StandinCaptionArchive'}]
    }
    
    # Title standin
    title = {
        'header': {
            '_pbtype': 'TSP.ArchiveInfo',
            'identifier': title_id,
            'messageInfos': [{'type': 3097, 'version': [10, 1, 0]}]
        },
        'objects': [{'_pbtype': 'TSD.StandinCaptionArchive'}]
    }
    
    # ImageArchive
    image = {
        'header': {
            '_pbtype': 'TSP.ArchiveInfo',
            'identifier': image_id,
            'messageInfos': [{
                'dataReferences': [data_id],
                'objectReferences': [caption_id, title_id, style_id],
                'type': 3005,
                'version': [1, 0, 5]
            }]
        },
        'objects': [{
            '_pbtype': 'TSD.ImageArchive',
            'data': {'identifier': data_id},
            'flags': 0,
            'naturalSize': {'height': orig_height, 'width': orig_width},
            'originalSize': {'height': orig_height, 'width': orig_width},
            'style': {'identifier': style_id},
            'super': {
                'aspectRatioLocked': True,
                'caption': {'identifier': caption_id},
                'captionHidden': False,
                'geometry': {
                    'angle': angle,
                    'flags': 3,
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
    
    return [caption, title, image]


def update_slide(slide_data: dict, image_id: str) -> None:
    """Add the image to slide's ownedDrawables."""
    for chunk in slide_data.get('chunks', []):
        for arch in chunk.get('archives', []):
            for obj in arch.get('objects', []):
                if obj.get('_pbtype') == 'KN.SlideArchive':
                    if 'ownedDrawables' not in obj:
                        obj['ownedDrawables'] = []
                    obj['ownedDrawables'].append({'identifier': image_id})
                    
                    if 'drawablesZOrder' not in obj:
                        obj['drawablesZOrder'] = []
                    obj['drawablesZOrder'].append({'identifier': image_id})
                    
                    msg_info = arch['header']['messageInfos'][0]
                    if 'objectReferences' not in msg_info:
                        msg_info['objectReferences'] = []
                    msg_info['objectReferences'].append(image_id)
                    return


def update_metadata_refs(unpacked_dir: Path, slide_id: str, new_ids: list, 
                         style_id: str, stylesheet_id: str,
                         add_style_external_ref: bool = True) -> None:
    """Update Metadata with UUIDs and external refs."""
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
                                    'identifier': new_id,
                                    'uuid': generate_uuid()
                                })
                            
                            if 'externalReferences' not in comp:
                                comp['externalReferences'] = []
                            if add_style_external_ref:
                                ref = {
                                    'componentIdentifier': stylesheet_id,
                                    'objectIdentifier': style_id
                                }
                                if ref not in comp['externalReferences']:
                                    comp['externalReferences'].append(ref)
                            break
    
    metadata_path.write_text(yaml.dump(metadata, default_flow_style=False,
                                        allow_unicode=True, sort_keys=False, width=1000000))


def add_image(unpacked_dir: str, image_path: str, x: float = 200, y: float = 200,
              width: float = None, height: float = None,
              opacity: float = 1.0, angle: float = 0.0) -> None:
    """Add an image to an unpacked Keynote presentation."""
    unpacked_dir = Path(unpacked_dir)
    image_path = Path(image_path)
    
    if not image_path.exists():
        raise FileNotFoundError(f"Image not found: {image_path}")
    
    print(f"Adding image to {unpacked_dir}")
    print(f"  Image: {image_path}")
    
    # Get image info
    image_info = get_image_info(image_path)
    print(f"  Original size: {image_info['width']}x{image_info['height']}")
    
    # Calculate display size (maintain aspect ratio)
    if width is None and height is None:
        width = min(image_info['width'], 800)  # Cap at 800px
        height = width * image_info['height'] / image_info['width']
    elif width is None:
        width = height * image_info['width'] / image_info['height']
    elif height is None:
        height = width * image_info['height'] / image_info['width']
    
    print(f"  Display size: {width:.0f}x{height:.0f}")
    print(f"  Position: ({x}, {y})")
    print(f"  Opacity: {opacity:.2f}")
    print(f"  Angle: {angle:.2f}°")
    
    # Find required IDs
    style_id = find_media_style_id(unpacked_dir)
    stylesheet_id = find_stylesheet_id(unpacked_dir)
    slide_info = find_slide_info(unpacked_dir)
    
    if not slide_info:
        raise ValueError("Could not find slide")
    
    # Generate new IDs
    max_id = find_max_id(unpacked_dir)
    style_override_archive = None
    style_for_image = style_id
    add_style_external_ref = True
    if opacity != 1.0:
        style_override_id = str(max_id + 1)
        max_id += 1
        base_style_archive = find_stylesheet_archive_by_id(unpacked_dir, style_id)
        if not base_style_archive:
            raise ValueError(f"Could not find media style archive {style_id} in stylesheet")
        style_override_archive = create_media_style_opacity_override(
            base_style_archive, style_override_id, opacity
        )
        style_for_image = style_override_id
        add_style_external_ref = False

    data_id = str(max_id + 1)
    image_id = str(max_id + 2)
    caption_id = str(max_id + 3)
    title_id = str(max_id + 4)
    new_ids = [image_id, caption_id, title_id]
    if style_override_archive:
        new_ids.insert(0, style_for_image)
    
    # Copy image to Data folder
    dest_filename = copy_image_to_data(unpacked_dir, image_path, data_id)
    print(f"  Copied to Data/{dest_filename}")
    
    # Register image data
    register_image_data(unpacked_dir, data_id, image_info, dest_filename)
    
    # Create archives
    archives = create_image_archive(
        image_id, caption_id, title_id, data_id, slide_info['id'], style_for_image,
        x, y, width, height, image_info['width'], image_info['height'], angle
    )
    if style_override_archive:
        archives.insert(0, style_override_archive)
    
    # Add to slide
    slide_info['data']['chunks'][0]['archives'].extend(archives)
    update_slide(slide_info['data'], image_id)
    slide_info['path'].write_text(yaml.dump(slide_info['data'], default_flow_style=False,
                                             allow_unicode=True, sort_keys=False, width=1000000))
    
    # Update metadata
    update_metadata_refs(
        unpacked_dir, slide_info['id'], new_ids, style_id, stylesheet_id,
        add_style_external_ref
    )
    
    print("✓ Image added successfully!")


def main():
    parser = argparse.ArgumentParser(description='Add an image to a Keynote presentation')
    parser.add_argument('unpacked_dir', help='Path to unpacked Keynote directory')
    parser.add_argument('--image', required=True, help='Path to image file')
    parser.add_argument('--x', type=float, default=200, help='X position')
    parser.add_argument('--y', type=float, default=200, help='Y position')
    parser.add_argument('--width', type=float, default=None, help='Display width')
    parser.add_argument('--height', type=float, default=None, help='Display height')
    parser.add_argument('--opacity', type=opacity_value, default=1.0, help='Opacity (0.0-1.0)')
    parser.add_argument('--angle', '--rotation', dest='angle', type=float, default=0.0,
                        help='Rotation angle in degrees')
    
    args = parser.parse_args()
    add_image(
        args.unpacked_dir, args.image, args.x, args.y,
        args.width, args.height, args.opacity, args.angle
    )


if __name__ == '__main__':
    main()
