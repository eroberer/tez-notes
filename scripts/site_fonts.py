#!/usr/bin/env python3
"""Makes the website's self-hosted fonts (docs/fonts/*.woff2).

    python3 scripts/site_fonts.py <folder with the variable TTFs>

The folder holds the Google Fonts sources (github.com/google/fonts, OFL):
Inter[opsz,wght].ttf, Newsreader[opsz,wght].ttf and
Newsreader-Italic[opsz,wght].ttf. Each is cut to the weights the site uses
and to Latin + Turkish characters, then saved as WOFF2.
Needs fontTools and brotli (pip install fonttools brotli, in a virtualenv).
"""
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

OUT = Path(__file__).resolve().parent.parent / "docs" / "fonts"
# Basic Latin, Latin-1, Turkish letters, dashes, quotes, bullets, ellipsis, arrows.
UNICODES = (
    list(range(0x20, 0x7F))
    + list(range(0xA0, 0x100))
    + [0x011E, 0x011F, 0x0130, 0x0131, 0x015E, 0x015F]
    + [0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2026, 0x2192, 0x2212]
)
FONTS = {
    "inter.woff2": ("Inter[opsz,wght].ttf", {"wght": (400, 500), "opsz": 14}),
    "newsreader.woff2": ("Newsreader[opsz,wght].ttf", {"wght": 400, "opsz": 36}),
    "newsreader-italic.woff2": ("Newsreader-Italic[opsz,wght].ttf", {"wght": 500, "opsz": 36}),
}


def main(src: Path) -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name, (ttf, axes) in FONTS.items():
        font = TTFont(src / ttf)
        opts = subset.Options()
        opts.flavor = "woff2"
        opts.layout_features = ["kern", "liga", "calt", "locl", "case", "tnum"]
        opts.name_IDs = [0, 1, 2, 3, 4, 5, 6]
        opts.notdef_outline = True
        s = subset.Subsetter(opts)
        s.populate(unicodes=UNICODES)
        s.subset(font)
        font = instancer.instantiateVariableFont(font, axes)
        font.flavor = "woff2"
        out = OUT / name
        font.save(str(out))
        print(out.relative_to(OUT.parent.parent), out.stat().st_size // 1024, "KB")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(Path(sys.argv[1]))
