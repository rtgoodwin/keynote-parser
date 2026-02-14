#!/usr/bin/env python3
"""
Inspect slides in an unpacked Keynote presentation.

Usage:
    python tools/inspect_slides.py <unpacked_dir>
    python tools/inspect_slides.py <unpacked_dir> --json
"""

import argparse
import json
from pathlib import Path
import yaml


def load_yaml(path: Path) -> dict:
    return yaml.safe_load(path.read_text()) or {}


def find_archive_by_id(unpacked_dir: Path, archive_id: str) -> tuple[dict | None, str | None]:
    """Find archive by ID, return (archive_dict, filename)."""
    for yaml_file in (unpacked_dir / "Index").glob("*.yaml"):
        data = load_yaml(yaml_file)
        for chunk in data.get("chunks", []):
            for archive in chunk.get("archives", []):
                if str(archive.get("header", {}).get("identifier")) == str(archive_id):
                    return archive, yaml_file.name
    return None, None


def get_object(archive: dict) -> dict:
    """Get first object from archive."""
    objects = archive.get("objects", [])
    return objects[0] if objects else {}


def inspect_slides(unpacked_dir: Path) -> list[dict]:
    """Analyze slide structure."""
    doc_path = unpacked_dir / "Index" / "Document.iwa.yaml"
    if not doc_path.exists():
        raise ValueError(f"Missing Document.iwa.yaml in {unpacked_dir}")
    
    doc_data = load_yaml(doc_path)
    
    # Find ShowArchive
    show_archive = None
    for chunk in doc_data.get("chunks", []):
        for archive in chunk.get("archives", []):
            obj = get_object(archive)
            if obj.get("_pbtype") == "KN.ShowArchive":
                show_archive = archive
                break
    
    if not show_archive:
        raise ValueError("Could not find KN.ShowArchive")
    
    show_obj = get_object(show_archive)
    slide_tree = show_obj.get("slideTree", {})
    slide_refs = slide_tree.get("slides", [])
    
    slides = []
    for i, ref in enumerate(slide_refs):
        node_id = str(ref.get("identifier", ""))
        
        # Find SlideNodeArchive
        node_archive, node_file = find_archive_by_id(unpacked_dir, node_id)
        if not node_archive:
            slides.append({"index": i, "node_id": node_id, "error": "SlideNodeArchive not found"})
            continue
        
        node_obj = get_object(node_archive)
        slide_ref = node_obj.get("slide", {})
        slide_id = str(slide_ref.get("identifier", ""))
        
        # Find SlideArchive
        slide_archive, slide_file = find_archive_by_id(unpacked_dir, slide_id)
        if not slide_archive:
            slides.append({
                "index": i,
                "node_id": node_id,
                "slide_id": slide_id,
                "error": "SlideArchive not found"
            })
            continue
        
        slide_obj = get_object(slide_archive)
        
        # Count drawables
        drawables = slide_obj.get("drawablesZOrder", [])
        owned = slide_obj.get("ownedDrawables", [])
        
        # Get template info
        template_id = node_obj.get("templateSlideId", {})
        
        slides.append({
            "index": i,
            "node_id": node_id,
            "node_file": node_file,
            "slide_id": slide_id,
            "slide_file": slide_file,
            "drawable_count": len(drawables),
            "owned_count": len(owned),
            "depth": node_obj.get("depth", 0),
            "is_skipped": node_obj.get("isSkipped", False),
            "has_transition": node_obj.get("hasTransition", False),
            "has_builds": node_obj.get("hasBuilds", False),
        })
    
    return slides


def main():
    parser = argparse.ArgumentParser(description="Inspect slides in unpacked Keynote")
    parser.add_argument("unpacked_dir", help="Path to unpacked Keynote directory")
    parser.add_argument("--json", action="store_true", help="Output as JSON")
    args = parser.parse_args()
    
    slides = inspect_slides(Path(args.unpacked_dir))
    
    if args.json:
        print(json.dumps(slides, indent=2))
    else:
        print(f"Found {len(slides)} slide(s):\n")
        for s in slides:
            print(f"Slide {s['index'] + 1}:")
            print(f"  Node ID:    {s.get('node_id', '?')}")
            print(f"  Slide ID:   {s.get('slide_id', '?')}")
            print(f"  File:       {s.get('slide_file', '?')}")
            print(f"  Drawables:  {s.get('drawable_count', 0)}")
            if s.get('is_skipped'):
                print(f"  [SKIPPED]")
            if s.get('has_transition'):
                print(f"  [Has transition]")
            print()


if __name__ == "__main__":
    main()
