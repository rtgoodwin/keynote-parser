#!/usr/bin/env python3
"""
Add/configure a table in an unpacked Keynote presentation.

This v1 tool uses an existing table as a seed object. It can:
- duplicate the seed table drawable on the current slide (default), or
- modify the seed table in place (--in-place)
- set geometry (x/y/width/height)
- set model dimensions (rows/cols + header rows/cols)
- set top-left cell texts
- set top-left cell fill colors
- set header/body fills via table style refs
- set border color/width via stroke layers

Limitations:
- A seed table must already exist in the deck (TST.TableInfoArchive + TableModelArchive).
- Text/fill updates are applied through existing model data lists and style refs.
  On complex templates, style refs may be shared across multiple cells.
"""

from __future__ import annotations

import argparse
import copy
import random
import uuid
from pathlib import Path

import yaml

def find_file_by_pattern(unpacked_path: Path, pattern: str) -> Path:
    """Find a file matching pattern, handling ID suffixes like Name-12345.iwa.yaml"""
    exact = unpacked_path / pattern
    if exact.exists():
        return exact
    # Try glob for ID suffix
    base = pattern.replace(".iwa.yaml", "")
    matches = list(unpacked_path.glob(f"{base}*.iwa.yaml"))
    if matches:
        return matches[0]
    raise FileNotFoundError(f"No file matching {pattern} in {unpacked_path}")


def generate_uuid() -> dict:
    return {
        "lower": str(random.getrandbits(64)),
        "upper": str(random.getrandbits(64)),
    }


def parse_color(color_str: str) -> dict:
    """Parse color from hex, rgb tuple, or basic name."""
    if color_str.startswith("#"):
        hex_color = color_str.lstrip("#")
        if len(hex_color) != 6:
            raise ValueError(f"Invalid hex color '{color_str}'")
        r = int(hex_color[0:2], 16) / 255.0
        g = int(hex_color[2:4], 16) / 255.0
        b = int(hex_color[4:6], 16) / 255.0
    elif "," in color_str:
        parts = [part.strip() for part in color_str.split(",")]
        if len(parts) != 3:
            raise ValueError(f"Invalid rgb color '{color_str}'")
        r, g, b = float(parts[0]), float(parts[1]), float(parts[2])
    else:
        colors = {
            "red": (1.0, 0.0, 0.0),
            "green": (0.0, 0.7, 0.0),
            "blue": (0.0, 0.0, 1.0),
            "yellow": (1.0, 1.0, 0.0),
            "cyan": (0.0, 1.0, 1.0),
            "magenta": (1.0, 0.0, 1.0),
            "white": (1.0, 1.0, 1.0),
            "black": (0.0, 0.0, 0.0),
            "orange": (1.0, 0.5, 0.0),
            "gray": (0.5, 0.5, 0.5),
            "grey": (0.5, 0.5, 0.5),
            "purple": (0.5, 0.0, 0.5),
            "pink": (1.0, 0.7, 0.7),
            "brown": (0.6, 0.3, 0.0),
        }
        r, g, b = colors.get(color_str.lower(), (0.5, 0.5, 0.5))
    return {"a": 1.0, "r": r, "g": g, "b": b, "model": "rgb", "rgbspace": "srgb"}


def dump_yaml(path: Path, data: dict) -> None:
    path.write_text(
        yaml.dump(
            data,
            default_flow_style=False,
            allow_unicode=True,
            sort_keys=False,
            width=1000000,
        )
    )


def find_max_id(unpacked_dir: Path) -> int:
    max_id = 0
    for yaml_file in unpacked_dir.glob("Index/**/*.yaml"):
        data = yaml.safe_load(yaml_file.read_text())
        for chunk in data.get("chunks", []):
            for arch in chunk.get("archives", []):
                aid = arch.get("header", {}).get("identifier")
                if aid is not None and str(aid).isdigit():
                    max_id = max(max_id, int(aid))
    return max_id


def find_slide(unpacked_dir: Path, slide_hint: str | None) -> tuple[Path, dict, dict, dict]:
    """
    Return (slide_path, slide_data, slide_archive, slide_object)
    """
    target_id = None
    if slide_hint:
        target_id = slide_hint.replace("Slide-", "")
        if target_id.endswith(".iwa.yaml"):
            target_id = target_id.split("-")[-1].split(".")[0]

    for yaml_file in sorted(unpacked_dir.glob("Index/Slide*.yaml")):
        data = yaml.safe_load(yaml_file.read_text())
        for chunk in data.get("chunks", []):
            for arch in chunk.get("archives", []):
                for obj in arch.get("objects", []):
                    if obj.get("_pbtype") != "KN.SlideArchive":
                        continue
                    aid = arch.get("header", {}).get("identifier")
                    if target_id is None or aid == target_id:
                        return yaml_file, data, arch, obj
    raise ValueError("Could not find slide archive")


def find_package_metadata(metadata_data: dict) -> dict:
    for chunk in metadata_data.get("chunks", []):
        for arch in chunk.get("archives", []):
            for obj in arch.get("objects", []):
                if obj.get("_pbtype") == "TSP.PackageMetadata":
                    return obj
    raise ValueError("Could not find TSP.PackageMetadata")


def find_metadata_component(pkg_meta: dict, identifier: str) -> dict | None:
    for comp in pkg_meta.get("components", []):
        if comp.get("identifier") == identifier:
            return comp
    return None


