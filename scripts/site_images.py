#!/usr/bin/env python3
"""Turns the PNG captures from scripts/screenshots.sh into the website images.

    python3 scripts/site_images.py <capture folder>

The folder holds <scene>.png (light theme) and <scene>-dark.png. Writes
docs/screenshots/<scene>[-dark]-<width>.webp for each width the page's
srcset uses, and docs/og.jpg (link previews) from the light notes scene.
Needs Pillow (pip install pillow, in a virtualenv).
"""
import sys
from pathlib import Path

from PIL import Image

WIDTHS = (960, 1600, 2720)
OUT = Path(__file__).resolve().parent.parent / "docs"


def main(src: Path) -> None:
    (OUT / "screenshots").mkdir(exist_ok=True)
    for png in sorted(src.glob("*.png")):
        im = Image.open(png).convert("RGB")
        for w in WIDTHS:
            out = OUT / "screenshots" / f"{png.stem}-{w}.webp"
            if w == im.width:
                # The capture's own size: lossless keeps text sharp and, with
                # the flat UI colors, is smaller than lossy.
                im.save(out, "WEBP", lossless=True, quality=100, method=6)
            else:
                h = round(im.height * w / im.width)
                im.resize((w, h), Image.LANCZOS).save(out, "WEBP", quality=95, method=6)
            print(out.relative_to(OUT.parent), out.stat().st_size // 1024, "KB")
        if png.stem == "notes":
            og = im.resize((1200, round(im.height * 1200 / im.width)), Image.LANCZOS).crop((0, 0, 1200, 630))
            og.save(OUT / "og.jpg", "JPEG", quality=85, optimize=True, progressive=True)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(Path(sys.argv[1]))
