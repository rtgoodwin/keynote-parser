#!/usr/bin/env python3
"""
Get drawable bounds for a slide in an unpacked Keynote presentation.

Output format:
[
  {"id": "123", "type": "text/image/shape", "x": 100, "y": 200, "width": 300, "height": 150}
]

Usage:
    python tools/get_bounds.py <unpacked_dir>
    python tools/get_bounds.py <unpacked_dir> --slide 4061487
    python tools/get_bounds.py <unpacked_dir> --slide Slide-4061487
    python tools/get_bounds.py <unpacked_dir> --output bounds.json
"""

import argparse
import json
import sys
from pathlib import Path

import yaml


def resolve_slide_file(unpacked_dir: Path, slide: str | None) -> Path:
    """Resolve target slide YAML path."""
    index_dir = unpacked_dir / "Index"
    if not index_dir.exists():
        raise ValueError(f"Missing Index directory: {index_dir}")

    slide_files = sorted(index_dir.glob("Slide-*.yaml"))
    if not slide_files:
        raise ValueError(f"No slide files found in {index_dir}")

    if slide is None:
        return slide_files[0]

    # 1) direct path
    p = Path(slide)
    if p.exists():
        return p

    # 2) numeric ID
    if slide.isdigit():
        candidate = index_dir / f"Slide-{slide}.iwa.yaml"
        if candidate.exists():
            return candidate

    # 3) normalized token
    token = slide
    if token.endswith(".yaml"):
        candidate = index_dir / token
        if candidate.exists():
            return candidate
    elif token.endswith(".iwa"):
        candidate = index_dir / f"{token}.yaml"
        if candidate.exists():
            return candidate
    elif token.startswith("Slide-"):
        candidate = index_dir / f"{token}.iwa.yaml"
        if candidate.exists():
            return candidate

    # 4) fuzzy match in slide filenames
    matches = [f for f in slide_files if slide in f.name]
    if len(matches) == 1:
        return matches[0]
    if len(matches) > 1:
        raise ValueError(
            f"Slide selector '{slide}' is ambiguous: {[m.name for m in matches]}"
        )

    raise ValueError(
        f"Could not resolve slide '{slide}'. "
        "Try numeric ID (e.g. 4061487) or file token (e.g. Slide-4061487)."
    )


def load_yaml(path: Path) -> dict:
    data = yaml.safe_load(path.read_text(encoding="utf-8"))
    if not isinstance(data, dict):
        return {}
    return data


def build_archive_index(unpacked_dir: Path) -> dict[str, dict]:
    """
    Build map: archive_id -> {"archive": archive, "obj": first_object, "file": filename}.
    """
    index: dict[str, dict] = {}
    for yaml_file in sorted((unpacked_dir / "Index").glob("*.yaml")):
        data = load_yaml(yaml_file)
        for chunk in data.get("chunks", []):
            for archive in chunk.get("archives", []):
                archive_id = str(archive.get("header", {}).get("identifier", ""))
                if not archive_id:
                    continue
                obj = (archive.get("objects") or [{}])[0]
                if archive_id not in index:
                    index[archive_id] = {
                        "archive": archive,
                        "obj": obj,
                        "file": yaml_file.name,
                    }
    return index


def get_slide_archive(slide_data: dict) -> tuple[str, dict]:
    """Return (slide_archive_id, slide_object)."""
    for chunk in slide_data.get("chunks", []):
        for archive in chunk.get("archives", []):
            for obj in archive.get("objects", []):
                if obj.get("_pbtype") == "KN.SlideArchive":
                    return str(archive.get("header", {}).get("identifier", "")), obj
    raise ValueError("Could not find KN.SlideArchive in selected slide file")


def extract_drawable_ids(slide_obj: dict) -> list[str]:
    """Collect drawable IDs preserving z-order first."""
    ids: list[str] = []
    seen: set[str] = set()

    for key in ("drawablesZOrder", "ownedDrawables"):
        for entry in slide_obj.get(key, []) or []:
            if not isinstance(entry, dict):
                continue
            did = str(entry.get("identifier", ""))
            if did and did not in seen:
                ids.append(did)
                seen.add(did)
    return ids


