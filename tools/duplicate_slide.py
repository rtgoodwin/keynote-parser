#!/usr/bin/env python3
"""
Duplicate a slide in an unpacked Keynote presentation.
"""

import argparse
import copy
from pathlib import Path
import yaml
import uuid


def generate_uuid():
    u = uuid.uuid4()
    return {
        "lower": str(u.int & 0xFFFFFFFFFFFFFFFF),
        "upper": str((u.int >> 64) & 0xFFFFFFFFFFFFFFFF)
    }


def load_yaml(path: Path) -> dict:
    return yaml.safe_load(path.read_text()) or {}


def save_yaml(path: Path, data: dict):
    path.write_text(yaml.dump(data, default_flow_style=False, 
                              allow_unicode=True, sort_keys=False, width=1000000))


def find_max_id(unpacked_dir: Path) -> int:
    max_id = 0
    for yaml_file in (unpacked_dir / "Index").glob("*.yaml"):
        data = load_yaml(yaml_file)
        for chunk in data.get("chunks", []):
            for archive in chunk.get("archives", []):
                aid = archive.get("header", {}).get("identifier")
                if aid:
                    try:
                        max_id = max(max_id, int(aid))
                    except:
                        pass
    return max_id


def collect_slide_archives(unpacked_dir: Path, slide_id: str) -> dict[str, dict]:
    archives = {}
    slide_file = unpacked_dir / "Index" / f"Slide-{slide_id}.iwa.yaml"
    if not slide_file.exists():
        raise ValueError(f"Slide file not found: {slide_file}")
    
    data = load_yaml(slide_file)
    for chunk in data.get("chunks", []):
        for archive in chunk.get("archives", []):
            aid = str(archive.get("header", {}).get("identifier", ""))
            if aid:
                archives[aid] = archive
    return archives


def rewrite_ids(obj, id_map: dict[str, str]):
    if isinstance(obj, dict):
        if "identifier" in obj:
            old_id = str(obj["identifier"])
            if old_id in id_map:
                obj["identifier"] = id_map[old_id]
        for value in obj.values():
            rewrite_ids(value, id_map)
    elif isinstance(obj, list):
        for i, item in enumerate(obj):
            if isinstance(item, (str, int)):
                str_item = str(item)
                if str_item in id_map:
                    obj[i] = id_map[str_item]
            else:
                rewrite_ids(item, id_map)


def add_to_metadata(unpacked_dir: Path, source_slide_id: str, new_slide_id: str, id_map: dict[str, str]):
    """Add new slide to Metadata.iwa components array."""
    metadata_path = unpacked_dir / "Index" / "Metadata.iwa.yaml"
    if not metadata_path.exists():
        print("  Warning: Metadata.iwa.yaml not found")
        return
    
    data = load_yaml(metadata_path)
    
    for chunk in data.get("chunks", []):
        for archive in chunk.get("archives", []):
            for obj in archive.get("objects", []):
                if obj.get("_pbtype") == "TSP.PackageMetadata":
                    components = obj.get("components", [])
                    
                    # Find source slide component to copy structure
                    source_comp = None
                    for comp in components:
                        if str(comp.get("identifier")) == source_slide_id:
                            source_comp = comp
                            break
                    
                    if source_comp:
                        # Clone and update
                        new_comp = copy.deepcopy(source_comp)
                        new_comp["identifier"] = new_slide_id
                        new_comp["locator"] = f"Slide-{new_slide_id}"
                        
                        # Rewrite objectUuidMapEntries identifiers and generate new UUIDs
                        if "objectUuidMapEntries" in new_comp:
                            for entry in new_comp["objectUuidMapEntries"]:
                                old_id = str(entry.get("identifier", ""))
                                if old_id in id_map:
                                    entry["identifier"] = id_map[old_id]
                                    # Generate new UUID to avoid duplicates
                                    entry["uuid"] = generate_uuid()
                        
                        # Rewrite externalReferences
                        # (keep componentIdentifier pointing to shared resources like stylesheet)
                        if "externalReferences" in new_comp:
                            for ref in new_comp["externalReferences"]:
                                old_obj = str(ref.get("objectIdentifier", ""))
                                if old_obj in id_map:
                                    ref["objectIdentifier"] = id_map[old_obj]
                        
                        components.append(new_comp)
                    else:
                        # Minimal entry
                        components.append({
                            "identifier": new_slide_id,
                            "isStoredOutsideObjectArchive": False,
                            "locator": f"Slide-{new_slide_id}",
                            "documentReadVersion": [2, 0, 0],
                            "documentWriteVersion": [2, 0, 0],
                        })
                    
                    save_yaml(metadata_path, data)
                    print(f"  Added to Metadata: Slide-{new_slide_id}")
                    return
    
    print("  Warning: Could not find TSP.PackageMetadata")