def find_calc_component_id(pkg_meta: dict) -> str:
    for comp in pkg_meta.get("components", []):
        if comp.get("preferredLocator") == "CalculationEngine":
            return comp.get("identifier")
    raise ValueError("Could not find CalculationEngine component in Metadata")


def find_stylesheet_component_id(pkg_meta: dict) -> str:
    for comp in pkg_meta.get("components", []):
        if comp.get("preferredLocator") == "DocumentStylesheet":
            return comp.get("identifier")
    raise ValueError("Could not find DocumentStylesheet component in Metadata")


def build_archive_lookup(data: dict) -> dict[str, tuple[dict, dict]]:
    """
    Build archive lookup for one file:
    archive id -> (archive, first object)
    """
    lookup = {}
    for chunk in data.get("chunks", []):
        for arch in chunk.get("archives", []):
            aid = arch.get("header", {}).get("identifier")
            if not aid:
                continue
            obj = arch.get("objects", [{}])[0]
            lookup[aid] = (arch, obj)
    return lookup


def build_tables_lookup(tables_data: dict[Path, dict]) -> dict[str, tuple[Path, dict, dict]]:
    """
    Build global lookup over Index/Tables/*.yaml:
    archive id -> (path, archive, first object)
    """
    lookup = {}
    for path, data in tables_data.items():
        for chunk in data.get("chunks", []):
            for arch in chunk.get("archives", []):
                aid = arch.get("header", {}).get("identifier")
                if not aid:
                    continue
                obj = arch.get("objects", [{}])[0]
                lookup[aid] = (path, arch, obj)
    return lookup


def find_seed_table(
    calc_data: dict, target_slide_id: str | None
) -> tuple[dict, dict, dict]:
    """
    Return (chunk, table_info_archive, table_info_object)
    Prefer table on target slide, fallback to first table.
    """
    fallback = None
    for chunk in calc_data.get("chunks", []):
        for arch in chunk.get("archives", []):
            for obj in arch.get("objects", []):
                if obj.get("_pbtype") != "TST.TableInfoArchive":
                    continue
                if fallback is None:
                    fallback = (chunk, arch, obj)
                parent_id = obj.get("super", {}).get("parent", {}).get("identifier")
                if target_slide_id and parent_id == target_slide_id:
                    return chunk, arch, obj
    if fallback:
        return fallback
    raise ValueError("No TST.TableInfoArchive found (seed table required)")


def parse_text_matrix(value: str | None, rows: int, cols: int) -> list[str]:
    total = rows * cols
    if not value:
        return [f"R{r + 1}C{c + 1}" for r in range(rows) for c in range(cols)]
    flat: list[str] = []
    row_parts = value.split(";")
    for row in row_parts:
        flat.extend(cell.strip() for cell in row.split("|"))
    flat = [item.replace("\n", " ") for item in flat]
    if len(flat) < total:
        flat.extend(f"R{(i // cols) + 1}C{(i % cols) + 1}" for i in range(len(flat), total))
    return flat[:total]


def parse_fill_matrix(value: str | None, rows: int, cols: int) -> list[dict]:
    if not value:
        return []
    total = rows * cols
    flat: list[str] = []
    row_parts = value.split(";")
    for row in row_parts:
        flat.extend(cell.strip() for cell in row.split("|"))
    if len(flat) < total and flat:
        flat.extend(flat[-1] for _ in range(total - len(flat)))
    flat = flat[:total]
    return [parse_color(color) for color in flat]


def ensure_external_ref(external_refs: list, component_id: str, object_id: str) -> None:
    ref = {"componentIdentifier": component_id, "objectIdentifier": object_id}
    if ref not in external_refs:
        external_refs.append(ref)


def ensure_component_ref(external_refs: list, component_id: str) -> None:
    ref = {"componentIdentifier": component_id}
    if ref not in external_refs:
        external_refs.append(ref)


def ensure_uuid_entry(uuid_entries: list, object_id: str) -> None:
    for entry in uuid_entries:
        if entry.get("identifier") == object_id:
            return
    uuid_entries.append({"identifier": object_id, "uuid": generate_uuid()})


def ensure_ref_list_length(ref_list: list, count: int) -> list:
    if count <= 0:
        return []
    if not ref_list:
        return ref_list
    if len(ref_list) < count:
        ref_list.extend(copy.deepcopy(ref_list[-1]) for _ in range(count - len(ref_list)))
    return ref_list[:count]


def uuid_string_to_words(value: str) -> tuple[int, int, int, int]:
    u = uuid.UUID(value)
    b = u.bytes
    return (
        int.from_bytes(b[0:4], "little"),
        int.from_bytes(b[4:8], "little"),
        int.from_bytes(b[8:12], "little"),
        int.from_bytes(b[12:16], "little"),
    )


def remap_uuid_words(obj: dict | list, old_words: tuple[int, int, int, int], new_words: tuple[int, int, int, int]) -> None:
    if isinstance(obj, dict):
        if all(key in obj for key in ("uuidW0", "uuidW1", "uuidW2", "uuidW3")):
            if (
                int(obj.get("uuidW0", -1)) == old_words[0]
                and int(obj.get("uuidW1", -1)) == old_words[1]
                and int(obj.get("uuidW2", -1)) == old_words[2]
                and int(obj.get("uuidW3", -1)) == old_words[3]
            ):
                obj["uuidW0"] = new_words[0]
                obj["uuidW1"] = new_words[1]
                obj["uuidW2"] = new_words[2]
                obj["uuidW3"] = new_words[3]

        for value in obj.values():
            remap_uuid_words(value, old_words, new_words)
    elif isinstance(obj, list):
        for item in obj:
            remap_uuid_words(item, old_words, new_words)


