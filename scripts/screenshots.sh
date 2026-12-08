#!/bin/sh
# Retakes the website / README screenshots from the real app on demo data,
# in the light and the dark theme, and writes them as WebP in
# docs/screenshots (scripts/site_images.py). macOS only (uses
# screencapture); the screen must be unlocked. Debug build: the TEZ_SHOT
# scenes exist only there. Needs a python3 with Pillow (set PYTHON to it).
#
#   scripts/screenshots.sh            # all scenes
#   scripts/screenshots.sh notes card # some of them
#   SHOT_LANG=tr scripts/screenshots.sh   # Turkish demo data (default: en)
#
# Scenes: notes, notes-menu, board, card, search, board-add (not used on
# the site).
set -eu
cd "$(dirname "$0")/.."
PY=${PYTHON:-python3}
"$PY" -c "import PIL" 2>/dev/null || { echo "needs Pillow: PYTHON=/path/to/venv/bin/python $0" >&2; exit 1; }

FEATURES=""
xcrun -f metal >/dev/null 2>&1 || FEATURES="--features tez-app/runtime-shaders"
cargo build -q -p tez-app $FEATURES

WORK=$(mktemp -d)
trap 'pkill -x tez 2>/dev/null || true; rm -rf "$WORK"' EXIT
cat > "$WORK/winid.swift" <<'SWIFT'
import CoreGraphics
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
for w in list where (w[kCGWindowOwnerName as String] as? String) == "tez" { print(w[kCGWindowNumber as String]!) }
SWIFT
swiftc -O "$WORK/winid.swift" -o "$WORK/winid" 2>/dev/null
mkdir "$WORK/png"

SCENES=${*:-"notes notes-menu board card search"}
for theme in light dark; do
  for scene in $SCENES; do
    rm -rf "$WORK/data"
    cargo run -q -p tez-core --example demo_data -- "$WORK/data" $theme "${SHOT_LANG:-en}" >/dev/null
    pkill -x tez 2>/dev/null || true
    # The data folder stays locked until the previous app has exited.
    while pgrep -x tez >/dev/null; do sleep 0.2; done
    shot=$scene
    [ "$scene" = notes-menu ] && shot=menu
    TEZ_SHOT=$shot TEZ_DATA_DIR="$WORK/data" ./target/debug/tez >/dev/null 2>&1 &
    i=0
    until [ -n "$("$WORK/winid")" ] || [ $i -ge 30 ]; do sleep 1; i=$((i + 1)); done
    sleep 4
    name=$scene
    [ $theme = dark ] && name=$scene-dark
    # The window list can lag behind a new window: try a few times.
    for try in 1 2 3; do
      screencapture -x -o -l"$("$WORK/winid" | head -1)" "$WORK/png/$name.png" 2>/dev/null && break
      [ $try = 3 ] && { echo "could not capture $name" >&2; exit 1; }
      sleep 2
    done
  done
done
pkill -x tez 2>/dev/null || true
# SHOT_PNG=<folder> keeps the raw captures.
[ -n "${SHOT_PNG:-}" ] && mkdir -p "$SHOT_PNG" && cp "$WORK/png/"*.png "$SHOT_PNG/"
"$PY" scripts/site_images.py "$WORK/png"
