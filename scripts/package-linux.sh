#!/usr/bin/env bash
set -euo pipefail

# Build the Linux release tarball.
# Usage: scripts/package-linux.sh [output-directory]
# The release binary must already exist at target/release/listentomyhomework.

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
output="${1:-$root/target/package}"
binary="${LISTENTOMYHOMEWORK_BINARY:-$root/target/release/listentomyhomework}"
version="$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$root/Cargo.toml" | head -n 1)"
name="listentomyhomework-${version}-linux-x86_64"
stage="$output/$name"
archive="$output/$name.tar.gz"

if [[ ! -x "$binary" ]]; then
  echo "release binary not found: $binary" >&2
  echo "run cargo build --release first" >&2
  exit 1
fi
if [[ -z "$version" ]]; then
  echo "cannot read the version from Cargo.toml" >&2
  exit 1
fi

rm -rf "$stage"
mkdir -p "$output" "$stage/licenses"

install -m 0755 "$binary" "$stage/listentomyhomework"
cp "$root/LICENSE" "$stage/LICENSE"
cp "$root/THIRD_PARTY_NOTICES.md" "$stage/THIRD_PARTY_NOTICES.md"
install -m 0644 "$root/assets/fonts/LICENSE" "$stage/licenses/LiberationSerif-OFL.txt"

pdfium_runtime="${PDFIUM_RUNTIME_DIR:-$root/target/pdfium}"
if [[ ! -f "$pdfium_runtime/lib/libpdfium.so" ]]; then
  tmp_pdfium="$output/.pdfium"
  rm -rf "$tmp_pdfium"
  "$root/scripts/install-pdfium.sh" "$tmp_pdfium"
  pdfium_runtime="$tmp_pdfium"
fi

cp "$pdfium_runtime/lib/libpdfium.so" "$stage/libpdfium.so"
if [[ -f "$pdfium_runtime/LICENSE" ]]; then
  cp "$pdfium_runtime/LICENSE" "$stage/licenses/PDFium-LICENSE"
fi
if compgen -G "$pdfium_runtime/licenses/*" > /dev/null; then
  cp "$pdfium_runtime/licenses/"* "$stage/licenses/"
fi
rm -rf "$output/.pdfium"

commit="$(git -C "$root" rev-parse --short HEAD 2>/dev/null || echo unknown)"
cat > "$stage/VERSION" <<EOF
name: listentomyhomework
version: $version
commit: $commit
platform: linux-x86_64
license: GPL-3.0-or-later
onnxruntime: 1.31.0 (statically linked)
pdfium: 158.0.8125.0
EOF

cat > "$stage/README.txt" <<EOF
listentomyhomework $version — Linux x86_64

Run:
  ./listentomyhomework

PDF support is bundled as libpdfium.so beside the binary. The Kokoro model and
voice packs are downloaded on request from the Model settings tab; nothing is
downloaded automatically.

License: GPL-3.0-or-later. See LICENSE and THIRD_PARTY_NOTICES.md. PDFium is
BSD-3-Clause; its license is in licenses/.
EOF

tar -C "$output" -czf "$archive" "$name"
(
  cd "$output"
  sha256sum "$(basename "$archive")" > "$(basename "$archive").sha256"
)
rm -rf "$stage"

echo "package: $archive"
echo "checksum: $archive.sha256"