def normalize_storage_runs(storage_obj: dict) -> None:
    # Keep one style run to avoid invalid offsets after text rewrite.
    para = storage_obj.get("tableParaStyle", {}).get("entries")
    if para:
        first = para[0]
        storage_obj["tableParaStyle"]["entries"] = [{"characterIndex": 0, "object": first.get("object")}]

    lst = storage_obj.get("tableListStyle", {}).get("entries")
    if lst:
        first = lst[0]
        storage_obj["tableListStyle"]["entries"] = [{"characterIndex": 0, "object": first.get("object")}]

    for field in ("tableParaBidi", "tableParaData", "tableParaStarts"):
        entries = storage_obj.get(field, {}).get("entries")
        if entries:
            first = entries[0]
            storage_obj[field]["entries"] = [
                {
                    "characterIndex": 0,
                    "first": first.get("first", 0),
                    "second": first.get("second", 0),
                }
            ]

    lang = storage_obj.get("tableLanguage", {}).get("entries")
    if lang:
        first = lang[0]
        storage_obj["tableLanguage"]["entries"] = [
            {"characterIndex": 0, "object": first.get("object", "en")}
        ]


def set_cell_style_fill(stylesheet_lookup: dict[str, tuple[dict, dict]], style_id: str, color: dict) -> bool:
    entry = stylesheet_lookup.get(style_id)
    if not entry:
        return False
    _, style_obj = entry
    if style_obj.get("_pbtype") != "TST.CellStyleArchive":
        return False
    cell_props = style_obj.setdefault("cellProperties", {})
    cell_props["cellFill"] = {"color": color}
    return True


def set_stroke_layer_style(stroke_layer_obj: dict, color: dict | None, width: float | None) -> int:
    runs = stroke_layer_obj.get("strokeRuns", [])
    touched = 0
    for run in runs:
        stroke = run.setdefault("stroke", {})
        if color is not None:
            stroke["color"] = color
        if width is not None:
            stroke["width"] = width
            stroke.setdefault("cap", "ButtCap")
            stroke.setdefault("join", "MiterJoin")
            stroke.setdefault("miterLimit", 4.0)
            if width > 0.0:
                stroke["pattern"] = {
                    "count": 0,
                    "pattern": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                    "phase": 0.0,
                    "type": "TSDSolidPattern",
                }
        touched += 1
    return touched


def replace_identifier_refs(obj: dict | list, id_map: dict[str, str]) -> None:
    """Replace identifier/object/component refs in-place using id_map."""
    if isinstance(obj, dict):
        ident = obj.get("identifier")
        if isinstance(ident, str) and ident in id_map:
            obj["identifier"] = id_map[ident]

        for key, value in list(obj.items()):
            if key in {"objectReferences", "componentReferences"} and isinstance(value, list):
                obj[key] = [id_map.get(item, item) for item in value]
                continue
            if key in {"componentIdentifier", "objectIdentifier"} and isinstance(value, str):
                if value in id_map:
                    obj[key] = id_map[value]
                continue
            replace_identifier_refs(value, id_map)
    elif isinstance(obj, list):
        for item in obj:
            replace_identifier_refs(item, id_map)


def refresh_uuid_map_entries(obj: dict | list, id_map: dict[str, str]) -> None:
    if isinstance(obj, dict):
        entries = obj.get("objectUuidMapEntries")
        if isinstance(entries, list):
            for entry in entries:
                if not isinstance(entry, dict):
                    continue
                ident = entry.get("identifier")
                if isinstance(ident, str) and ident in id_map:
                    entry["identifier"] = id_map[ident]
                    entry["uuid"] = generate_uuid()
        for value in obj.values():
            refresh_uuid_map_entries(value, id_map)
    elif isinstance(obj, list):
        for item in obj:
            refresh_uuid_map_entries(item, id_map)