def update_document_metadata_component(unpacked_dir: Path, new_node_id: str, new_slide_id: str):
    """Add new slide node to Document component in Metadata.iwa."""
    metadata_path = unpacked_dir / "Index" / "Metadata.iwa.yaml"
    if not metadata_path.exists():
        return
    
    data = load_yaml(metadata_path)
    
    for chunk in data.get("chunks", []):
        for archive in chunk.get("archives", []):
            for obj in archive.get("objects", []):
                if obj.get("_pbtype") == "TSP.PackageMetadata":
                    for comp in obj.get("components", []):
                        # Identify Document component by preferredLocator or identifier 1
                        if comp.get("preferredLocator") == "Document" or str(comp.get("identifier")) == "1":
                            # Add to objectUuidMapEntries
                            if "objectUuidMapEntries" not in comp:
                                comp["objectUuidMapEntries"] = []
                            
                            # check if already exists (unlikely for new ID)
                            exists = False
                            for entry in comp["objectUuidMapEntries"]:
                                if str(entry.get("identifier")) == new_node_id:
                                    exists = True
                                    break
                            
                            if not exists:
                                comp["objectUuidMapEntries"].append({
                                    "identifier": new_node_id,
                                    "uuid": generate_uuid()
                                })
                                print(f"  Added node {new_node_id} to Document metadata UUID map")
                            
                            # Add to externalReferences
                            if "externalReferences" not in comp:
                                comp["externalReferences"] = []
                            
                            # Check if already exists in externalReferences
                            ref_exists = False
                            for ref in comp["externalReferences"]:
                                if str(ref.get("componentIdentifier")) == new_slide_id:
                                    ref_exists = True
                                    break
                            
                            if not ref_exists:
                                comp["externalReferences"].append({
                                    "componentIdentifier": new_slide_id
                                })
                                print(f"  Added slide {new_slide_id} to Document metadata external references")
                            
                            save_yaml(metadata_path, data)
                            return


