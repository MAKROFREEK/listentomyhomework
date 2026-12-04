#!/usr/bin/env bash
# Measures main-entry-to-first-frame startup on a real display.
# Usage: cargo build --release && scripts/startup-bench.sh [binary] [runs]
set -euo pipefail

binary=${1:-target/release/listentomyhomework}
runs=${2:-3}

if [[ ! -x "$binary" ]]; then
  echo "missing binary: $binary (run cargo build --release first)" >&2
  exit 1
fi

for run in $(seq 1 "$runs"); do
  start=$(date +%s%N)
  line=$(LISTENTOMYHOMEWORK_STARTUP_TRACE=1 "$binary" 2>&1 | grep 'startup first-frame')
  end=$(date +%s%N)
  printf 'run %d: %s; process wall: %d ms\n' "$run" "$line" "$(((end - start) / 1000000))"
done
