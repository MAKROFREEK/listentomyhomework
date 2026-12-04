#!/usr/bin/env bash
# Measures scroll and zoom frame times, and optionally steady-state RSS with
# the Kokoro model loaded. Usage:
#   scripts/perf-bench.sh [document] [frames]
# Set LISTENTOMYHOMEWORK_PERF_PLAY=1 for the model/RSS phase. That phase needs
# the verified assets in LISTENTOMYHOMEWORK_DATA_DIR and an audio device.
set -euo pipefail

binary=${LISTENTOMYHOMEWORK_BIN:-target/release/listentomyhomework}
document=${1:-}
frames=${2:-${LISTENTOMYHOMEWORK_PERF_FRAMES:-180}}

if [[ ! -x "$binary" ]]; then
  echo "missing binary: $binary (run cargo build --release first)" >&2
  exit 1
fi

if [[ -z "$document" ]]; then
  document=/tmp/ltmh-perf/large-book.txt
  scripts/make-perf-doc.sh "$document"
fi

LISTENTOMYHOMEWORK_PERF_DOC="$document" \
LISTENTOMYHOMEWORK_PERF_FRAMES="$frames" \
LISTENTOMYHOMEWORK_PERF_PLAY="${LISTENTOMYHOMEWORK_PERF_PLAY:-0}" \
  "$binary" 2>&1 | grep '^perf '
