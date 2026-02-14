#!/usr/bin/env python3
"""
Prune a Keynote stylesheet to only required styles.

Usage:
    python prune_stylesheet.py <unpacked_dir> [--dry-run]
"""

import yaml
import sys
from pathlib import Path
from collections import defaultdict

def load_yaml(path):
    with open(path) as f:
        return yaml.safe_load(f)

def extract_refs(obj, refs=None):
    """Extract all identifier references from an object."""
    if refs is None:
        refs = set()
    if isinstance(obj, dict):
        if list(obj.keys()) == ['identifier']:
            refs.add(str(obj['identifier']))
        else:
            for v in obj.values():
                extract_refs(v, refs)
    elif isinstance(obj, list):
        for item in obj:
            extract_refs(item, refs)
    return refs

def get_archive_ids_and_types(content):
    """Extract archive IDs and their types from YAML content."""
    result = {}
    for chunk in content.get('chunks', []):
        for arch in chunk.get('archives', []):
            arch_id = str(arch['header'].get('identifier', ''))
            for obj in arch.get('objects', []):
                if '_pbtype' in obj:
                    result[arch_id] = obj['_pbtype']
                    break
    return result

def analyze_stylesheet(unpacked_dir):
    """Analyze which styles are actually needed."""
    unpacked_dir = Path(unpacked_dir)
    
    # Load stylesheet
    stylesheet = load_yaml(unpacked_dir / "Index/DocumentStylesheet.iwa.yaml")
    stylesheet_archives = get_archive_ids_and_types(stylesheet)
    stylesheet_ids = set(stylesheet_archives.keys())
    
    # Build reference graph
    ref_graph = defaultdict(set)
    for chunk in stylesheet.get('chunks', []):
        for arch in chunk.get('archives', []):
            arch_id = str(arch['header'].get('identifier', ''))
            refs = extract_refs(arch)
            refs.discard(arch_id)
            ref_graph[arch_id] = refs
    
    # Find seeds: direct refs from slide and template
    content_refs = set()
    for yaml_file in list(unpacked_dir.glob("Index/Slide*.yaml")) + list(unpacked_dir.glob("Index/TemplateSlide*.yaml")):
        content = load_yaml(yaml_file)
        content_refs.update(extract_refs(content))
    
    # Styles directly referenced by content
    direct_style_refs = content_refs & stylesheet_ids
    
    # Find stylesheet root
    stylesheet_root = None
    for arch_id, arch_type in stylesheet_archives.items():
        if arch_type == 'TSS.StylesheetArchive':
            stylesheet_root = arch_id
            break
    
    # Trace parent chains from direct refs
    required_styles = set([stylesheet_root]) if stylesheet_root else set()
    for style_id in direct_style_refs:
        # Add the style and trace its refs within stylesheet
        queue = [style_id]
        while queue:
            current = queue.pop(0)
            if current in required_styles:
                continue
            if current in stylesheet_ids:
                required_styles.add(current)
                # Add refs that are also in stylesheet (parent styles, etc)
                for ref in ref_graph.get(current, set()):
                    if ref in stylesheet_ids and ref not in required_styles:
                        queue.append(ref)
    
    return {
        'total': len(stylesheet_ids),
        'required': required_styles,
        'prunable': stylesheet_ids - required_styles,
        'archives': stylesheet_archives,
        'root': stylesheet_root
    }

def main():
    if len(sys.argv) < 2:
        print(__doc__)
        sys.exit(1)
    
    unpacked_dir = sys.argv[1]
    analysis = analyze_stylesheet(unpacked_dir)
    
    print(f"=== Stylesheet Analysis ===")
    print(f"Total archives: {analysis['total']}")
    print(f"Required by content: {len(analysis['required'])}")
    print(f"Potentially prunable: {len(analysis['prunable'])}")
    print(f"Potential reduction: {len(analysis['prunable'])/analysis['total']*100:.1f}%")
    
    print(f"\n=== Prunable by type ===")
    type_counts = defaultdict(int)
    for arch_id in analysis['prunable']:
        t = analysis['archives'].get(arch_id, 'UNKNOWN')
        type_counts[t] += 1
    for t, count in sorted(type_counts.items(), key=lambda x: -x[1])[:15]:
        print(f"  {count:3d}  {t}")

if __name__ == "__main__":
    main()
