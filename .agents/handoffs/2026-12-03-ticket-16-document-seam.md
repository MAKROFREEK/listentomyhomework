# Handoff: ticket 16 — Document seam with TXT and Markdown

**Date:** 2026-12-03
**Repo:** `/home/jonesjc/Documents/Vault/1_projects/listentoyourhomework`
**Next focus:** ticket 16, `.agents/issues/listentomyhomework/issues/16-document-trait-txt-md.md`

## State

Foundation tickets 10–15 and 13a are resolved. Working tree is clean at `e02a03c`.

- Crate and binary: `listentomyhomework`, Rust pinned to 1.99.1.
- `src/lib.rs` exposes `app`, `app_data`, `library`.
- `AppData` owns the data root, parsed cache, audio cache, and models paths.
- `Library` owns the SQLite connection, schema, documents, and recents.
- `ReaderApp` has the egui shell, native open dialog, recents list, volume slider, and error label.
- Tests: 12 passing. Build and clippy are clean.

Do not restate this in code comments; the code and tickets are the source.

## Read first

1. `.agents/issues/listentomyhomework/spec.md` — contract, seams, testing decisions.
2. `.agents/issues/listentomyhomework/issues/16-document-trait-txt-md.md` — acceptance criteria.
3. `.agents/glossary.md` — use `visual paragraph`, `content hash`, `parsed cache` exactly.
4. `.agents/docs/desires.md` — only the formats and reading behaviour sections needed for this ticket.

## Ticket 16 scope

- Load TXT and Markdown through a `Document` seam that exposes ordered visual paragraphs.
- Reuse parsed output from the app data parsed cache, keyed by content hash.
- Cover empty, short, and multi-paragraph documents with unit tests.
- Return a typed error for filesystem failure.

Ticket 17 owns paragraph segmentation rules. Ticket 18 owns rendering and the reading view. Keep this ticket at the seam and its tests; do not build UI ahead of 18.

## Decisions already made

- Testing seam: `Document`, paragraph segmenter, TTS block segmenter, audio cache key/store, playback queue. Test the seam, not egui internals.
- Test bar: `cargo test` for logic; GUI work uses a written manual script.
- All agent documentation stays under `.agents/`. `AGENTS.md` stays at the repo root.
- Issue files: `.agents/issues/<feature>/issues/NN-<slug>.md`, with `Status:` and a `## Comments` completion note.
- No new abstraction unless the ticket needs it. Reuse `AppData` and `content_hash`.

## Watch out

- `eframe` 0.38 uses `App::ui(&mut Ui)` and `egui::Panel::top/bottom`, not `update(ctx)` or `TopBottomPanel`.
- Parsed cache writes should be atomic if the cache is written before tight tests exist; ticket 60 covers corruption later.
- `Document` is both a SQLite record type in `library` and the proposed loading seam. Decide whether to rename one, or the glossary will drift. Record the choice in the glossary if the meaning settles.

## Suggested skills

- `tdd` — build the seam and cache test-first.
- `code-review` — review the diff at the end, Standards and Spec.
- `domain-modeling` — only if `Document` naming or another term is resolved.
- `grilling` — only if a design decision blocks implementation; do not reopen settled decisions.

## Verification

```
cargo test
cargo clippy --all-targets -- -D warnings
cargo build
```

Mark ticket 16 `Status: resolved` with checked criteria and the commit hash in `## Comments`, then commit.
