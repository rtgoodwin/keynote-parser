#!/usr/bin/env python3
"""
Layout utilities for Keynote slide positioning.

Provides:
- Overlap detection
- Bounds checking (1920x1080 default)
- Grid layout helpers
- Auto-positioning

Usage as module:
    from layout_utils import check_overlap, find_free_space, grid_positions

Usage as CLI:
    python layout_utils.py <unpacked_dir> check --x 100 --y 100 --w 200 --h 100
    python layout_utils.py <unpacked_dir> find-space --w 200 --h 100
    python layout_utils.py <unpacked_dir> grid --rows 3 --cols 4 --w 100 --h 80
"""

import argparse
import json
import subprocess
import sys
from pathlib import Path
from dataclasses import dataclass
from typing import List, Tuple, Optional

# Default slide dimensions
SLIDE_WIDTH = 1920
SLIDE_HEIGHT = 1080
MARGIN = 50  # Default margin from edges


@dataclass
class Rect:
    x: float
    y: float
    width: float
    height: float
    
    @property
    def x2(self) -> float:
        return self.x + self.width
    
    @property
    def y2(self) -> float:
        return self.y + self.height
    
    @property
    def center(self) -> Tuple[float, float]:
        return (self.x + self.width/2, self.y + self.height/2)
    
    def overlaps(self, other: 'Rect') -> bool:
        """Check if this rect overlaps another."""
        if self.x2 <= other.x or other.x2 <= self.x:
            return False
        if self.y2 <= other.y or other.y2 <= self.y:
            return False
        return True
    
    def overlap_area(self, other: 'Rect') -> float:
        """Calculate overlap area with another rect."""
        if not self.overlaps(other):
            return 0
        ox1 = max(self.x, other.x)
        oy1 = max(self.y, other.y)
        ox2 = min(self.x2, other.x2)
        oy2 = min(self.y2, other.y2)
        return (ox2 - ox1) * (oy2 - oy1)
    
    def contains(self, other: 'Rect') -> bool:
        """Check if this rect fully contains another."""
        return (self.x <= other.x and self.y <= other.y and
                self.x2 >= other.x2 and self.y2 >= other.y2)
    
    def fits_in_slide(self, width: float = SLIDE_WIDTH, height: float = SLIDE_HEIGHT) -> bool:
        """Check if rect fits within slide bounds."""
        return self.x >= 0 and self.y >= 0 and self.x2 <= width and self.y2 <= height


def get_existing_bounds(unpacked_dir: Path) -> List[Rect]:
    """Get bounds of all existing objects on slide."""
    tools_dir = Path(__file__).parent
    result = subprocess.run(
        ["python", str(tools_dir / "get_bounds.py"), str(unpacked_dir)],
        capture_output=True, text=True
    )
    if result.returncode != 0:
        return []
    
    bounds = json.loads(result.stdout)
    return [Rect(b['x'], b['y'], b['width'], b['height']) for b in bounds]


def check_overlaps(new_rect: Rect, existing: List[Rect], min_area: float = 100) -> List[Tuple[Rect, float]]:
    """
    Check if new rect overlaps any existing rects.
    Returns list of (overlapping_rect, overlap_area) tuples.
    """
    overlaps = []
    for r in existing:
        area = new_rect.overlap_area(r)
        if area >= min_area:
            overlaps.append((r, area))
    return overlaps


def check_bounds(rect: Rect, width: float = SLIDE_WIDTH, height: float = SLIDE_HEIGHT) -> dict:
    """Check if rect is within slide bounds, return violations."""
    violations = {}
    if rect.x < 0:
        violations['left'] = -rect.x
    if rect.y < 0:
        violations['top'] = -rect.y
    if rect.x2 > width:
        violations['right'] = rect.x2 - width
    if rect.y2 > height:
        violations['bottom'] = rect.y2 - height
    return violations


def find_free_space(width: float, height: float, existing: List[Rect],
                    slide_w: float = SLIDE_WIDTH, slide_h: float = SLIDE_HEIGHT,
                    margin: float = MARGIN, step: float = 50) -> Optional[Tuple[float, float]]:
    """
    Find a free position for an object of given size.
    Scans from top-left, returns first non-overlapping position.
    """
    candidate = Rect(margin, margin, width, height)
    
    for y in range(int(margin), int(slide_h - height - margin), int(step)):
        for x in range(int(margin), int(slide_w - width - margin), int(step)):
            candidate.x = x
            candidate.y = y
            if not any(candidate.overlaps(r) for r in existing):
                return (x, y)
    
    return None  # No free space found