def add_table(
    unpacked_dir: str,
    rows: int,
    cols: int,
    header_rows: int,
    header_cols: int,
    x: float,
    y: float,
    width: float,
    height: float,
    text_matrix: str | None,
    fill_matrix: str | None,
    header_fill: str | None,
    body_fill: str | None,
    border_color: str | None,
    border_width: float | None,
    clone_model: bool,
    slide_hint: str | None,
    in_place: bool,
) -> None:
    unpacked_path = Path(unpacked_dir)

    slide_path, slide_data, slide_arch, slide_obj = find_slide(unpacked_path, slide_hint)
    slide_id = slide_arch.get("header", {}).get("identifier")

    calc_path = find_file_by_pattern(unpacked_path, "Index/CalculationEngine.iwa.yaml")
    # calc_path found by pattern
    calc_data = yaml.safe_load(calc_path.read_text())

    meta_path = find_file_by_pattern(unpacked_path, "Index/Metadata.iwa.yaml")
    metadata_data = yaml.safe_load(meta_path.read_text())
    pkg_meta = find_package_metadata(metadata_data)
    calc_component_id = find_calc_component_id(pkg_meta)
    stylesheet_component_id = find_stylesheet_component_id(pkg_meta)
    slide_component = find_metadata_component(pkg_meta, slide_id)
    if not slide_component:
        raise ValueError(f"Could not find slide component {slide_id} in Metadata")
    calc_component = find_metadata_component(pkg_meta, calc_component_id)
    if not calc_component:
        raise ValueError(f"Could not find calc component {calc_component_id} in Metadata")

    if in_place and clone_model:
        raise ValueError("--clone-model cannot be used with --in-place")

    stylesheet_path = find_file_by_pattern(unpacked_path, "Index/DocumentStylesheet.iwa.yaml")
    stylesheet_data = yaml.safe_load(stylesheet_path.read_text())
    stylesheet_lookup = build_archive_lookup(stylesheet_data)

    table_files = {
        path: yaml.safe_load(path.read_text())
        for path in sorted((unpacked_path / "Index/Tables").glob("*.yaml"))
    }
    tables_lookup = build_tables_lookup(table_files)
    calc_lookup = build_archive_lookup(calc_data)
    max_id = find_max_id(unpacked_path)
    id_map: dict[str, str] = {}
    cloned_new_ids: list[str] = []
    cloned_components: list[dict] = []

    def alloc_id() -> str:
        nonlocal max_id
        max_id += 1
        return str(max_id)

    def locate_archive(old_id: str):
        if old_id in calc_lookup:
            arch, obj = calc_lookup[old_id]
            return ("calc", None, arch, obj)
        if old_id in tables_lookup:
            path, arch, obj = tables_lookup[old_id]
            return ("table", path, arch, obj)
        if old_id in stylesheet_lookup:
            arch, obj = stylesheet_lookup[old_id]
            return ("stylesheet", None, arch, obj)
        return None

    def clone_component_for_table_archive(old_id: str, new_id: str) -> Path | None:
        source_comp = find_metadata_component(pkg_meta, old_id)
        if not source_comp:
            return None
        cloned = copy.deepcopy(source_comp)
        cloned["identifier"] = new_id
        if "locator" in cloned and isinstance(cloned["locator"], str):
            cloned["locator"] = cloned["locator"].replace(old_id, new_id)
        pkg_meta.setdefault("components", []).append(cloned)
        cloned_components.append(cloned)
        calc_component.setdefault("externalReferences", [])
        ensure_component_ref(calc_component["externalReferences"], new_id)
        locator = cloned.get("locator")
        if isinstance(locator, str) and locator:
            return unpacked_path / "Index" / f"{locator}.iwa.yaml"
        return None

    def clone_archive_basic(old_id: str) -> str:
        if old_id in id_map:
            return id_map[old_id]
        located = locate_archive(old_id)
        if not located:
            return old_id

        location, table_path, arch, _ = located
        new_id = alloc_id()
        cloned_arch = copy.deepcopy(arch)
        cloned_arch["header"]["identifier"] = new_id

        if location == "calc":
            calc_data["chunks"][0]["archives"].append(cloned_arch)
            calc_lookup[new_id] = (cloned_arch, cloned_arch.get("objects", [{}])[0])
        elif location == "table":
            component_path = clone_component_for_table_archive(old_id, new_id)
            if component_path is not None:
                if component_path not in table_files:
                    table_files[component_path] = {"chunks": [{"archives": []}]}
                table_files[component_path]["chunks"][0]["archives"].append(cloned_arch)
                tables_lookup[new_id] = (
                    component_path,
                    cloned_arch,
                    cloned_arch.get("objects", [{}])[0],
                )
            else:
                assert table_path is not None
                table_files[table_path]["chunks"][0]["archives"].append(cloned_arch)
                tables_lookup[new_id] = (
                    table_path,
                    cloned_arch,
                    cloned_arch.get("objects", [{}])[0],
                )
        elif location == "stylesheet":
            stylesheet_data["chunks"][0]["archives"].append(cloned_arch)
            stylesheet_lookup[new_id] = (cloned_arch, cloned_arch.get("objects", [{}])[0])
            calc_component.setdefault("externalReferences", [])
            ensure_external_ref(
                calc_component["externalReferences"],
                stylesheet_component_id,
                new_id,
            )

        id_map[old_id] = new_id
        cloned_new_ids.append(new_id)
        return new_id

    seed_chunk, seed_table_arch, seed_table_obj = find_seed_table(calc_data, slide_id)
    seed_table_id = seed_table_arch.get("header", {}).get("identifier")

    target_table_id = seed_table_id
    target_table_obj = seed_table_obj
    created_new_table = False

    if not in_place:
        new_table_id = alloc_id()
        new_table_arch = copy.deepcopy(seed_table_arch)
        new_table_arch["header"]["identifier"] = new_table_id
        target_table_id = new_table_id
        target_table_obj = new_table_arch["objects"][0]
        seed_chunk.setdefault("archives", []).append(new_table_arch)
        created_new_table = True

        # Remove seed table from slide drawables (replace, don't duplicate)
        seed_ref = {"identifier": seed_table_id}
        if seed_ref in slide_obj.get("ownedDrawables", []):
            slide_obj["ownedDrawables"].remove(seed_ref)
        if seed_ref in slide_obj.get("drawablesZOrder", []):
            slide_obj["drawablesZOrder"].remove(seed_ref)
        # Also remove from infosUsingObjectPlaceholderGeometry if present
        if seed_ref in slide_obj.get("infosUsingObjectPlaceholderGeometry", []):
            slide_obj["infosUsingObjectPlaceholderGeometry"].remove(seed_ref)

        slide_obj.setdefault("ownedDrawables", []).append({"identifier": new_table_id})
        slide_obj.setdefault("drawablesZOrder", []).append({"identifier": new_table_id})
        msg = slide_arch.get("header", {}).get("messageInfos", [{}])[0]
        msg.setdefault("objectReferences", []).append(new_table_id)

        slide_component.setdefault("externalReferences", [])
        ensure_external_ref(slide_component["externalReferences"], calc_component_id, new_table_id)
        calc_component.setdefault("objectUuidMapEntries", [])
        ensure_uuid_entry(calc_component["objectUuidMapEntries"], new_table_id)
        pkg_meta["lastObjectIdentifier"] = max(
            int(pkg_meta.get("lastObjectIdentifier", 0)),
            int(new_table_id),
        )

    target_table_obj.setdefault("super", {}).setdefault("geometry", {})
    target_table_obj["super"]["parent"] = {"identifier": slide_id}
    geo = target_table_obj["super"]["geometry"]
    geo["position"] = {"x": x, "y": y}
    geo["size"] = {"width": width, "height": height}

    model_ref = target_table_obj.get("tableModel", {}).get("identifier")
    if not model_ref:
        raise ValueError("TableInfoArchive missing tableModel reference")

    if model_ref not in calc_lookup:
        raise ValueError(f"Could not resolve table model {model_ref} in CalculationEngine")
    _, model_obj = calc_lookup[model_ref]

    if clone_model:
        old_model_id = model_ref
        old_model_table_id = model_obj.get("tableId")
        new_model_id = clone_archive_basic(old_model_id)
        target_table_obj["tableModel"]["identifier"] = new_model_id
        calc_component.setdefault("objectUuidMapEntries", [])
        ensure_uuid_entry(calc_component["objectUuidMapEntries"], new_model_id)
        model_ref = new_model_id
        _, model_obj = calc_lookup[model_ref]
        base_store_clone = model_obj.get("baseDataStore", {})

        def clone_base_ref(field: str) -> None:
            ref = base_store_clone.get(field, {})
            oid = ref.get("identifier")
            if oid:
                ref["identifier"] = clone_archive_basic(oid)

        for field_name in (
            "columnHeaders",
            "commentStorageTable",
            "conditionalstyletable",
            "controlCellSpecTable",
            "formatTable",
            "formatTablePreBnc",
            "formulaErrorTable",
            "formulaTable",
            "importWarningSetTable",
            "multipleChoiceListFormatTable",
            "stringTable",
        ):
            clone_base_ref(field_name)

        if "rowHeaders" in base_store_clone:
            row_headers = base_store_clone["rowHeaders"]
            if isinstance(row_headers, dict) and "identifier" in row_headers:
                row_headers["identifier"] = clone_archive_basic(row_headers["identifier"])
            if isinstance(row_headers, dict):
                for bucket in row_headers.get("buckets", []):
                    bid = bucket.get("identifier")
                    if bid:
                        bucket["identifier"] = clone_archive_basic(bid)

        if "tiles" in base_store_clone:
            for tile_entry in base_store_clone.get("tiles", {}).get("tiles", []):
                tid = tile_entry.get("tile", {}).get("identifier")
                if tid:
                    tile_entry["tile"]["identifier"] = clone_archive_basic(tid)

        rich_old = base_store_clone.get("richTextTable", {}).get("identifier")
        if rich_old:
            rich_new = clone_archive_basic(rich_old)
            base_store_clone["richTextTable"]["identifier"] = rich_new
            _, rich_arch, rich_obj = tables_lookup[rich_new]
            for entry in rich_obj.get("entries", []):
                payload_old = entry.get("richTextPayload", {}).get("identifier")
                if not payload_old:
                    continue
                payload_new = clone_archive_basic(payload_old)
                entry["richTextPayload"]["identifier"] = payload_new
                payload_loc = locate_archive(payload_new)
                if not payload_loc:
                    continue
                _, _, payload_arch, payload_obj = payload_loc
                storage_old = payload_obj.get("storage", {}).get("identifier")
                if storage_old:
                    payload_obj["storage"]["identifier"] = clone_archive_basic(storage_old)
                replace_identifier_refs(payload_arch, id_map)
            replace_identifier_refs(rich_arch, id_map)

        style_old = base_store_clone.get("styleTable", {}).get("identifier")
        if style_old:
            style_new = clone_archive_basic(style_old)
            base_store_clone["styleTable"]["identifier"] = style_new
            _, style_arch, style_obj = tables_lookup[style_new]
            for entry in style_obj.get("entries", []):
                sid = entry.get("reference", {}).get("identifier")
                if not sid:
                    continue
                s_entry = stylesheet_lookup.get(sid)
                if not s_entry:
                    continue
                _, s_obj = s_entry
                if s_obj.get("_pbtype") == "TST.CellStyleArchive":
                    entry["reference"]["identifier"] = clone_archive_basic(sid)

            refs = []
            seen_refs = set()
            for entry in style_obj.get("entries", []):
                sid = entry.get("reference", {}).get("identifier")
                if sid and sid not in seen_refs:
                    seen_refs.add(sid)
                    refs.append(sid)
            if style_arch.get("header", {}).get("messageInfos"):
                style_arch["header"]["messageInfos"][0]["objectReferences"] = refs

        base_uid_old = model_obj.get("baseColumnRowUids", {}).get("identifier")
        if base_uid_old:
            model_obj["baseColumnRowUids"]["identifier"] = clone_archive_basic(base_uid_old)

        stroke_old = model_obj.get("strokeSidecar", {}).get("identifier")
        if stroke_old:
            stroke_new = clone_archive_basic(stroke_old)
            model_obj["strokeSidecar"]["identifier"] = stroke_new
            _, stroke_obj = calc_lookup[stroke_new]
            for side_field in (
                "topRowStrokeLayers",
                "bottomRowStrokeLayers",
                "leftColumnStrokeLayers",
                "rightColumnStrokeLayers",
            ):
                for ref in stroke_obj.get(side_field, []):
                    lid = ref.get("identifier")
                    if lid:
                        ref["identifier"] = clone_archive_basic(lid)

        # Clone calc-side table behavior archives so the new model does not
        # share observer/formula-owner state with the seed model.
        behavior_types = {
            "TSCE.TrackedReferenceStoreArchive",
            "TST.CategoryOwnerRefArchive",
            "TST.GroupByArchive",
            "TST.GroupByArchive.GroupNodeArchive",
            "TST.FilterSetArchive",
            "TST.HiddenStateFormulaOwnerArchive",
        }
        model_arch, _ = calc_lookup[model_ref]
        model_refs = (
            model_arch.get("header", {})
            .get("messageInfos", [{}])[0]
            .get("objectReferences", [])
        )
        queue = []
        seen = set()
        for rid in model_refs:
            entry = calc_lookup.get(rid)
            if not entry:
                continue
            _, obj = entry
            if obj.get("_pbtype") in behavior_types:
                queue.append(rid)

        while queue:
            old_id = queue.pop()
            if old_id in seen:
                continue
            seen.add(old_id)
            new_id = clone_archive_basic(old_id)
            _ = new_id
            old_entry = calc_lookup.get(old_id)
            if not old_entry:
                continue
            old_arch, _ = old_entry
            child_refs = (
                old_arch.get("header", {})
                .get("messageInfos", [{}])[0]
                .get("objectReferences", [])
            )
            for child in child_refs:
                if child in calc_lookup:
                    queue.append(child)

        for cloned_id in cloned_new_ids:
            located = locate_archive(cloned_id)
            if not located:
                continue
            _, _, cloned_arch, _ = located
            replace_identifier_refs(cloned_arch, id_map)
            refresh_uuid_map_entries(cloned_arch, id_map)
        for comp in cloned_components:
            replace_identifier_refs(comp, id_map)
            refresh_uuid_map_entries(comp, id_map)

        # Cloned table models must have a unique logical tableId UUID.
        # Duplicate tableId can open but fail integrity checks on save.
        if old_model_table_id:
            new_model_table_id = str(uuid.uuid4()).upper()
            model_obj["tableId"] = new_model_table_id
            old_words = uuid_string_to_words(old_model_table_id)
            new_words = uuid_string_to_words(new_model_table_id)
            for cloned_id in cloned_new_ids:
                located = locate_archive(cloned_id)
                if not located:
                    continue
                _, _, cloned_arch, _ = located
                remap_uuid_words(cloned_arch, old_words, new_words)

    model_obj["numberOfRows"] = rows
    model_obj["numberOfColumns"] = cols
    model_obj["numberOfHeaderRows"] = header_rows
    model_obj["numberOfHeaderColumns"] = header_cols
    if cols > 0:
        model_obj["defaultColumnWidth"] = width / cols
    if rows > 0:
        model_obj["defaultRowHeight"] = height / rows

    base_store = model_obj.get("baseDataStore", {})
    col_headers_id = base_store.get("columnHeaders", {}).get("identifier")
    row_headers_id = base_store.get("rowHeaders", {}).get("identifier")
    if not row_headers_id:
        buckets = base_store.get("rowHeaders", {}).get("buckets", [])
        if buckets:
            row_headers_id = buckets[0].get("identifier")
    tile_id = None
    tiles = base_store.get("tiles", {}).get("tiles", [])
    if tiles:
        tile_id = tiles[0].get("tile", {}).get("identifier")

    if col_headers_id and col_headers_id in tables_lookup:
        _, _, col_headers_obj = tables_lookup[col_headers_id]
        headers = col_headers_obj.get("headers", [])
        if headers:
            if len(headers) < cols:
                headers.extend(copy.deepcopy(headers[-1]) for _ in range(cols - len(headers)))
            headers = headers[:cols]
            for i, header in enumerate(headers):
                header["index"] = i
                header["numberOfCells"] = 1
                header["size"] = width / cols
            col_headers_obj["headers"] = headers

    if row_headers_id and row_headers_id in tables_lookup:
        _, _, row_headers_obj = tables_lookup[row_headers_id]
        headers = row_headers_obj.get("headers", [])
        if headers:
            if len(headers) < rows:
                headers.extend(copy.deepcopy(headers[-1]) for _ in range(rows - len(headers)))
            headers = headers[:rows]
            for i, header in enumerate(headers):
                header["index"] = i
                header["numberOfCells"] = 1
                header["size"] = height / rows
            row_headers_obj["headers"] = headers

    if tile_id and tile_id in tables_lookup:
        _, _, tile_obj = tables_lookup[tile_id]
        row_infos = tile_obj.get("rowInfos", [])
        if row_infos:
            if len(row_infos) < rows:
                row_infos.extend(copy.deepcopy(row_infos[-1]) for _ in range(rows - len(row_infos)))
            row_infos = row_infos[:rows]
            for i, row_info in enumerate(row_infos):
                row_info["tileRowIndex"] = i
                if "cellCount" in row_info:
                    row_info["cellCount"] = min(row_info.get("cellCount", cols), cols)
            tile_obj["rowInfos"] = row_infos
            tile_obj["numrows"] = rows

    stroke_sidecar_id = model_obj.get("strokeSidecar", {}).get("identifier")
    if stroke_sidecar_id and stroke_sidecar_id in calc_lookup:
        _, stroke_obj = calc_lookup[stroke_sidecar_id]
        stroke_obj["rowCount"] = rows
        stroke_obj["columnCount"] = cols
        for name in ("topRowStrokeLayers", "bottomRowStrokeLayers"):
            if name in stroke_obj:
                stroke_obj[name] = ensure_ref_list_length(stroke_obj[name], rows)
        for name in ("leftColumnStrokeLayers", "rightColumnStrokeLayers"):
            if name in stroke_obj:
                stroke_obj[name] = ensure_ref_list_length(stroke_obj[name], cols)

    texts = parse_text_matrix(text_matrix, rows, cols)
    rich_text_table_id = base_store.get("richTextTable", {}).get("identifier")
    updated_rich_text_cells = 0
    if rich_text_table_id and rich_text_table_id in tables_lookup:
        rich_path, _, rich_obj = tables_lookup[rich_text_table_id]
        _ = rich_path  # keeps variable explicit for readability in loop below
        entries = sorted(rich_obj.get("entries", []), key=lambda e: int(e.get("key", 0)))
        for i, text_value in enumerate(texts):
            if i >= len(entries):
                break
            payload_id = entries[i].get("richTextPayload", {}).get("identifier")
            if not payload_id or payload_id not in tables_lookup:
                continue
            _, _, payload_obj = tables_lookup[payload_id]
            storage_id = payload_obj.get("storage", {}).get("identifier")
            if not storage_id or storage_id not in tables_lookup:
                continue
            _, _, storage_obj = tables_lookup[storage_id]
            storage_obj["text"] = [text_value]
            normalize_storage_runs(storage_obj)
            updated_rich_text_cells += 1

    string_table_id = base_store.get("stringTable", {}).get("identifier")
    updated_string_cells = 0
    if string_table_id and string_table_id in tables_lookup:
        _, _, string_obj = tables_lookup[string_table_id]
        entries = sorted(string_obj.get("entries", []), key=lambda e: int(e.get("key", 0)))
        for i, text_value in enumerate(texts):
            if i >= len(entries):
                break
            entries[i]["string"] = text_value
            updated_string_cells += 1

    fills = parse_fill_matrix(fill_matrix, rows, cols)
    style_table_id = base_store.get("styleTable", {}).get("identifier")
    applied_fill_styles = 0
    if fills and style_table_id and style_table_id in tables_lookup:
        _, _, style_table_obj = tables_lookup[style_table_id]
        cell_style_ids = []
        seen = set()
        for entry in sorted(style_table_obj.get("entries", []), key=lambda e: int(e.get("key", 0))):
            style_id = entry.get("reference", {}).get("identifier")
            if not style_id or style_id in seen:
                continue
            style_entry = stylesheet_lookup.get(style_id)
            if not style_entry:
                continue
            _, style_obj = style_entry
            if style_obj.get("_pbtype") != "TST.CellStyleArchive":
                continue
            seen.add(style_id)
            cell_style_ids.append(style_id)
            if len(cell_style_ids) >= len(fills):
                break

        for style_id, fill in zip(cell_style_ids, fills):
            _, style_obj = stylesheet_lookup[style_id]
            cell_props = style_obj.setdefault("cellProperties", {})
            cell_props["cellFill"] = {"color": fill}
            applied_fill_styles += 1

    header_fill_applied = 0
    if header_fill:
        header_color = parse_color(header_fill)
        for field in ("headerRowStyle", "headerColumnStyle"):
            style_id = model_obj.get(field, {}).get("identifier")
            if style_id and set_cell_style_fill(stylesheet_lookup, style_id, header_color):
                header_fill_applied += 1

    body_fill_applied = 0
    if body_fill:
        body_color = parse_color(body_fill)
        for field in ("bodyCellStyle", "footerRowStyle"):
            style_id = model_obj.get(field, {}).get("identifier")
            if style_id and set_cell_style_fill(stylesheet_lookup, style_id, body_color):
                body_fill_applied += 1

    border_runs_touched = 0
    if border_color or border_width is not None:
        stroke_sidecar_id = model_obj.get("strokeSidecar", {}).get("identifier")
        stroke_color_obj = parse_color(border_color) if border_color else None
        if stroke_sidecar_id and stroke_sidecar_id in calc_lookup:
            _, stroke_obj = calc_lookup[stroke_sidecar_id]
            layer_ids: set[str] = set()
            for name in (
                "topRowStrokeLayers",
                "bottomRowStrokeLayers",
                "leftColumnStrokeLayers",
                "rightColumnStrokeLayers",
            ):
                for ref in stroke_obj.get(name, []):
                    lid = ref.get("identifier")
                    if lid:
                        layer_ids.add(lid)
            for layer_id in layer_ids:
                layer_entry = calc_lookup.get(layer_id)
                if not layer_entry:
                    continue
                _, layer_obj = layer_entry
                if layer_obj.get("_pbtype") != "TST.StrokeLayerArchive":
                    continue
                border_runs_touched += set_stroke_layer_style(
                    layer_obj, stroke_color_obj, border_width
                )

    pkg_meta["lastObjectIdentifier"] = max(
        int(pkg_meta.get("lastObjectIdentifier", 0)),
        int(max_id),
    )

    dump_yaml(slide_path, slide_data)
    dump_yaml(calc_path, calc_data)
    dump_yaml(meta_path, metadata_data)
    dump_yaml(stylesheet_path, stylesheet_data)
    for path, data in table_files.items():
        dump_yaml(path, data)

    mode = "created new table (independent model)" if (created_new_table and clone_model) else (
        "created new table (shared model)" if created_new_table else "updated existing table"
    )
    print(f"✓ {mode}")
    print(f"  slide: {slide_id}")
    print(f"  table: {target_table_id} (seed: {seed_table_id})")
    print(f"  rows x cols: {rows} x {cols}")
    print(f"  header rows x cols: {header_rows} x {header_cols}")
    print(f"  geometry: x={x:.2f}, y={y:.2f}, width={width:.2f}, height={height:.2f}")
    print(f"  text updates: rich={updated_rich_text_cells}, string={updated_string_cells}")
    if text_matrix and updated_rich_text_cells < (rows * cols):
        print("  warning: fewer rich-text payload slots than requested cells")
    if fills:
        print(f"  fill updates: {applied_fill_styles}")
        if applied_fill_styles < len(fills):
            print("  warning: fewer distinct cell style refs than requested fill cells")
    if header_fill:
        print(f"  header fill styles updated: {header_fill_applied}")
    if body_fill:
        print(f"  body fill styles updated: {body_fill_applied}")
    if border_color or border_width is not None:
        print(f"  border runs updated: {border_runs_touched}")
    if created_new_table and not clone_model:
        print("  note: rows/text/fills are model-level and affect other tables sharing this model")
    if clone_model:
        print("  clone-model: enabled (model/data/style/stroke graph cloned)")


