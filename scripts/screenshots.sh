#!/bin/sh
# Retakes the website / README screenshots (docs/screenshots/*.png) from
# the real app on demo data. macOS only (uses screencapture); the screen
# must be unlocked. Debug build: the TEZ_SHOT scenes exist only there.
#
#   scripts/screenshots.sh            # all scenes
#   scripts/screenshots.sh notes card # some of them
#
# Scenes: notes, menu (saved as notes-menu.png), board, card, search,
# board-add (not used on the site).
set -eu
cd "$(dirname "$0")/.."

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

SCENES=${*:-"notes menu board card search"}
for scene in $SCENES; do
  rm -rf "$WORK/data"
  cargo run -q -p tez-core --example demo_data -- "$WORK/data" >/dev/null
  pkill -x tez 2>/dev/null || true
  TEZ_SHOT=$scene TEZ_DATA_DIR="$WORK/data" ./target/debug/tez >/dev/null 2>&1 &
  sleep 5
  out=docs/screenshots/$scene.png
  [ "$scene" = menu ] && out=docs/screenshots/notes-menu.png
  screencapture -x -o -l"$("$WORK/winid" | head -1)" "$out"
  echo "$out"
done
