#!/usr/bin/env python3
"""Write crates/tez-app/assets/THIRD_PARTY_LICENSES.txt.

The file lists the licenses of everything built into Tez: the bundled fonts
and every Rust crate that ships in tez.exe / Tez.app (both release targets,
no build or dev dependencies). The app shows it in Settings → About →
License, and the release zips carry it next to LICENSE.

Needs cargo-about (pinned to the version the release workflow uses):

    cargo install cargo-about --version 0.9.3 --locked --features cli
    python3 scripts/third_party_licenses.py           # rewrite the file
    python3 scripts/third_party_licenses.py --check   # fail if it is stale

Run it after changing dependencies (Cargo.toml / Cargo.lock) and commit the
result. Lines are wrapped at WIDTH so the app can draw one line per row.
"""

import re
import subprocess
import sys
import textwrap
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP = ROOT / "crates" / "tez-app"
OUT = APP / "assets" / "THIRD_PARTY_LICENSES.txt"
FONTS = [
    ("Inter", "Inter-OFL.txt"),
    ("JetBrains Mono", "JetBrainsMono-OFL.txt"),
    ("Newsreader", "Newsreader-OFL.txt"),
]
WIDTH = 90
RULE = "=" * WIDTH


def crates_report() -> str:
    cmd = [
        "cargo", "about", "generate", "--frozen", "--fail",
        "-m", str(APP / "Cargo.toml"),
        "-c", str(APP / "about.toml"),
        str(APP / "about.hbs"),
    ]
    try:
        return subprocess.run(cmd, cwd=ROOT, check=True, capture_output=True, text=True).stdout
    except FileNotFoundError:
        sys.exit("cargo not found")
    except subprocess.CalledProcessError as e:
        sys.exit(f"cargo about failed (is cargo-about 0.9.3 installed?)\n{e.stderr}")


def wrap(text: str) -> str:
    """Plain LF text, no tabs or trailing spaces, lines at most WIDTH wide
    (except words that can't be split, like long URLs), at most one blank
    line in a row."""
    out = []
    for line in text.replace("\r\n", "\n").replace("\r", "\n").expandtabs(4).split("\n"):
        line = line.rstrip()
        if len(line) <= WIDTH:
            out.append(line)
            continue
        indent = line[: len(line) - len(line.lstrip())]
        out.extend(textwrap.wrap(line, WIDTH, initial_indent="", subsequent_indent=indent,
                                 break_long_words=False, break_on_hyphens=False) or [""])
    return re.sub(r"\n{3,}", "\n\n", "\n".join(out)).strip("\n") + "\n"


def build() -> str:
    parts = [
        "Third-party software in Tez",
        "",
        "Tez is released under the MIT License (see LICENSE). It is built with the",
        "open source software below; each part is listed with its license.",
        "SQLite, compiled in through libsqlite3-sys, is in the public domain.",
        "",
        RULE,
        "Fonts",
        RULE,
    ]
    for name, file in FONTS:
        parts += ["", f"{name} (SIL Open Font License 1.1)", "", (APP / "assets" / "fonts" / file).read_text(encoding="utf-8").strip()]
    parts += ["", RULE, "Rust crates", RULE, crates_report()]
    return wrap("\n".join(parts))


def main() -> None:
    text = build()
    if "--check" in sys.argv[1:]:
        current = OUT.read_text(encoding="utf-8") if OUT.exists() else ""
        if current != text:
            sys.exit(f"{OUT.relative_to(ROOT)} is out of date: run python3 scripts/third_party_licenses.py and commit it")
        print(f"{OUT.relative_to(ROOT)} is up to date")
        return
    OUT.write_text(text, encoding="utf-8", newline="\n")
    print(f"{OUT.relative_to(ROOT)}: {len(text.splitlines())} lines, {len(text.encode()) // 1024} KB")


if __name__ == "__main__":
    main()
