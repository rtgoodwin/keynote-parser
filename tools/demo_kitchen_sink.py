#!/usr/bin/env python3
"""
Kitchen Sink Demo - Shows all Keynote manipulation capabilities.

Usage:
    python tools/demo_kitchen_sink.py [output.key]
"""

import subprocess
import sys
import tempfile
import shutil
from pathlib import Path

TEMPLATE = "/private/tmp/SINGLE_SLIDE_BLANK_v22_body_single_drop_layer.key"

def run(cmd):
    result = subprocess.run(cmd, capture_output=True, text=True)
    if result.returncode != 0:
        print(f"Error: {result.stderr}")
    return result

def main():
    output = sys.argv[1] if len(sys.argv) > 1 else "/tmp/keynote_kitchen_sink.key"
    
    print("🍳 Keynote Kitchen Sink Demo")
    print("=" * 50)
    
    work_dir = Path(tempfile.mkdtemp(prefix="keynote_demo_"))
    tools_dir = Path(__file__).parent
    
    print(f"\n📦 Unpacking template...")
    run(["keynote-parser", "unpack", TEMPLATE, "-o", str(work_dir)])
    
    print(f"\n🎨 Adding shapes (row 1: basic)...")
    shapes = [
        ("rect", 50, 50, 100, 60, "red", {}),
        ("oval", 170, 50, 100, 60, "orange", {}),
        ("circle", 290, 50, 60, 60, "yellow", {}),
        ("roundrect", 370, 50, 100, 60, "green", {"--radius": "12"}),
        ("triangle", 490, 50, 80, 60, "cyan", {}),
    ]
    for shape, x, y, w, h, color, extra in shapes:
        cmd = ["python", str(tools_dir / "add_shape.py"), str(work_dir),
               "-t", shape, "--x", str(x), "--y", str(y), "-w", str(w), "-H", str(h), "-c", color]
        for k, v in extra.items():
            cmd.extend([k, v])
        run(cmd)
    
    print(f"   (row 2: star, arrow, stroke)...")
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "star", "--x", "50", "--y", "130", "-w", "70", "-H", "70", "-c", "blue"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "arrow", "--x", "140", "--y", "140", "-w", "130", "-H", "45", "-c", "purple"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "rect", "--x", "290", "--y", "130", "-w", "100", "-H", "60",
         "-c", "#FFFFCC", "--stroke-width", "4", "--stroke-color", "#666666"])
    
    print(f"   (row 2: opacity demo)...")
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "rect", "--x", "410", "--y", "120", "-w", "80", "-H", "80", "-c", "red"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "rect", "--x", "450", "--y", "140", "-w", "80", "-H", "80", "-c", "blue", "--opacity", "0.5"])
    
    print(f"\n📝 Adding text boxes...")
    run(["python", str(tools_dir / "add_text_box.py"), str(work_dir),
         "--text", "Kitchen Sink Demo", "--style", "title", "--x", "50", "--y", "220", "--width", "500"])
    run(["python", str(tools_dir / "add_text_box.py"), str(work_dir),
         "--text", "Shapes: rect, oval, circle, roundrect, triangle, star, arrow",
         "--style", "body", "--x", "50", "--y", "290", "--width", "550"])
    run(["python", str(tools_dir / "add_text_box.py"), str(work_dir),
         "--text", "Features: colors, strokes, opacity, text styles, precise positioning",
         "--style", "caption", "--x", "50", "--y", "340", "--width", "550"])
    
    print(f"   (color palette)...")
    colors = ["#FF0000", "#FF7F00", "#FFFF00", "#00FF00", "#0000FF", "#4B0082", "#9400D3"]
    for i, c in enumerate(colors):
        run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
             "-t", "rect", "--x", str(50 + i * 42), "--y", "380", "-w", "38", "-H", "25", "-c", c])
    
    print(f"\n📊 Querying bounds...")
    result = run(["python", str(tools_dir / "get_bounds.py"), str(work_dir)])
    import json
    bounds = json.loads(result.stdout)
    print(f"   Created {len(bounds)} objects")
    
    print(f"\n📦 Packing...")
    run(["keynote-parser", "pack", str(work_dir), "-o", output])
    
    shutil.rmtree(work_dir)
    
    print(f"\n✅ Created: {output}")
    print(f"   Run: open {output}")

if __name__ == "__main__":
    main()
