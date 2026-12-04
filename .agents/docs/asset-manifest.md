# Asset SHA-256 Manifest

Every bundled or downloaded runtime asset is pinned by SHA-256 before the app
may use it. This covers the Kokoro model, voice and style assets, ONNX Runtime
binaries, PDFium binaries, and any future runtime file.

## Format

A manifest is a UTF-8 text file named `assets.sha256`, stored beside the assets
it covers.

- One asset per line: `<sha256>  <path>`.
- `<sha256>` is 64 lowercase hexadecimal characters.
- Exactly two spaces separate the digest from the path, matching `sha256sum`.
- `<path>` is relative to the manifest's directory and uses `/` separators.
- Lines starting with `#` are comments. Blank lines are ignored.
- Entries are sorted by path.

Example:

```
# listentomyhomework assets
9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08  kokoro/model.onnx
2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e886266e7ae  voices/af_alloy.bin
```

## Rules

- An asset must have a manifest entry before it ships or loads.
- The app verifies the digest before using an asset.
- A mismatch refuses the asset and reports the expected and actual digest.
  The file is never used and never silently rewritten.
- Updating an asset requires a new pinned digest in the same change as the
  version bump.
- Downloads resume, but the digest is verified only on the completed file.
- The manifest itself is versioned with the app; there is no silent update.
