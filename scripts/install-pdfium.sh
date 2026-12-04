#!/usr/bin/env bash
set -euo pipefail

# Install the pinned prebuilt PDFium runtime for local PDF tests.
# Usage: scripts/install-pdfium.sh [destination]
# Default destination: target/pdfium

release="chromium/8125"
url="https://github.com/bblanchon/pdfium-binaries/releases/download/${release}/pdfium-linux-x64.tgz"
tarball_sha256="e1c3ce6e270cb5e0c20816b379ad9f2c1309972697c505f508de92bf5e7d6659"
library_sha256="1c251efce460d67437a4c76d4be9033ae2f17bf5603f5bff1af10209b94ca723"

destination="${1:-target/pdfium}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

curl -fsSL "$url" -o "$work/pdfium.tgz"
echo "${tarball_sha256}  ${work}/pdfium.tgz" | sha256sum -c -
tar -xzf "$work/pdfium.tgz" -C "$work"
echo "${library_sha256}  ${work}/lib/libpdfium.so" | sha256sum -c -

mkdir -p "$destination/lib" "$destination/licenses"
cp "$work/lib/libpdfium.so" "$destination/lib/libpdfium.so"
cp "$work/LICENSE" "$destination/LICENSE"
cp "$work/licenses/"* "$destination/licenses/"

echo "PDFium installed at $destination/lib/libpdfium.so"
