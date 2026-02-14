#!/usr/bin/env python3
"""
Delete an object from a Keynote slide by archive ID.

Usage:
    python delete_object.py <unpacked_dir> --id 4061977
"""

import argparse
from collections import defaultdict, deque
from pathlib import Path

import yaml


def find_slide(unpacked_dir: Path) -> tuple[Path | None, dict | None, dict | None]:
    """Find slide file and return (path, data, slide_archive_object)."""
    for yaml_file in unpacked_dir.glob("Index/Slide-*.yaml"):
        data = yaml.safe_load(yaml_file.read_text())
        for chunk in data.get("chunks", []):
            for arch in chunk.get("archives", []):
                for obj in arch.get("objects", []):
                    if obj.get("_pbtype") == "KN.SlideArchive":
                        return yaml_file, data, obj
    return None, None, None


def archive_id(archive: dict) -> str | None:
    return archive.get("header", {}).get("identifier")


def object_refs(archive: dict) -> list[str]:
    refs = []
    for msg in archive.get("header", {}).get("messageInfos", []):
        refs.extend(msg.get("objectReferences", []))
    return refs


def build_archive_index(slide_data: dict) -> tuple[dict[str, dict], dict[str, set[str]], dict[str, set[str]]]:
    """
    Return:
    - archive map: id -> archive
    - deps: id -> local archive IDs this archive references
    - rev: local archive ID -> archive IDs that reference it
    """
    archives = {}
    deps = defaultdict(set)
    rev = defaultdict(set)

    for chunk in slide_data.get("chunks", []):
        for arch in chunk.get("archives", []):
            aid = archive_id(arch)
            if aid is not None:
                archives[aid] = arch

    for aid, arch in archives.items():
        for ref in object_refs(arch):
            if ref in archives:
                deps[aid].add(ref)
                rev[ref].add(aid)

    return archives, deps, rev


def compute_delete_set(target_id: str, archives: dict[str, dict], deps: dict[str, set[str]],
                       rev: dict[str, set[str]]) -> set[str]:
    """
    Delete target and local dependencies that are only referenced by deleted archives.
    This avoids deleting shared style/storage archives.
    """
    if target_id not in archives:
        return set()

    to_delete = {target_id}
    queue = deque([target_id])

    while queue:
        current = queue.popleft()
        for dep in deps.get(current, set()):
            if dep in to_delete:
                continue
            # Only delete dependency when every local incoming ref is already in delete set.
            if all(parent in to_delete for parent in rev.get(dep, set())):
                to_delete.add(dep)
                queue.append(dep)

    return to_delete


def remove_from_drawable_lists(slide_obj: dict, target_id: str) -> None:
    if "ownedDrawables" in slide_obj:
        slide_obj["ownedDrawables"] = [
            item for item in slide_obj["ownedDrawables"]
            if item.get("identifier") != target_id
        ]
    if "drawablesZOrder" in slide_obj:
        slide_obj["drawablesZOrder"] = [
            item for item in slide_obj["drawablesZOrder"]
            if item.get("identifier") != target_id
        ]


def clean_message_object_refs(slide_data: dict, deleted_ids: set[str]) -> int:
    """Remove deleted IDs from all header.messageInfos[].objectReferences."""
    removed = 0
    for chunk in slide_data.get("chunks", []):
        for arch in chunk.get("archives", []):
            for msg in arch.get("header", {}).get("messageInfos", []):
                refs = msg.get("objectReferences")
                if not refs:
                    continue
                kept = [ref for ref in refs if ref not in deleted_ids]
                removed += len(refs) - len(kept)
                if kept:
                    msg["objectReferences"] = kept
                else:
                    msg.pop("objectReferences", None)
    return removed


def remove_archives(slide_data: dict, deleted_ids: set[str]) -> int:
    """Remove archives from chunks by ID."""
    removed = 0
    for chunk in slide_data.get("chunks", []):
        archives = chunk.get("archives", [])
        kept = []
        for arch in archives:
            aid = archive_id(arch)
            if aid in deleted_ids:
                removed += 1
            else:
                kept.append(arch)
        chunk["archives"] = kept
    return removed


def delete_object(unpacked_dir: Path, target_id: str) -> None:
    slide_path, slide_data, slide_obj = find_slide(unpacked_dir)
    if not slide_path or slide_data is None or slide_obj is None:
        raise ValueError("No slide found")

    archives, deps, rev = build_archive_index(slide_data)
    delete_ids = compute_delete_set(target_id, archives, deps, rev)
    if not delete_ids:
        print(f"Object {target_id} not found in slide archives")
        return

    remove_from_drawable_lists(slide_obj, target_id)
    removed_refs = clean_message_object_refs(slide_data, delete_ids)
    removed_archives = remove_archives(slide_data, delete_ids)

    slide_path.write_text(
        yaml.dump(
            slide_data,
            default_flow_style=False,
            allow_unicode=True,
            sort_keys=False,
            width=1000000,
        )
    )

    sorted_ids = sorted(delete_ids, key=int)
    print(f"Deleted object {target_id}")
    print(f"  Removed archives: {removed_archives}")
    print(f"  Cleaned objectReferences: {removed_refs}")
    print(f"  IDs removed: {', '.join(sorted_ids)}")


def main() -> None:
    parser = argparse.ArgumentParser(description="Delete an object from a Keynote slide by ID")
    parser.add_argument("unpacked_dir", help="Path to unpacked Keynote directory")
    parser.add_argument("--id", required=True, dest="target_id", help="Archive ID to delete")
    args = parser.parse_args()

    delete_object(Path(args.unpacked_dir), str(args.target_id))


if __name__ == "__main__":
    main()
