#!/usr/bin/env python3
"""Kitchen Sink Demo - Shows all Keynote manipulation capabilities."""

import subprocess
import sys
import tempfile
import shutil
from pathlib import Path

TEMPLATE = "/private/tmp/SINGLE_SLIDE_BLANK_v22_body_single_drop_layer.key"

def run(cmd):
    subprocess.run(cmd, capture_output=True, text=True)

def main():
    output = sys.argv[1] if len(sys.argv) > 1 else "/tmp/keynote_kitchen_sink.key"
    work_dir = Path(tempfile.mkdtemp(prefix="keynote_demo_"))
    tools_dir = Path(__file__).parent
    
    print("🍳 Building Kitchen Sink Demo...")
    run(["keynote-parser", "unpack", TEMPLATE, "-o", str(work_dir)])
    
    # Row 1 (y=20): Basic shapes
    for i, (shape, color) in enumerate([
        ("rect", "red"), ("oval", "orange"), ("circle", "yellow"),
        ("roundrect", "green"), ("triangle", "cyan"), ("star", "blue")
    ]):
        extra = ["--radius", "8"] if shape == "roundrect" else []
        w = 40 if shape in ("circle", "star") else 60
        run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
             "-t", shape, "--x", str(30 + i*70), "--y", "20", 
             "-w", str(w), "-H", "40", "-c", color] + extra)
    
    # Row 2 (y=75): Gradients + opacity
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "rect", "--x", "30", "--y", "75", "-w", "100", "-H", "45",
         "--gradient", "red,yellow,green"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "oval", "--x", "140", "--y", "75", "-w", "50", "-H", "50",
         "--gradient", "blue,white", "--gradient-type", "radial"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "rect", "--x", "200", "--y", "75", "-w", "85", "-H", "45",
         "--gradient", "purple,orange", "--gradient-angle", "45"])
    # Opacity demo
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "rect", "--x", "300", "--y", "70", "-w", "40", "-H", "40", "-c", "red"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "rect", "--x", "320", "--y", "85", "-w", "40", "-H", "40", "-c", "blue", "--opacity", "0.5"])
    
    # Row 3 (y=140): Title - use "heading" which shows white
    run(["python", str(tools_dir / "add_text_box.py"), str(work_dir),
         "--text", "Kitchen Sink", "--style", "heading", 
         "--x", "30", "--y", "140", "--width", "400", "--height", "60"])
    
    # Row 4 (y=210): Subtitle - use "body" style (shows white)
    run(["python", str(tools_dir / "add_text_box.py"), str(work_dir),
         "--text", "shapes + gradients + opacity + strokes",
         "--style", "body", "--x", "30", "--y", "205", "--width", "450", "--height", "50"])
    
    # Row 5 (y=270): Color palette + extras
    colors = ["#FF0000", "#FF7F00", "#FFFF00", "#00FF00", "#0000FF", "#4B0082", "#9400D3"]
    for i, c in enumerate(colors):
        run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
             "-t", "rect", "--x", str(30 + i*30), "--y", "270", "-w", "26", "-H", "18", "-c", c])
    # Stroke + arrow
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "roundrect", "--x", "250", "--y", "265", "-w", "70", "-H", "28",
         "-c", "#FFFFCC", "--stroke-width", "2", "--stroke-color", "#666", "--radius", "5"])
    run(["python", str(tools_dir / "add_shape.py"), str(work_dir),
         "-t", "arrow", "--x", "330", "--y", "262", "-w", "50", "-H", "30", "-c", "purple", "--angle", "15"])
    
    run(["keynote-parser", "pack", str(work_dir), "-o", output])
    shutil.rmtree(work_dir)
    print(f"✅ Created: {output}")

if __name__ == "__main__":
    main()