def _get_nested(obj: dict, keys: list[str]):
    cur = obj
    for k in keys:
        if not isinstance(cur, dict):
            return None
        cur = cur.get(k)
    return cur


def find_geometry(obj: dict) -> dict | None:
    """
    Find geometry block with:
      geometry.position.{x,y}
      geometry.size.{width,height}
    """
    candidate_paths = [
        ["super", "super", "super", "geometry"],  # placeholders
        ["super", "super", "geometry"],           # shape text boxes
        ["super", "geometry"],                    # images/tables/media
        ["geometry"],
    ]

    for path in candidate_paths:
        g = _get_nested(obj, path)
        if (
            isinstance(g, dict)
            and isinstance(g.get("position"), dict)
            and isinstance(g.get("size"), dict)
        ):
            return g

    # Fallback recursive scan
    found: dict | None = None

    def walk(node):
        nonlocal found
        if found is not None:
            return
        if isinstance(node, dict):
            if (
                isinstance(node.get("geometry"), dict)
                and isinstance(node["geometry"].get("position"), dict)
                and isinstance(node["geometry"].get("size"), dict)
            ):
                found = node["geometry"]
                return
            for v in node.values():
                walk(v)
        elif isinstance(node, list):
            for v in node:
                walk(v)

    walk(obj)
    return found


def classify_drawable(obj: dict) -> str:
    pbtype = obj.get("_pbtype", "")
    if "ImageArchive" in pbtype or "MovieArchive" in pbtype:
        return "image"
    if pbtype == "TSWP.ShapeInfoArchive":
        return "text" if bool(obj.get("isTextBox")) else "shape"
    if pbtype == "KN.PlaceholderArchive":
        return "text" if bool(obj.get("super", {}).get("isTextBox")) else "shape"
    return "shape"


def to_float(value):
    try:
        return float(value)
    except (TypeError, ValueError):
        return None


def get_bounds(unpacked_dir: Path, slide: str | None) -> list[dict]:
    slide_file = resolve_slide_file(unpacked_dir, slide)
    slide_data = load_yaml(slide_file)
    _, slide_obj = get_slide_archive(slide_data)
    drawable_ids = extract_drawable_ids(slide_obj)

    archive_index = build_archive_index(unpacked_dir)

    output: list[dict] = []
    for did in drawable_ids:
        rec = {
            "id": did,
            "type": "shape",
            "x": None,
            "y": None,
            "width": None,
            "height": None,
        }

        entry = archive_index.get(did)
        if entry is None:
            output.append(rec)
            continue

        obj = entry["obj"] if isinstance(entry["obj"], dict) else {}
        rec["type"] = classify_drawable(obj)

        geometry = find_geometry(obj)
        if geometry is not None:
            pos = geometry.get("position", {})
            size = geometry.get("size", {})
            rec["x"] = to_float(pos.get("x"))
            rec["y"] = to_float(pos.get("y"))
            rec["width"] = to_float(size.get("width"))
            rec["height"] = to_float(size.get("height"))

        output.append(rec)

    return output


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Get drawable bounds for a slide in an unpacked Keynote presentation."
    )
    parser.add_argument("unpacked_dir", help="Path to unpacked Keynote directory")
    parser.add_argument(
        "--slide",
        help=(
            "Optional slide selector. "
            "Examples: 4061487, Slide-4061487, /path/to/Slide-4061487.iwa.yaml"
        ),
    )
    parser.add_argument("--output", help="Optional output JSON file path")
    args = parser.parse_args()

    bounds = get_bounds(Path(args.unpacked_dir), args.slide)

    if args.output:
        out_path = Path(args.output)
        out_path.write_text(json.dumps(bounds, indent=2), encoding="utf-8")
    else:
        json.dump(bounds, sys.stdout, indent=2)
        sys.stdout.write("\n")


if __name__ == "__main__":
    main()
