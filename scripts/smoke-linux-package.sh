#!/usr/bin/env bash
set -euo pipefail

# Extract and launch a packaged Linux tarball.
# Usage: scripts/smoke-linux-package.sh <tarball>
# A headless runner uses xvfb and Mesa's software Vulkan/GL drivers.

if [[ $# -ne 1 ]]; then
  echo "usage: $0 <listentomyhomework-*.tar.gz>" >&2
  exit 2
fi

archive="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

tar -xzf "$archive" -C "$work"
package="$(find "$work" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
if [[ -z "$package" ]]; then
  echo "tarball has no top-level directory" >&2
  exit 1
fi

for required in listentomyhomework libpdfium.so LICENSE THIRD_PARTY_NOTICES.md VERSION; do
  if [[ ! -e "$package/$required" ]]; then
    echo "missing packaged file: $required" >&2
    exit 1
  fi
done
if [[ ! -x "$package/listentomyhomework" ]]; then
  echo "packaged binary is not executable" >&2
  exit 1
fi
if ldd "$package/listentomyhomework" | grep -q "not found"; then
  echo "packaged binary has missing shared libraries:" >&2
  ldd "$package/listentomyhomework" >&2
  exit 1
fi

data="$(mktemp -d)"
log="$work/startup.log"
run() {
  timeout 120 "$@" 2>&1 | tee "$log"
}
export LISTENTOMYHOMEWORK_DATA_DIR="$data"
export LISTENTOMYHOMEWORK_STARTUP_TRACE=1

if [[ -n "${DISPLAY:-}" || -n "${WAYLAND_DISPLAY:-}" ]]; then
  run "$package/listentomyhomework"
elif command -v xvfb-run > /dev/null; then
  if ! run xvfb-run -a -s "-screen 0 1280x800x24" env WGPU_BACKEND=vulkan "$package/listentomyhomework"; then
    run xvfb-run -a -s "-screen 0 1280x800x24" env WGPU_BACKEND=gl "$package/listentomyhomework"
  fi
else
  echo "no display and xvfb-run is unavailable" >&2
  exit 1
fi

if ! grep -q "startup first-frame:" "$log"; then
  echo "packaged app did not reach its first frame" >&2
  exit 1
fi

echo "smoke test passed: $archive"
