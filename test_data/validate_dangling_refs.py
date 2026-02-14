#!/usr/bin/env python3
"""Validate dangling archive references in unpacked Keynote YAML trees.

This checks references that should point to archive identifiers:
- Archive header objectReferences
- Archive header fieldInfos.objectReferences
- Numeric `{identifier: "..."}` object references in payloads

It also tracks dataReferences from headers so data blobs are not misreported as
dangling archive references.
"""

from __future__ import annotations

import argparse
import re
from collections import defaultdict
from pathlib import Path
from typing import Any

import yaml


NUMERIC_RE = re.compile(r"^\d+$")


def is_numeric_identifier(value: Any) -> bool:
    return isinstance(value, str) and NUMERIC_RE.fullmatch(value) is not None


def walk_identifier_refs(obj: Any, path: str = "") -> list[tuple[str, str]]:
    refs: list[tuple[str, str]] = []
    if isinstance(obj, dict):
        # Only treat canonical object refs as refs; skip style-name identifiers.
        if set(obj.keys()) == {"identifier"} and is_numeric_identifier(obj["identifier"]):
            refs.append((str(obj["identifier"]), path))
            return refs
        for key, value in obj.items():
            child_path = f"{path}.{key}" if path else key
            refs.extend(walk_identifier_refs(value, child_path))
        return refs
    if isinstance(obj, list):
        for index, item in enumerate(obj):
            refs.extend(walk_identifier_refs(item, f"{path}[{index}]"))
    return refs


def parse_tree(root: Path) -> tuple[set[str], set[str], dict[str, list[tuple[str, str]]]]:
    defined_archives: set[str] = set()
    known_data_refs: set[str] = set()
    referenced_archives: dict[str, list[tuple[str, str]]] = defaultdict(list)

    for yaml_file in root.rglob("*.yaml"):
        rel = str(yaml_file.relative_to(root))
        try:
            content = yaml.safe_load(yaml_file.read_text(encoding="utf-8"))
        except Exception:
            continue
        if not isinstance(content, dict):
            continue

        chunks = content.get("chunks", [])
        if not isinstance(chunks, list):
            continue

        for c_idx, chunk in enumerate(chunks):
            archives = chunk.get("archives", []) if isinstance(chunk, dict) else []
            if not isinstance(archives, list):
                continue

            for a_idx, archive in enumerate(archives):
                if not isinstance(archive, dict):
                    continue
                header = archive.get("header", {})
                if not isinstance(header, dict):
                    continue

                archive_id = header.get("identifier")
                if archive_id is not None:
                    defined_archives.add(str(archive_id))

                message_infos = header.get("messageInfos", [])
                if isinstance(message_infos, list):
                    for m_idx, mi in enumerate(message_infos):
                        if not isinstance(mi, dict):
                            continue

                        for ref in mi.get("objectReferences", []) or []:
                            ref_id = str(ref)
                            if is_numeric_identifier(ref_id):
                                referenced_archives[ref_id].append(
                                    (rel, f"chunks[{c_idx}].archives[{a_idx}].header.messageInfos[{m_idx}].objectReferences")
                                )

                        for ref in mi.get("dataReferences", []) or []:
                            ref_id = str(ref)
                            if is_numeric_identifier(ref_id):
                                known_data_refs.add(ref_id)

                        field_infos = mi.get("fieldInfos", [])
                        if isinstance(field_infos, list):
                            for f_idx, fi in enumerate(field_infos):
                                if not isinstance(fi, dict):
                                    continue
                                for ref in fi.get("objectReferences", []) or []:
                                    ref_id = str(ref)
                                    if is_numeric_identifier(ref_id):
                                        referenced_archives[ref_id].append(
                                            (
                                                rel,
                                                "chunks"
                                                f"[{c_idx}].archives[{a_idx}].header.messageInfos[{m_idx}].fieldInfos[{f_idx}].objectReferences",
                                            )
                                        )

                objects = archive.get("objects", [])
                if isinstance(objects, list):
                    for o_idx, obj in enumerate(objects):
                        for ref_id, ref_path in walk_identifier_refs(obj, f"chunks[{c_idx}].archives[{a_idx}].objects[{o_idx}]"):
                            referenced_archives[ref_id].append((rel, ref_path))

    return defined_archives, known_data_refs, referenced_archives


def build_report(root: Path, show_limit: int) -> int:
    defined, data_refs, referenced = parse_tree(root)

    dangling_archive_refs: dict[str, list[tuple[str, str]]] = {}
    dangling_data_refs: dict[str, list[tuple[str, str]]] = {}

    for ref_id, locations in referenced.items():
        if ref_id in defined:
            continue
        if ref_id in data_refs:
            dangling_data_refs[ref_id] = locations
        else:
            dangling_archive_refs[ref_id] = locations

    print(f"Tree: {root}")
    print(f"Defined archive IDs: {len(defined)}")
    print(f"Referenced numeric IDs: {len(referenced)}")
    print(f"Known dataReference IDs: {len(data_refs)}")
    print(f"Dangling archive refs: {len(dangling_archive_refs)}")
    print(f"Dangling data refs: {len(dangling_data_refs)}")

    if dangling_archive_refs:
        print("\n=== Dangling Archive Refs (Top) ===")
        for ref_id, locations in sorted(dangling_archive_refs.items(), key=lambda item: -len(item[1]))[:show_limit]:
            print(f"{ref_id} ({len(locations)} refs)")
            for file_path, ref_path in locations[:3]:
                print(f"  {file_path}: {ref_path}")

    if dangling_data_refs:
        print("\n=== Dangling Data Refs (Top) ===")
        for ref_id, locations in sorted(dangling_data_refs.items(), key=lambda item: -len(item[1]))[:show_limit]:
            print(f"{ref_id} ({len(locations)} refs)")
            for file_path, ref_path in locations[:3]:
                print(f"  {file_path}: {ref_path}")

    return 1 if dangling_archive_refs else 0


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("yaml_dir", type=Path, help="Unpacked directory root (contains Index/*.yaml)")
    parser.add_argument("--show-limit", type=int, default=20, help="Max dangling IDs to print")
    args = parser.parse_args()
    raise SystemExit(build_report(args.yaml_dir, args.show_limit))


if __name__ == "__main__":
    main()
