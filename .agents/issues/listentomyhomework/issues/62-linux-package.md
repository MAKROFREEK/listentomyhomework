# 62: Linux packaging and CI

Type: task

**What to build:** Produce an installable Linux artifact from CI.

**Blocked by:** 59 (empty and error state audit), 61 (performance sign-off)

**Status:** claimed

- [ ] CI builds an AppImage and/or tarball.
- [x] CPU ONNX Runtime libraries are bundled.
- [ ] A clean-machine install and launch smoke test passes.
- [x] The artifact records the app version and license.

## Comments

Implementation is in place in `019a05c`. `scripts/package-linux.sh` builds a versioned
`listentomyhomework-<version>-linux-x86_64.tar.gz` with the release binary,
bundled pinned PDFium, `LICENSE`, `THIRD_PARTY_NOTICES.md`, and a `VERSION` file.
ONNX Runtime 1.22.0 is statically linked into the binary through `ort`, so no
separate ORT shared library is shipped. The tarball is 34 MB.

`scripts/smoke-linux-package.sh` extracts the tarball, checks its contents and
shared libraries, and launches it under `xvfb` with
`LISTENTOMYHOMEWORK_STARTUP_TRACE=1`. Local smoke passed: first frame 259.9 ms,
model not loaded.

`.github/workflows/linux-package.yml` runs on `v*` tags and `workflow_dispatch`,
builds release, packages, smoke-tests, uploads the artifact, and attaches it to
the GitHub release. The workflow has not run yet because the repository has no
remote. Manual script: `.agents/docs/manual-linux-package.md`.

Remaining: push the workflow to GitHub and record the clean-runner smoke result.