def main() -> None:
    parser = argparse.ArgumentParser(description="Add/configure a table in an unpacked Keynote deck")
    parser.add_argument("unpacked_dir", help="Path to unpacked Keynote directory")
    parser.add_argument("--rows", type=int, default=2, help="Number of rows (default: 2)")
    parser.add_argument("--cols", type=int, default=2, help="Number of columns (default: 2)")
    parser.add_argument("--header-rows", type=int, default=0, help="Header rows (default: 0)")
    parser.add_argument("--header-cols", type=int, default=0, help="Header columns (default: 0)")
    parser.add_argument("--x", type=float, default=120.0, help="X position (default: 120)")
    parser.add_argument("--y", type=float, default=220.0, help="Y position (default: 220)")
    parser.add_argument("--width", type=float, default=800.0, help="Table width (default: 800)")
    parser.add_argument("--height", type=float, default=320.0, help="Table height (default: 320)")
    parser.add_argument(
        "--text-matrix",
        help="Cell text matrix, row-major with ';' rows and '|' cols. Example: 'A|B;C|D'",
    )
    parser.add_argument(
        "--fill-matrix",
        help="Cell fill color matrix, same format as text. Example: 'red|blue;#00FF00|yellow'",
    )
    parser.add_argument("--header-fill", help="Header fill color (hex/rgb/name)")
    parser.add_argument("--body-fill", help="Body/footer fill color (hex/rgb/name)")
    parser.add_argument("--border-color", help="Border color (hex/rgb/name)")
    parser.add_argument("--border-width", type=float, help="Border width in points")
    parser.add_argument(
        "--clone-model",
        action="store_true",
        help="Clone table model/data/style/strokes for independent edits (new table only)",
    )
    parser.add_argument("--slide", help="Slide archive ID or Slide-<id> (default: first slide)")
    parser.add_argument(
        "--in-place",
        action="store_true",
        help="Modify seed table in place instead of duplicating a new drawable",
    )
    args = parser.parse_args()

    if args.rows <= 0 or args.cols <= 0:
        raise ValueError("rows and cols must be > 0")
    if args.header_rows < 0 or args.header_cols < 0:
        raise ValueError("header rows/cols must be >= 0")
    if args.border_width is not None and args.border_width < 0:
        raise ValueError("border width must be >= 0")
    if args.in_place and args.clone_model:
        raise ValueError("--clone-model cannot be used with --in-place")

    add_table(
        unpacked_dir=args.unpacked_dir,
        rows=args.rows,
        cols=args.cols,
        header_rows=args.header_rows,
        header_cols=args.header_cols,
        x=args.x,
        y=args.y,
        width=args.width,
        height=args.height,
        text_matrix=args.text_matrix,
        fill_matrix=args.fill_matrix,
        header_fill=args.header_fill,
        body_fill=args.body_fill,
        border_color=args.border_color,
        border_width=args.border_width,
        clone_model=args.clone_model,
        slide_hint=args.slide,
        in_place=args.in_place,
    )


if __name__ == "__main__":
    main()
