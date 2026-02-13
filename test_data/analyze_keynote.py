#!/usr/bin/env python3
"""Analyze Keynote YAML structure and load into DuckDB for exploration."""

import yaml
import os
import re
import duckdb
from pathlib import Path
from collections import defaultdict

def extract_identifiers(obj, path=""):
    """Recursively extract all identifier references from an object."""
    refs = []
    if isinstance(obj, dict):
        if 'identifier' in obj and len(obj) == 1:
            # This is a reference like {identifier: '123'}
            refs.append(('ref', obj['identifier'], path))
        else:
            for k, v in obj.items():
                refs.extend(extract_identifiers(v, f"{path}.{k}" if path else k))
    elif isinstance(obj, list):
        for i, item in enumerate(obj):
            refs.extend(extract_identifiers(item, f"{path}[{i}]"))
    return refs

def parse_yaml_files(unpacked_dir):
    """Parse all YAML files and extract structure."""
    objects = []  # (file, archive_id, obj_index, pbtype, raw_size)
    references = []  # (from_id, to_id, field_path)
    headers = []  # (archive_id, type_num, version, obj_refs_count)
    
    yaml_files = list(Path(unpacked_dir).rglob("*.yaml"))
    
    for yaml_path in yaml_files:
        rel_path = str(yaml_path.relative_to(unpacked_dir))
        try:
            with open(yaml_path) as f:
                content = yaml.safe_load(f)
        except Exception as e:
            print(f"Error parsing {rel_path}: {e}")
            continue
        
        if not content or 'chunks' not in content:
            continue
            
        for chunk in content.get('chunks', []):
            for archive in chunk.get('archives', []):
                header = archive.get('header', {})
                archive_id = header.get('identifier', 'unknown')
                
                # Extract header info
                for msg_info in header.get('messageInfos', []):
                    type_num = msg_info.get('type', 0)
                    version = '.'.join(map(str, msg_info.get('version', [])))
                    obj_refs = msg_info.get('objectReferences', [])
                    headers.append((archive_id, type_num, version, len(obj_refs), rel_path))
                    
                    # Add object references from header
                    for ref_id in obj_refs:
                        references.append((archive_id, str(ref_id), 'header.objectReferences'))
                
                # Extract objects
                for idx, obj in enumerate(archive.get('objects', [])):
                    if isinstance(obj, dict):
                        pbtype = obj.get('_pbtype', 'unknown')
                        raw_size = len(str(obj))
                        objects.append((rel_path, archive_id, idx, pbtype, raw_size))
                        
                        # Extract references from object
                        refs = extract_identifiers(obj)
                        for ref_type, ref_id, ref_path in refs:
                            if ref_type == 'ref':
                                references.append((archive_id, str(ref_id), ref_path))
    
    return objects, references, headers

def main():
    unpacked_dir = "/tmp/proper_unpacked"
    db_path = "/tmp/keynote_analysis.db"
    
    print("Parsing YAML files...")
    objects, references, headers = parse_yaml_files(unpacked_dir)
    
    print(f"Found {len(objects)} objects, {len(references)} references, {len(headers)} headers")
    
    # Load into DuckDB
    print(f"Loading into DuckDB at {db_path}...")
    con = duckdb.connect(db_path)
    
    # Create tables
    con.execute("DROP TABLE IF EXISTS objects")
    con.execute("DROP TABLE IF EXISTS refs")  
    con.execute("DROP TABLE IF EXISTS headers")
    
    con.execute("""
        CREATE TABLE objects (
            file VARCHAR,
            archive_id VARCHAR,
            obj_index INTEGER,
            pbtype VARCHAR,
            raw_size INTEGER
        )
    """)
    
    con.execute("""
        CREATE TABLE refs (
            from_id VARCHAR,
            to_id VARCHAR,
            field_path VARCHAR
        )
    """)
    
    con.execute("""
        CREATE TABLE headers (
            archive_id VARCHAR,
            type_num INTEGER,
            version VARCHAR,
            obj_refs_count INTEGER,
            file VARCHAR
        )
    """)
    
    # Insert data
    con.executemany("INSERT INTO objects VALUES (?, ?, ?, ?, ?)", objects)
    con.executemany("INSERT INTO refs VALUES (?, ?, ?)", references)
    con.executemany("INSERT INTO headers VALUES (?, ?, ?, ?, ?)", headers)
    
    print("Done! Database ready at", db_path)
    
    # Quick stats
    print("\n=== Quick Stats ===")
    print(con.execute("SELECT COUNT(DISTINCT archive_id) as unique_archives FROM objects").fetchone())
    print(con.execute("SELECT COUNT(*) as total_refs FROM refs").fetchone())
    print(con.execute("SELECT pbtype, COUNT(*) as cnt FROM objects GROUP BY pbtype ORDER BY cnt DESC LIMIT 10").fetchdf())

if __name__ == "__main__":
    main()