def grid_positions(rows: int, cols: int, cell_w: float, cell_h: float,
                   start_x: float = MARGIN, start_y: float = MARGIN,
                   gap_x: float = 10, gap_y: float = 10) -> List[Tuple[float, float]]:
    """Generate grid of positions for laying out objects."""
    positions = []
    for row in range(rows):
        for col in range(cols):
            x = start_x + col * (cell_w + gap_x)
            y = start_y + row * (cell_h + gap_y)
            positions.append((x, y))
    return positions


def center_position(width: float, height: float,
                    slide_w: float = SLIDE_WIDTH, slide_h: float = SLIDE_HEIGHT) -> Tuple[float, float]:
    """Calculate position to center an object on slide."""
    x = (slide_w - width) / 2
    y = (slide_h - height) / 2
    return (x, y)


def stack_positions(count: int, width: float, height: float,
                    start_x: float = MARGIN, start_y: float = MARGIN,
                    direction: str = 'vertical', gap: float = 10) -> List[Tuple[float, float]]:
    """Generate stacked positions (vertical or horizontal)."""
    positions = []
    for i in range(count):
        if direction == 'vertical':
            positions.append((start_x, start_y + i * (height + gap)))
        else:
            positions.append((start_x + i * (width + gap), start_y))
    return positions


def main():
    parser = argparse.ArgumentParser(description='Layout utilities for Keynote slides')
    parser.add_argument('unpacked_dir', nargs='?', help='Path to unpacked Keynote directory')
    
    subparsers = parser.add_subparsers(dest='command')
    
    # Check overlap command
    check_p = subparsers.add_parser('check', help='Check if position overlaps existing objects')
    check_p.add_argument('--x', type=float, required=True)
    check_p.add_argument('--y', type=float, required=True)
    check_p.add_argument('--width', '-w', type=float, required=True)
    check_p.add_argument('--height', '-H', type=float, required=True)
    
    # Find free space command
    find_p = subparsers.add_parser('find-space', help='Find free position for object')
    find_p.add_argument('--width', '-w', type=float, required=True)
    find_p.add_argument('--height', '-H', type=float, required=True)
    
    # Grid positions command
    grid_p = subparsers.add_parser('grid', help='Generate grid positions')
    grid_p.add_argument('--rows', type=int, required=True)
    grid_p.add_argument('--cols', type=int, required=True)
    grid_p.add_argument('--width', '-w', type=float, required=True)
    grid_p.add_argument('--height', '-H', type=float, required=True)
    grid_p.add_argument('--gap', type=float, default=10)
    grid_p.add_argument('--start-x', type=float, default=MARGIN)
    grid_p.add_argument('--start-y', type=float, default=MARGIN)
    
    # Center command
    center_p = subparsers.add_parser('center', help='Get centered position')
    center_p.add_argument('--width', '-w', type=float, required=True)
    center_p.add_argument('--height', '-H', type=float, required=True)
    
    args = parser.parse_args()
    
    if args.command == 'check':
        if not args.unpacked_dir:
            print("unpacked_dir required for check command")
            sys.exit(1)
        existing = get_existing_bounds(Path(args.unpacked_dir))
        new_rect = Rect(args.x, args.y, args.width, args.height)
        
        # Check bounds
        violations = check_bounds(new_rect)
        if violations:
            print(f"⚠️  Out of bounds: {violations}")
        
        # Check overlaps
        overlaps = check_overlaps(new_rect, existing)
        if overlaps:
            print(f"⚠️  Overlaps {len(overlaps)} object(s):")
            for r, area in overlaps:
                print(f"   ({r.x:.0f},{r.y:.0f}) {r.width:.0f}x{r.height:.0f} - {area:.0f} sq px")
        else:
            print("✅ No overlaps, position OK")
            
    elif args.command == 'find-space':
        if not args.unpacked_dir:
            print("unpacked_dir required for find-space command")
            sys.exit(1)
        existing = get_existing_bounds(Path(args.unpacked_dir))
        pos = find_free_space(args.width, args.height, existing)
        if pos:
            print(json.dumps({'x': pos[0], 'y': pos[1]}))
        else:
            print("No free space found", file=sys.stderr)
            sys.exit(1)
            
    elif args.command == 'grid':
        positions = grid_positions(
            args.rows, args.cols, args.width, args.height,
            args.start_x, args.start_y, args.gap, args.gap
        )
        print(json.dumps([{'x': p[0], 'y': p[1]} for p in positions]))
        
    elif args.command == 'center':
        x, y = center_position(args.width, args.height)
        print(json.dumps({'x': x, 'y': y}))
        
    else:
        parser.print_help()


if __name__ == '__main__':
    main()
