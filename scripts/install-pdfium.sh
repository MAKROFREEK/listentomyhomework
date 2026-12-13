#!/usr/bin/env bash
set -euo pipefail

# Install the pinned prebuilt PDFium runtime for local PDF tests.
# Usage: scripts/install-pdfium.sh [destination]
# Default destination: target/pdfium

release="chromium/8125"

case "$(uname -s)/$(uname -m)" in
  Linux/x86_64)
    asset="pdfium-linux-x64.tgz"
    library="libpdfium.so"
    tarball_sha256="e1c3ce6e270cb5e0c20816b379ad9f2c1309972697c505f508de92bf5e7d6659"
    library_sha256="1c251efce460d67437a4c76d4be9033ae2f17bf5603f5bff1af10209b94ca723"
    ;;
  Darwin/arm64)
    asset="pdfium-mac-arm64.tgz"
    library="libpdfium.dylib"
    tarball_sha256="4939bd935ac83ddc09a3a4f038bc43a19cea1660316a3667f26cb07a070e139d"
    library_sha256="a45c44645523968525c710462691dd974f4efb1013ce1c249919a0939cfb373a"
    ;;
  *)
    echo "unsupported platform: $(uname -s)/$(uname -m)" >&2
    echo "supported: Linux/x86_64, Darwin/arm64" >&2
    exit 1
    ;;
esac

url="https://github.com/bblanchon/pdfium-binaries/releases/download/${release}/${asset}"

destination="${1:-target/pdfium}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

curl -fsSL "$url" -o "$work/pdfium.tgz"
echo "${tarball_sha256}  ${work}/pdfium.tgz" | sha256sum -c -
tar -xzf "$work/pdfium.tgz" -C "$work"
if [[ -n "$library_sha256" ]]; then
  echo "${library_sha256}  ${work}/lib/${library}" | sha256sum -c -
fi

mkdir -p "$destination/lib" "$destination/licenses"
cp "$work/lib/${library}" "$destination/lib/${library}"
cp "$work/LICENSE" "$destination/LICENSE"
cp "$work/licenses/"* "$destination/licenses/"

echo "PDFium installed at $destination/lib/${library}"
