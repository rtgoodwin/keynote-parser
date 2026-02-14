#!/usr/bin/env python3
"""
Export text from TSWP.StorageArchive objects.

Usage:
    python tools/export_text.py <unpacked_dir>
    python tools/export_text.py <unpacked_dir> --format csv
    python tools/export_text.py <unpacked_dir> --output text.json
"""

import argparse
import csv
import json
import sys
from pathlib import Path

import yaml


def infer_slide_label(yaml_file: Path) -> str:
    """
    Infer a slide/context label from the YAML filename.

    Examples:
      Slide-2337665.iwa.yaml -> Slide-2337665
      TemplateSlide-4061050.iwa.yaml -> TemplateSlide-4061050
    """
    name = yaml_file.name
    if name.endswith(".iwa.yaml"):
        return name[:-9]
    if name.endswith(".yaml"):
        return name[:-5]
    return name


def flatten_text_field(text_field: object) -> str:
    """
    Convert StorageArchive `text` field to a single string.
    """
    if not isinstance(text_field, list):
        return ""

    parts: list[str] = []
    for entry in text_field:
        if isinstance(entry, str):
            parts.append(entry)
    return "\n".join(parts)


def extract_text_records(unpacked_dir: Path) -> list[dict[str, str]]:
    """
    Extract text records in format:
      {"id": "<archive_id>", "slide": "<slide_label>", "text": "<content>"}
    """
    index_dir = unpacked_dir / "Index"
    if not index_dir.exists():
        raise ValueError(f"Missing Index directory: {index_dir}")

    records: list[dict[str, str]] = []

    for yaml_file in sorted(index_dir.glob("*.yaml")):
        content = yaml.safe_load(yaml_file.read_text(encoding="utf-8"))
        if not isinstance(content, dict):
            continue

        slide_label = infer_slide_label(yaml_file)
        for chunk in content.get("chunks", []):
            for archive in chunk.get("archives", []):
                archive_id = str(archive.get("header", {}).get("identifier", ""))
                for obj in archive.get("objects", []):
                    if obj.get("_pbtype") != "TSWP.StorageArchive":
                        continue
                    text = flatten_text_field(obj.get("text"))
                    if not text:
                        continue
                    records.append(
                        {
                            "id": archive_id,
                            "slide": slide_label,
                            "text": text,
                        }
                    )

    return records


def write_json(records: list[dict[str, str]], out_handle) -> None:
    json.dump(records, out_handle, ensure_ascii=False, indent=2)
    out_handle.write("\n")


def write_csv(records: list[dict[str, str]], out_handle) -> None:
    writer = csv.DictWriter(out_handle, fieldnames=["id", "slide", "text"])
    writer.writeheader()
    for row in records:
        writer.writerow(row)


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Export text from TSWP.StorageArchive objects."
    )
    parser.add_argument("unpacked_dir", help="Path to unpacked Keynote directory")
    parser.add_argument(
        "--format",
        choices=["json", "csv"],
        default="json",
        help="Output format (default: json)",
    )
    parser.add_argument(
        "--output",
        help="Optional output file path. Defaults to stdout.",
    )
    args = parser.parse_args()

    records = extract_text_records(Path(args.unpacked_dir))

    if args.output:
        out_path = Path(args.output)
        with out_path.open("w", encoding="utf-8", newline="") as handle:
            if args.format == "json":
                write_json(records, handle)
            else:
                write_csv(records, handle)
    else:
        if args.format == "json":
            write_json(records, sys.stdout)
        else:
            write_csv(records, sys.stdout)


if __name__ == "__main__":
    main()
