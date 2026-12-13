#!/usr/bin/env bash
set -euo pipefail

# Build the macOS release zip.
# Usage: scripts/package-macos.sh [output-directory]
# The release binary must already exist at target/release/listentomyhomework.

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
output="${1:-$root/target/package}"
binary="${LISTENTOMYHOMEWORK_BINARY:-$root/target/release/listentomyhomework}"
version="$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$root/Cargo.toml" | head -n 1)"
name="listentomyhomework-${version}-macos-arm64"
stage="$output/$name"
app="$stage/ListenToMyHomework.app"
archive="$output/$name.zip"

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
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$stage/licenses"

install -m 0755 "$binary" "$app/Contents/MacOS/listentomyhomework"

# The app looks for the platform library name beside its own executable.
pdfium_runtime="${PDFIUM_RUNTIME_DIR:-$root/target/pdfium}"
if [[ ! -f "$pdfium_runtime/lib/libpdfium.dylib" ]]; then
  tmp_pdfium="$output/.pdfium"
  rm -rf "$tmp_pdfium"
  "$root/scripts/install-pdfium.sh" "$tmp_pdfium"
  pdfium_runtime="$tmp_pdfium"
fi
install -m 0755 "$pdfium_runtime/lib/libpdfium.dylib" "$app/Contents/MacOS/libpdfium.dylib"

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleExecutable</key>
  <string>listentomyhomework</string>
  <key>CFBundleIdentifier</key>
  <string>org.listentomyhomework.app</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>ListenToMyHomework</string>
  <key>CFBundleDisplayName</key>
  <string>ListenToMyHomework</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${version}</string>
  <key>CFBundleVersion</key>
  <string>${version}</string>
  <key>LSMinimumSystemVersion</key>
  <string>11.0</string>
  <key>LSApplicationCategoryType</key>
  <string>public.app-category.education</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSPrincipalClass</key>
  <string>NSApplication</string>
</dict>
</plist>
EOF

# Ad-hoc signature: an unsigned arm64 binary will not launch at all.
codesign --force --sign - "$app/Contents/MacOS/libpdfium.dylib"
codesign --force --sign - "$app"

cp "$root/LICENSE" "$stage/LICENSE"
cp "$root/THIRD_PARTY_NOTICES.md" "$stage/THIRD_PARTY_NOTICES.md"
install -m 0644 "$root/assets/fonts/LICENSE" "$stage/licenses/LiberationSerif-OFL.txt"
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
platform: macos-arm64
license: GPL-3.0-or-later
onnxruntime: 1.31.0 (statically linked, coreml enabled)
pdfium: 158.0.8125.0
EOF

cat > "$stage/README.txt" <<EOF
listentomyhomework $version - macOS arm64

Run:
  open ListenToMyHomework.app

This build carries an ad-hoc signature only, so macOS Gatekeeper quarantines it
after download. Clear the quarantine flag once, then open it:

  xattr -dr com.apple.quarantine ListenToMyHomework.app
  open ListenToMyHomework.app

PDF support is bundled as libpdfium.dylib inside the app. The Kokoro model and
voice packs are downloaded on request from the Model settings tab; nothing is
downloaded automatically.

License: GPL-3.0-or-later. See LICENSE and THIRD_PARTY_NOTICES.md. PDFium is
BSD-3-Clause; its license is in licenses/.
EOF

rm -f "$archive"
# ditto preserves the app bundle's structure, extended attributes, and
# symlinks; plain zip on macOS does not.
ditto -c -k --sequesterRsrc --keepParent "$stage" "$archive"
shasum -a 256 "$archive" | sed "s|$output/||" > "$archive.sha256"

rm -rf "$stage"

echo "package: $archive"
echo "checksum: $archive.sha256"
