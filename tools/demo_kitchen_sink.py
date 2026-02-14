#!/usr/bin/env python3
"""
Kitchen Sink Demo - Shows all Keynote manipulation capabilities.

Creates a presentation demonstrating:
- All shape types with various colors
- Text boxes with different styles
- Images
- Precise positioning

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
    print(f"  → {' '.join(cmd[:4])}...")
    subprocess.run(cmd, check=True, capture_output=True)

def main():
    output = sys.argv[1] if len(sys.argv) > 1 else "/tmp/keynote_kitchen_sink.key"
    
    print("🍳 Keynote Kitchen Sink Demo")
    print("=" * 50)
    
    # Setup
    work_dir = Path(tempfile.mkdtemp(prefix="keynote_demo_"))
    tools_dir = Path(__file__).parent
    
    print(f"\n📦 Unpacking template...")
    run(["keynote-parser", "unpack", TEMPLATE, "-o", str(work_dir)])
    
    print(f"\n🎨 Adding shapes...")
    # Row 1: Basic shapes
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "rect", "--x", "50", "--y", "50", "-w", "120", "-H", "60", "-c", "red"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "oval", "--x", "190", "--y", "50", "-w", "120", "-H", "60", "-c", "orange"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "circle", "--x", "330", "--y", "50", "-w", "60", "-H", "60", "-c", "yellow"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "roundrect", "--x", "410", "--y", "50", "-w", "120", "-H", "60", "-r", "15", "-c", "green"])
    
    # Row 2: More shapes
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "triangle", "--x", "50", "--y", "130", "-w", "100", "-H", "80", "-c", "cyan"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "star", "--x", "170", "--y", "130", "-w", "80", "-H", "80", "-c", "blue"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "arrow", "--x", "270", "--y", "140", "-w", "150", "-H", "50", "-c", "purple"])
    
    # Row 2: Shape with stroke
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "rect", "--x", "440", "--y", "130", "-w", "100", "-H", "70",
         "-c", "#FFFF99", "--stroke-width", "4", "--stroke-color", "#333333"])
    
    print(f"\n📝 Adding text boxes...")
    run(["python", str(tools_dir / "add_text_box.py"), str(work_dir),
         "--text", "Kitchen Sink Demo", "--style", "title", "--x", "50", "--y", "240", "--width", "500"])
    run(["python", str(tools_dir / "add_text_box.py"), str(work_dir),
         "--text", "Shapes: rect, oval, circle, roundrect, triangle, star, arrow",
         "--style", "body", "--x", "50", "--y", "320", "--width", "600"])
    run(["python", str(tools_dir / "add_text_box.py"), str(work_dir),
         "--text", "Features: colors, strokes, text styles, images, precise positioning",
         "--style", "caption", "--x", "50", "--y", "370", "--width", "600"])
    
    # Color palette demo
    colors = ["#FF0000", "#FF7F00", "#FFFF00", "#00FF00", "#0000FF", "#4B0082", "#9400D3"]
    for i, c in enumerate(colors):
        run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
             "-t", "rect", "--x", str(50 + i * 45), "--y", "420", "-w", "40", "-H", "30", "-c", c])
    
    print(f"\n📊 Querying bounds...")
    result = subprocess.run(
        ["python", str(tools_dir / "get_bounds.py"), str(work_dir)],
        capture_output=True, text=True
    )
    import json
    bounds = json.loads(result.stdout)
    print(f"  Created {len(bounds)} objects")
    
    print(f"\n📦 Packing result...")
    run(["keynote-parser", "pack", str(work_dir), "-o", output])
    
    # Cleanup
    shutil.rmtree(work_dir)
    
    print(f"\n✅ Created: {output}")
    print(f"   Open with: open {output}")
    
    return output

if __name__ == "__main__":
    main()
