#!/usr/bin/env python3
"""
Inspect table internals in an unpacked Keynote presentation.

Usage:
    python tools/inspect_table.py <unpacked_dir>
    python tools/inspect_table.py <unpacked_dir> --table-id 4061998
    python tools/inspect_table.py <unpacked_dir> --json --output table.json
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

import yaml


def load_yaml(path: Path) -> dict:
    return yaml.safe_load(path.read_text())


def build_archive_lookup(data: dict) -> dict[str, tuple[dict, dict]]:
    lookup = {}
    for chunk in data.get("chunks", []):
        for arch in chunk.get("archives", []):
            aid = arch.get("header", {}).get("identifier")
            if not aid:
                continue
            lookup[aid] = (arch, arch.get("objects", [{}])[0])
    return lookup


def load_tables_lookup(unpacked_dir: Path) -> dict[str, tuple[Path, dict, dict]]:
    lookup: dict[str, tuple[Path, dict, dict]] = {}
    for path in sorted((unpacked_dir / "Index/Tables").glob("*.yaml")):
        data = load_yaml(path)
        for chunk in data.get("chunks", []):
            for arch in chunk.get("archives", []):
                aid = arch.get("header", {}).get("identifier")
                if not aid:
                    continue
                lookup[aid] = (path, arch, arch.get("objects", [{}])[0])
    return lookup


def find_tables(calc_data: dict) -> list[dict]:
    tables = []
    for chunk in calc_data.get("chunks", []):
        for arch in chunk.get("archives", []):
            aid = arch.get("header", {}).get("identifier")
            for obj in arch.get("objects", []):
                if obj.get("_pbtype") == "TST.TableInfoArchive":
                    tables.append(
                        {
                            "table_info_id": aid,
                            "table_model_id": obj.get("tableModel", {}).get("identifier"),
                            "parent_slide_id": obj.get("super", {}).get("parent", {}).get("identifier"),
                            "geometry": obj.get("super", {}).get("geometry", {}),
                        }
                    )
    return tables


def find_package_metadata(meta_data: dict) -> dict:
    for chunk in meta_data.get("chunks", []):
        for arch in chunk.get("archives", []):
            for obj in arch.get("objects", []):
                if obj.get("_pbtype") == "TSP.PackageMetadata":
                    return obj
    raise ValueError("Could not find TSP.PackageMetadata in Metadata.iwa.yaml")


def find_component(pkg_meta: dict, identifier: str) -> dict | None:
    for comp in pkg_meta.get("components", []):
        if comp.get("identifier") == identifier:
            return comp
    return None


def find_calc_component(pkg_meta: dict) -> dict | None:
    for comp in pkg_meta.get("components", []):
        if comp.get("preferredLocator") == "CalculationEngine":
            return comp
    return None


def sample_stroke(calc_lookup: dict[str, tuple[dict, dict]], layer_ref_list: list) -> dict | None:
    if not layer_ref_list:
        return None
    layer_id = layer_ref_list[0].get("identifier")
    if not layer_id or layer_id not in calc_lookup:
        return None
    _, layer_obj = calc_lookup[layer_id]
    runs = layer_obj.get("strokeRuns", [])
    if not runs:
        return {"layer_id": layer_id, "run_count": 0}
    first = runs[0]
    return {
        "layer_id": layer_id,
        "row_column_index": layer_obj.get("rowColumnIndex"),
        "run_count": len(runs),
        "first_run": {
            "origin": first.get("origin"),
            "length": first.get("length"),
            "order": first.get("order"),
            "stroke": first.get("stroke"),
        },
    }


def inspect_table(unpacked_dir: Path, table_id: str | None) -> dict:
    calc_data = load_yaml(unpacked_dir / "Index/CalculationEngine.iwa.yaml")
    meta_data = load_yaml(unpacked_dir / "Index/Metadata.iwa.yaml")
    ss_data = load_yaml(unpacked_dir / "Index/DocumentStylesheet.iwa.yaml")

    calc_lookup = build_archive_lookup(calc_data)
    ss_lookup = build_archive_lookup(ss_data)
    tables_lookup = load_tables_lookup(unpacked_dir)

    table_infos = find_tables(calc_data)
    if not table_infos:
        raise ValueError("No TST.TableInfoArchive objects found in CalculationEngine")

    selected = None
    if table_id:
        table_id = table_id.replace("Table-", "").replace("table-", "")
        for info in table_infos:
            if info["table_info_id"] == table_id:
                selected = info
                break
        if selected is None:
            raise ValueError(f"Table {table_id} not found. Available: {[t['table_info_id'] for t in table_infos]}")
    else:
        selected = table_infos[0]

    table_info_id = selected["table_info_id"]
    table_model_id = selected["table_model_id"]
    slide_id = selected["parent_slide_id"]

    if table_model_id not in calc_lookup:
        raise ValueError(f"Table model {table_model_id} missing from CalculationEngine")

    _, model_obj = calc_lookup[table_model_id]
    base_store = model_obj.get("baseDataStore", {})

    # core refs
    row_headers_id = base_store.get("rowHeaders", {}).get("identifier")
    if not row_headers_id:
        buckets = base_store.get("rowHeaders", {}).get("buckets", [])
        if buckets:
            row_headers_id = buckets[0].get("identifier")

    col_headers_id = base_store.get("columnHeaders", {}).get("identifier")
    style_table_id = base_store.get("styleTable", {}).get("identifier")
    string_table_id = base_store.get("stringTable", {}).get("identifier")
    rich_table_id = base_store.get("richTextTable", {}).get("identifier")
    tile_id = None
    tiles = base_store.get("tiles", {}).get("tiles", [])
    if tiles:
        tile_id = tiles[0].get("tile", {}).get("identifier")

    # string table sample
    string_sample = []
    if string_table_id and string_table_id in tables_lookup:
        _, _, string_obj = tables_lookup[string_table_id]
        for entry in sorted(string_obj.get("entries", []), key=lambda e: int(e.get("key", 0)))[:8]:
            string_sample.append({"key": entry.get("key"), "string": entry.get("string")})

    # rich text sample
    rich_sample = []
    if rich_table_id and rich_table_id in tables_lookup:
        _, _, rich_obj = tables_lookup[rich_table_id]
        for entry in sorted(rich_obj.get("entries", []), key=lambda e: int(e.get("key", 0)))[:8]:
            payload_id = entry.get("richTextPayload", {}).get("identifier")
            text = None
            storage_id = None
            if payload_id and payload_id in tables_lookup:
                _, _, payload_obj = tables_lookup[payload_id]
                storage_id = payload_obj.get("storage", {}).get("identifier")
                if storage_id and storage_id in tables_lookup:
                    _, _, storage_obj = tables_lookup[storage_id]
                    text_values = storage_obj.get("text", [])
                    text = text_values[0] if text_values else None
            rich_sample.append(
                {
                    "key": entry.get("key"),
                    "payload_id": payload_id,
                    "storage_id": storage_id,
                    "text": text,
                }
            )

    # style refs sample
    style_sample = []
    if style_table_id and style_table_id in tables_lookup:
        _, _, style_obj = tables_lookup[style_table_id]
        seen = set()
        for entry in sorted(style_obj.get("entries", []), key=lambda e: int(e.get("key", 0))):
            ref = entry.get("reference", {}).get("identifier")
            if not ref or ref in seen:
                continue
            seen.add(ref)
            pbtype = None
            fill = None
            if ref in ss_lookup:
                _, style_archive_obj = ss_lookup[ref]
                pbtype = style_archive_obj.get("_pbtype")
                if pbtype == "TST.CellStyleArchive":
                    fill = style_archive_obj.get("cellProperties", {}).get("cellFill")
            style_sample.append(
                {
                    "style_id": ref,
                    "pbtype": pbtype,
                    "key": entry.get("key"),
                    "refcount": entry.get("refcount"),
                    "fill": fill,
                }
            )
            if len(style_sample) >= 12:
                break

    # stroke summary
    stroke_summary = {}
    stroke_sidecar_id = model_obj.get("strokeSidecar", {}).get("identifier")
    if stroke_sidecar_id and stroke_sidecar_id in calc_lookup:
        _, sidecar = calc_lookup[stroke_sidecar_id]
        stroke_summary = {
            "stroke_sidecar_id": stroke_sidecar_id,
            "row_count": sidecar.get("rowCount"),
            "column_count": sidecar.get("columnCount"),
            "top_layers": len(sidecar.get("topRowStrokeLayers", [])),
            "bottom_layers": len(sidecar.get("bottomRowStrokeLayers", [])),
            "left_layers": len(sidecar.get("leftColumnStrokeLayers", [])),
            "right_layers": len(sidecar.get("rightColumnStrokeLayers", [])),
            "top_sample": sample_stroke(calc_lookup, sidecar.get("topRowStrokeLayers", [])),
            "left_sample": sample_stroke(calc_lookup, sidecar.get("leftColumnStrokeLayers", [])),
        }

    # metadata registration checks
    pkg_meta = find_package_metadata(meta_data)
    calc_comp = find_calc_component(pkg_meta)
    slide_comp = find_component(pkg_meta, slide_id) if slide_id else None
    calc_component_id = calc_comp.get("identifier") if calc_comp else None

    in_calc_uuid_map = False
    if calc_comp:
        for entry in calc_comp.get("objectUuidMapEntries", []):
            if entry.get("identifier") in {table_info_id, table_model_id}:
                in_calc_uuid_map = True
                break

    in_slide_external_refs = False
    if slide_comp and calc_component_id:
        for ref in slide_comp.get("externalReferences", []):
            if (
                ref.get("componentIdentifier") == calc_component_id
                and ref.get("objectIdentifier") == table_info_id
            ):
                in_slide_external_refs = True
                break

    result = {
        "selected_table": {
            "table_info_id": table_info_id,
            "table_model_id": table_model_id,
            "slide_id": slide_id,
            "geometry": selected.get("geometry"),
        },
        "all_tables": table_infos,
        "model": {
            "rows": model_obj.get("numberOfRows"),
            "columns": model_obj.get("numberOfColumns"),
            "header_rows": model_obj.get("numberOfHeaderRows"),
            "header_columns": model_obj.get("numberOfHeaderColumns"),
            "default_column_width": model_obj.get("defaultColumnWidth"),
            "default_row_height": model_obj.get("defaultRowHeight"),
            "table_name": model_obj.get("tableName"),
            "table_id_uuid": model_obj.get("tableId"),
            "style_refs": {
                "tableStyle": model_obj.get("tableStyle", {}).get("identifier"),
                "headerRowStyle": model_obj.get("headerRowStyle", {}).get("identifier"),
                "headerColumnStyle": model_obj.get("headerColumnStyle", {}).get("identifier"),
                "bodyCellStyle": model_obj.get("bodyCellStyle", {}).get("identifier"),
                "footerRowStyle": model_obj.get("footerRowStyle", {}).get("identifier"),
                "headerRowTextStyle": model_obj.get("headerRowTextStyle", {}).get("identifier"),
                "bodyTextStyle": model_obj.get("bodyTextStyle", {}).get("identifier"),
            },
        },
        "base_data_store_refs": {
            "row_headers_id": row_headers_id,
            "column_headers_id": col_headers_id,
            "style_table_id": style_table_id,
            "string_table_id": string_table_id,
            "rich_text_table_id": rich_table_id,
            "tile_id": tile_id,
            "present_in_tables_folder": {
                "row_headers": row_headers_id in tables_lookup if row_headers_id else False,
                "column_headers": col_headers_id in tables_lookup if col_headers_id else False,
                "style_table": style_table_id in tables_lookup if style_table_id else False,
                "string_table": string_table_id in tables_lookup if string_table_id else False,
                "rich_text_table": rich_table_id in tables_lookup if rich_table_id else False,
                "tile": tile_id in tables_lookup if tile_id else False,
            },
        },
        "string_sample": string_sample,
        "rich_text_sample": rich_sample,
        "style_sample": style_sample,
        "stroke_summary": stroke_summary,
        "metadata_registration": {
            "calculation_component_id": calc_component_id,
            "table_in_calc_uuid_map": in_calc_uuid_map,
            "table_in_slide_external_refs": in_slide_external_refs,
        },
    }
    return result


def print_human(result: dict) -> None:
    sel = result["selected_table"]
    model = result["model"]
    refs = result["base_data_store_refs"]
    meta = result["metadata_registration"]

    print("=" * 70)
    print("TABLE")
    print("=" * 70)
    print(f"table info: {sel['table_info_id']}  model: {sel['table_model_id']}  slide: {sel['slide_id']}")
    geo = sel.get("geometry") or {}
    pos = geo.get("position", {})
    size = geo.get("size", {})
    print(
        f"geometry: x={pos.get('x')} y={pos.get('y')} "
        f"width={size.get('width')} height={size.get('height')}"
    )
    print(f"deck tables found: {len(result['all_tables'])}")

    print("\n" + "=" * 70)
    print("MODEL")
    print("=" * 70)
    print(
        f"rows={model['rows']} cols={model['columns']} "
        f"header_rows={model['header_rows']} header_cols={model['header_columns']}"
    )
    print(
        f"default sizes: col={model['default_column_width']} row={model['default_row_height']}"
    )
    print(f"table name: {model.get('table_name')}  uuid: {model.get('table_id_uuid')}")
    for k, v in model["style_refs"].items():
        print(f"style ref {k:18}: {v}")

    print("\n" + "=" * 70)
    print("DATA STORE REFS")
    print("=" * 70)
    for k, v in refs.items():
        if k == "present_in_tables_folder":
            continue
        print(f"{k:24}: {v}")
    print("present in Index/Tables:")
    for k, v in refs["present_in_tables_folder"].items():
        print(f"  {k:22}: {v}")

    print("\n" + "=" * 70)
    print("STRING SAMPLE")
    print("=" * 70)
    for row in result["string_sample"]:
        print(f"key {row['key']:>3}: {row.get('string')}")

    print("\n" + "=" * 70)
    print("RICH TEXT SAMPLE")
    print("=" * 70)
    for row in result["rich_text_sample"]:
        text = row.get("text")
        preview = text.replace("\n", "\\n")[:80] if text else None
        print(
            f"key {row['key']:>3}: payload={row.get('payload_id')} storage={row.get('storage_id')} "
            f"text={preview}"
        )

    print("\n" + "=" * 70)
    print("STYLE SAMPLE")
    print("=" * 70)
    for row in result["style_sample"]:
        fill = row.get("fill")
        fill_desc = "none" if not fill else str(fill)[:120]
        print(
            f"key {row.get('key'):>3}: style={row.get('style_id')} "
            f"type={row.get('pbtype')} refcount={row.get('refcount')} fill={fill_desc}"
        )

    print("\n" + "=" * 70)
    print("STROKES")
    print("=" * 70)
    stroke = result.get("stroke_summary") or {}
    if not stroke:
        print("no stroke sidecar")
    else:
        print(
            f"sidecar={stroke.get('stroke_sidecar_id')} "
            f"rows={stroke.get('row_count')} cols={stroke.get('column_count')}"
        )
        print(
            f"layers: top={stroke.get('top_layers')} bottom={stroke.get('bottom_layers')} "
            f"left={stroke.get('left_layers')} right={stroke.get('right_layers')}"
        )
        print(f"top sample : {stroke.get('top_sample')}")
        print(f"left sample: {stroke.get('left_sample')}")

    print("\n" + "=" * 70)
    print("METADATA")
    print("=" * 70)
    print(f"calc component id: {meta.get('calculation_component_id')}")
    print(f"table in calc uuid map: {meta.get('table_in_calc_uuid_map')}")
    print(f"table in slide external refs: {meta.get('table_in_slide_external_refs')}")


def main() -> None:
    parser = argparse.ArgumentParser(description="Inspect table internals in an unpacked Keynote deck")
    parser.add_argument("unpacked_dir", help="Path to unpacked Keynote directory")
    parser.add_argument("--table-id", help="TableInfo archive ID to inspect")
    parser.add_argument("--json", action="store_true", help="Emit JSON instead of human output")
    parser.add_argument("--output", help="Write output to file")
    args = parser.parse_args()

    result = inspect_table(Path(args.unpacked_dir), args.table_id)
    if args.json:
        rendered = json.dumps(result, indent=2)
        if args.output:
            Path(args.output).write_text(rendered + "\n")
        else:
            print(rendered)
    else:
        if args.output:
            Path(args.output).write_text(json.dumps(result, indent=2) + "\n")
            print(f"Wrote JSON inspection report to {args.output}")
        else:
            print_human(result)


if __name__ == "__main__":
    main()
