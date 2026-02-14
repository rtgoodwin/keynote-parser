#!/usr/bin/env python3
"""
Find and replace text in Keynote StorageArchive objects.

Usage:
    python tools/find_replace_text.py <unpacked_dir> --find "old" --replace "new"
    python tools/find_replace_text.py <unpacked_dir> --find "old" --replace "new" --slide 4061487
    python tools/find_replace_text.py <unpacked_dir> --find "old" --replace "new" --slide Slide-4061487
"""

import argparse
from pathlib import Path
from typing import Iterable

import yaml


def resolve_target_files(unpacked_dir: Path, slide: str | None) -> list[Path]:
    """Resolve Index YAML files to scan."""
    index_dir = unpacked_dir / "Index"
    if not index_dir.exists():
        raise ValueError(f"Missing Index directory: {index_dir}")

    if not slide:
        return sorted(index_dir.glob("*.yaml"))

    candidates: set[Path] = set()

    # 1) Direct path
    slide_path = Path(slide)
    if slide_path.exists():
        candidates.add(slide_path)

    # 2) Numeric slide archive ID, e.g. --slide 4061487
    if slide.isdigit():
        p = index_dir / f"Slide-{slide}.iwa.yaml"
        if p.exists():
            candidates.add(p)

    # 3) Filename pattern fragments, e.g. Slide-4061487, Slide-4061487.iwa.yaml
    normalized = slide
    if normalized.endswith(".yaml"):
        stem = normalized
    elif normalized.endswith(".iwa"):
        stem = f"{normalized}.yaml"
    elif normalized.startswith("Slide-"):
        stem = f"{normalized}.iwa.yaml"
    else:
        stem = normalized

    p = index_dir / stem
    if p.exists():
        candidates.add(p)

    # 4) Fallback contains match against Slide files
    for f in index_dir.glob("Slide-*.yaml"):
        if slide in f.name:
            candidates.add(f)

    if not candidates:
        raise ValueError(
            f"Could not resolve slide '{slide}'. "
            "Try a numeric ID (e.g. 4061487) or file token (e.g. Slide-4061487)."
        )

    return sorted(candidates)


def iter_storage_objects(data: dict) -> Iterable[tuple[dict, dict]]:
    """
    Yield (archive, storage_obj) for each TSWP.StorageArchive in parsed YAML content.
    """
    for chunk in data.get("chunks", []):
        for archive in chunk.get("archives", []):
            for obj in archive.get("objects", []):
                if obj.get("_pbtype") == "TSWP.StorageArchive":
                    yield archive, obj


def replace_in_text_list(text_list: list, find_text: str, replace_text: str) -> tuple[list, int]:
    """
    Replace text inside a StorageArchive `text` list.

    Returns:
      (new_list, replacement_count)
    """
    replacements = 0
    new_text = []
    for entry in text_list:
        if isinstance(entry, str):
            count = entry.count(find_text)
            if count:
                replacements += count
                new_text.append(entry.replace(find_text, replace_text))
            else:
                new_text.append(entry)
        else:
            new_text.append(entry)
    return new_text, replacements


def find_replace_text(unpacked_dir: Path, find_text: str, replace_text: str, slide: str | None) -> None:
    if not find_text:
        raise ValueError("--find must not be empty")

    target_files = resolve_target_files(unpacked_dir, slide)

    files_scanned = 0
    storage_scanned = 0
    storage_changed = 0
    total_replacements = 0
    files_changed = 0

    for yaml_file in target_files:
        files_scanned += 1
        data = yaml.safe_load(yaml_file.read_text(encoding="utf-8"))
        if not isinstance(data, dict):
            continue

        file_changed = False

        for _, storage in iter_storage_objects(data):
            storage_scanned += 1
            text_list = storage.get("text")
            if not isinstance(text_list, list):
                continue

            new_text_list, replacements = replace_in_text_list(text_list, find_text, replace_text)
            if replacements > 0:
                storage["text"] = new_text_list
                storage_changed += 1
                total_replacements += replacements
                file_changed = True

        if file_changed:
            yaml_file.write_text(
                yaml.dump(
                    data,
                    default_flow_style=False,
                    allow_unicode=True,
                    sort_keys=False,
                    width=1000000,
                ),
                encoding="utf-8",
            )
            files_changed += 1

    print(f"Scanned files: {files_scanned}")
    print(f"Scanned StorageArchives: {storage_scanned}")
    print(f"Changed StorageArchives: {storage_changed}")
    print(f"Total replacements: {total_replacements}")
    print(f"Files updated: {files_changed}")


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Find and replace text in Keynote StorageArchive objects."
    )
    parser.add_argument("unpacked_dir", help="Path to unpacked Keynote directory")
    parser.add_argument("--find", required=True, help="Literal text to find")
    parser.add_argument("--replace", required=True, help="Replacement text")
    parser.add_argument(
        "--slide",
        help=(
            "Optional slide filter. Accepts numeric slide ID (e.g. 4061487), "
            "or file token (e.g. Slide-4061487)."
        ),
    )
    args = parser.parse_args()

    find_replace_text(Path(args.unpacked_dir), args.find, args.replace, args.slide)


if __name__ == "__main__":
    main()
