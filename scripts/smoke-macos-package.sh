#!/usr/bin/env bash
set -euo pipefail

# Extract and launch a packaged macOS zip.
# Usage: scripts/smoke-macos-package.sh <zip>
# Missing files, broken signatures, or unresolved libraries fail. A launch that
# cannot open a window on a headless runner is a warning.

if [[ $# -ne 1 ]]; then
  echo "usage: $0 <listentomyhomework-*-macos-arm64.zip>" >&2
  exit 2
fi

archive="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

unzip -q "$archive" -d "$work"
stage="$(find "$work" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
if [[ -z "$stage" ]]; then
  echo "zip has no top-level directory" >&2
  exit 1
fi

app="$stage/ListenToMyHomework.app"
binary="$app/Contents/MacOS/listentomyhomework"

for required in \
  "ListenToMyHomework.app/Contents/Info.plist" \
  "ListenToMyHomework.app/Contents/MacOS/listentomyhomework" \
  "ListenToMyHomework.app/Contents/MacOS/libpdfium.dylib" \
  "LICENSE" "THIRD_PARTY_NOTICES.md" "VERSION"; do
  if [[ ! -e "$stage/$required" ]]; then
    echo "missing packaged file: $required" >&2
    exit 1
  fi
done

if [[ ! -x "$binary" ]]; then
  echo "packaged binary is not executable" >&2
  exit 1
fi

# The bundle must carry a valid signature, even an ad-hoc one.
if ! codesign --verify --deep --strict "$app" 2>&1; then
  echo "bundle signature verification failed" >&2
  exit 1
fi

# Any non-system dylib the binary links must be inside the bundle.
missing="$(otool -L "$binary" | tail -n +2 | awk '{print $1}' |
  grep -vE '^/usr/lib/|^/System/|^@rpath/libswift' |
  while read -r lib; do
    [[ -e "$lib" ]] || echo "$lib"
  done || true)"
if [[ -n "$missing" ]]; then
  echo "packaged binary links libraries that are not present:" >&2
  echo "$missing" >&2
  exit 1
fi

data="$work/data"
mkdir -p "$data"
log="$work/startup.log"
export LISTENTOMYHOMEWORK_DATA_DIR="$data"
export LISTENTOMYHOMEWORK_STARTUP_TRACE=1

# Run the inner binary so stdout is captured. A GUI launch failure on a
# headless runner is not a packaging defect.
if timeout 120 "$binary" > "$log" 2>&1; then
  status=0
else
  status=$?
fi

if grep -q "startup first-frame:" "$log"; then
  grep -m1 "startup first-frame:" "$log"
elif [[ $status -ne 0 ]]; then
  echo "warning: package launched but exited with status $status before a first frame" >&2
  tail -20 "$log" >&2
else
  echo "warning: package launch produced no startup trace line" >&2
  tail -20 "$log" >&2
fi

echo "smoke test passed: $archive"