def duplicate_slide(unpacked_dir: Path, source_index: int, position: int | None = None):
    unpacked_dir = Path(unpacked_dir)
    
    doc_path = unpacked_dir / "Index" / "Document.iwa.yaml"
    doc_data = load_yaml(doc_path)
    
    # Find ShowArchive
    show_archive = None
    show_obj = None
    for chunk in doc_data.get("chunks", []):
        for archive in chunk.get("archives", []):
            obj = (archive.get("objects") or [{}])[0]
            if obj.get("_pbtype") == "KN.ShowArchive":
                show_archive = archive
                show_obj = obj
                break
    
    if not show_obj:
        raise ValueError("Could not find KN.ShowArchive")
    
    slide_refs = show_obj.get("slideTree", {}).get("slides", [])
    if source_index < 1 or source_index > len(slide_refs):
        raise ValueError(f"Invalid source index {source_index}")
    
    source_node_id = str(slide_refs[source_index - 1].get("identifier", ""))
    
    # Find SlideNodeArchive
    node_archive = None
    for chunk in doc_data.get("chunks", []):
        for archive in chunk.get("archives", []):
            if str(archive.get("header", {}).get("identifier")) == source_node_id:
                node_archive = archive
                break
    
    if not node_archive:
        raise ValueError(f"SlideNodeArchive {source_node_id} not found")
    
    node_obj = (node_archive.get("objects") or [{}])[0]
    source_slide_id = str(node_obj.get("slide", {}).get("identifier", ""))
    
    print(f"Duplicating slide {source_index}:")
    print(f"  Node: {source_node_id}, Slide: {source_slide_id}")
    
    slide_archives = collect_slide_archives(unpacked_dir, source_slide_id)
    print(f"  Archives: {len(slide_archives)}")
    
    # Create ID map
    max_id = find_max_id(unpacked_dir)
    id_map = {}
    next_id = max_id + 1
    
    id_map[source_node_id] = str(next_id)
    new_node_id = str(next_id)
    next_id += 1
    
    for old_id in slide_archives:
        id_map[old_id] = str(next_id)
        next_id += 1
    
    new_slide_id = id_map[source_slide_id]
    print(f"  New: Node={new_node_id}, Slide={new_slide_id}")
    
    # Clone node
    new_node = copy.deepcopy(node_archive)
    new_node["header"]["identifier"] = new_node_id
    rewrite_ids(new_node, id_map)
    
    # Clone slide archives
    new_slide_archives = []
    for old_id, archive in slide_archives.items():
        new_archive = copy.deepcopy(archive)
        new_archive["header"]["identifier"] = id_map[old_id]
        rewrite_ids(new_archive, id_map)
        new_slide_archives.append(new_archive)
    
    # Update Document.iwa
    doc_data["chunks"][0]["archives"].append(new_node)
    
    insert_pos = position - 1 if position else source_index
    insert_pos = max(0, min(insert_pos, len(slide_refs)))
    slide_refs.insert(insert_pos, {"identifier": new_node_id})
    
    for msg in show_archive.get("header", {}).get("messageInfos", []):
        refs = msg.get("objectReferences", [])
        if source_node_id in [str(r) for r in refs]:
            refs.append(new_node_id)
    
    save_yaml(doc_path, doc_data)
    
    # Create new slide file
    new_slide_file = unpacked_dir / "Index" / f"Slide-{new_slide_id}.iwa.yaml"
    save_yaml(new_slide_file, {"chunks": [{"archives": new_slide_archives}]})
    print(f"  Created {new_slide_file.name}")
    
    # Update Metadata.iwa
    add_to_metadata(unpacked_dir, source_slide_id, new_slide_id, id_map)
    update_document_metadata_component(unpacked_dir, new_node_id, new_slide_id)
    
    # Update lastObjectIdentifier to max of all new IDs
    max_new_id = max(int(v) for v in id_map.values())
    metadata_path = unpacked_dir / "Index" / "Metadata.iwa.yaml"
    meta_data = load_yaml(metadata_path)
    for chunk in meta_data.get("chunks", []):
        for archive in chunk.get("archives", []):
            for obj in archive.get("objects", []):
                if obj.get("_pbtype") == "TSP.PackageMetadata":
                    current = int(obj.get("lastObjectIdentifier", 0))
                    if max_new_id > current:
                        obj["lastObjectIdentifier"] = str(max_new_id)
                        print(f"  Updated lastObjectIdentifier: {current} → {max_new_id}")
    save_yaml(metadata_path, meta_data)
    
    print(f"\n✓ Duplicated slide {source_index} → position {insert_pos + 1}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("unpacked_dir")
    parser.add_argument("--source", "-s", type=int, required=True)
    parser.add_argument("--position", "-p", type=int)
    args = parser.parse_args()
    duplicate_slide(Path(args.unpacked_dir), args.source, args.position)


if __name__ == "__main__":
    main()
