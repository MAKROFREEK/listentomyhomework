# 14: license and provenance baseline

Type: task

**What to build:** Establish GPLv3 licensing and the provenance format for bundled models, voices, and runtime binaries.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] A GPLv3 license file is present.
- [x] A third-party notices file defines attribution and license entries.
- [x] The SHA-256 manifest format for bundled assets is documented.
- [x] Bundled assets are covered by the manifest.

## Comments

`LICENSE`, `THIRD_PARTY_NOTICES.md`, and `.agents/docs/asset-manifest.md` added. No runtime assets are bundled yet; the manifest policy requires an entry before any asset ships. Planned assets are listed with the ticket that confirms their license.
