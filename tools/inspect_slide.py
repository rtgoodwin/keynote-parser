#!/usr/bin/env python3
"""
Inspect contents of an unpacked Keynote slide.

Usage:
    python inspect_slide.py <unpacked_dir> [--verbose]
"""

import argparse
import yaml
from pathlib import Path
from collections import Counter


def inspect_slide(unpacked_dir: str, verbose: bool = False) -> None:
    unpacked_dir = Path(unpacked_dir)
    
    print(f"Inspecting: {unpacked_dir}\n")
    
    # Count archive types
    type_counts = Counter()
    text_items = []
    images = []
    shapes = []
    tables = []
    
    for yaml_file in sorted(unpacked_dir.glob("Index/*.yaml")):
        data = yaml.safe_load(yaml_file.read_text())
        
        for chunk in data.get('chunks', []):
            for arch in chunk.get('archives', []):
                for obj in arch.get('objects', []):
                    pbtype = obj.get('_pbtype', 'Unknown')
                    type_counts[pbtype] += 1
                    
                    # Collect interesting items
                    if pbtype == 'TSWP.StorageArchive' and obj.get('text'):
                        text = obj['text'][0] if obj['text'] else ''
                        if text.strip():
                            text_items.append({
                                'id': arch['header']['identifier'],
                                'text': text[:80] + ('...' if len(text) > 80 else ''),
                                'file': yaml_file.name
                            })
                    
                    if pbtype == 'TSD.ImageArchive':
                        geo = obj.get('super', {}).get('geometry', {})
                        images.append({
                            'id': arch['header']['identifier'],
                            'size': geo.get('size', {}),
                            'pos': geo.get('position', {})
                        })
                    
                    if pbtype == 'TST.TableInfoArchive':
                        tables.append({
                            'id': arch['header']['identifier'],
                            'file': yaml_file.name
                        })
    
    # Print summary
    print("=" * 60)
    print("SUMMARY")
    print("=" * 60)
    print(f"Text boxes:  {len(text_items)}")
    print(f"Images:      {len(images)}")
    print(f"Tables:      {len(tables)}")
    print(f"Total archives: {sum(type_counts.values())}")
    
    # Print text items
    if text_items:
        print("\n" + "=" * 60)
        print("TEXT CONTENT")
        print("=" * 60)
        for item in text_items:
            print(f"  [{item['id']}] \"{item['text']}\"")
    
    # Print images
    if images:
        print("\n" + "=" * 60)
        print("IMAGES")
        print("=" * 60)
        for img in images:
            size = img['size']
            pos = img['pos']
            print(f"  [{img['id']}] {size.get('width', 0):.0f}x{size.get('height', 0):.0f} at ({pos.get('x', 0):.0f}, {pos.get('y', 0):.0f})")
    
    # Print tables
    if tables:
        print("\n" + "=" * 60)
        print("TABLES")
        print("=" * 60)
        for t in tables:
            print(f"  [{t['id']}] in {t['file']}")
    
    # Verbose: show all archive types
    if verbose:
        print("\n" + "=" * 60)
        print("ALL ARCHIVE TYPES")
        print("=" * 60)
        for pbtype, count in sorted(type_counts.items(), key=lambda x: -x[1]):
            print(f"  {count:4d}  {pbtype}")


def main():
    parser = argparse.ArgumentParser(description='Inspect unpacked Keynote contents')
    parser.add_argument('unpacked_dir', help='Path to unpacked Keynote directory')
    parser.add_argument('-v', '--verbose', action='store_true', help='Show all archive types')
    
    args = parser.parse_args()
    inspect_slide(args.unpacked_dir, args.verbose)


if __name__ == '__main__':
    main()
