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
        print(f"Error: {result.stderr[:200]}")
    return result

def main():
    output = sys.argv[1] if len(sys.argv) > 1 else "/tmp/keynote_kitchen_sink.key"
    
    print("🍳 Keynote Kitchen Sink Demo")
    print("=" * 50)
    
    work_dir = Path(tempfile.mkdtemp(prefix="keynote_demo_"))
    tools_dir = Path(__file__).parent
    
    print(f"\n📦 Unpacking template...")
    run(["keynote-parser", "unpack", TEMPLATE, "-o", str(work_dir)])
    
    # Row 1: Basic shapes
    print(f"\n🎨 Row 1: Basic shapes...")
    shapes = [
        ("rect", 50, 40, 90, 50, "red", {}),
        ("oval", 150, 40, 90, 50, "orange", {}),
        ("circle", 250, 40, 50, 50, "yellow", {}),
        ("roundrect", 310, 40, 90, 50, "green", {"--radius": "10"}),
        ("triangle", 410, 40, 70, 50, "cyan", {}),
        ("star", 490, 40, 55, 55, "blue", {}),
    ]
    for shape, x, y, w, h, color, extra in shapes:
        cmd = ["python", str(tools_dir / "add_shape.py"), str(work_dir),
               "-t", shape, "--x", str(x), "--y", str(y), "-w", str(w), "-H", str(h), "-c", color]
        for k, v in extra.items():
            cmd.extend([k, v])
        run(cmd)
    
    # Row 2: Gradients
    print(f"   Row 2: Gradients...")
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "rect", "--x", "50", "--y", "110", "-w", "150", "-H", "60",
         "--gradient", "red,yellow,green"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "oval", "--x", "220", "--y", "110", "-w", "80", "-H", "80",
         "--gradient", "blue,white", "--gradient-type", "radial"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "rect", "--x", "320", "--y", "110", "-w", "120", "-H", "60",
         "--gradient", "purple,orange", "--gradient-angle", "45"])
    
    # Row 2 continued: Opacity + rotation
    print(f"   Row 2: Opacity & rotation...")
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "rect", "--x", "460", "--y", "100", "-w", "70", "-H", "70", "-c", "red"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "rect", "--x", "490", "--y", "120", "-w", "70", "-H", "70", "-c", "blue", "--opacity", "0.5"])
    
    # Row 3: Text
    print(f"\n📝 Row 3: Text styles...")
    run(["python", str(tools_dir / "add_text_box.py"), str(work_dir),
         "--text", "Kitchen Sink Demo", "--style", "title", "--x", "50", "--y", "200", "--width", "450"])
    run(["python", str(tools_dir / "add_text_box.py"), str(work_dir),
         "--text", "8 shapes • gradients • opacity • rotation • strokes",
         "--style", "body", "--x", "50", "--y", "270", "--width", "500"])
    
    # Row 4: Color palette + stroke
    print(f"   Row 4: Color palette...")
    colors = ["#FF0000", "#FF7F00", "#FFFF00", "#00FF00", "#0000FF", "#4B0082", "#9400D3"]
    for i, c in enumerate(colors):
        run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
             "-t", "rect", "--x", str(50 + i * 40), "--y", "330", "-w", "35", "-H", "25", "-c", c])
    
    # Stroke demo
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "roundrect", "--x", "340", "--y", "320", "-w", "100", "-H", "45",
         "-c", "#FFFFCC", "--stroke-width", "3", "--stroke-color", "#666666", "--radius", "8"])
    
    # Rotated arrow
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "arrow", "--x", "470", "--y", "310", "-w", "80", "-H", "50", "-c", "purple", "--angle", "15"])
    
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
