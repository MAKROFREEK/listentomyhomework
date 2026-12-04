# 09: bookmark anchor and re-link model

Type: prototype

**What to build:** Define how a bookmark anchors to a paragraph or word and what happens when the document hash or file path changes.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] The anchor model records paragraph, word, and offset identity.
- [x] Behaviour for a changed document hash and a moved file is defined.
- [x] Re-link semantics and failure states are recorded under `## Answer` in this ticket.

## Answer

Use a **content-key anchor with an ordinal hint**:

```text
document_hash  hash of the document bytes when the anchor was made
paragraph_key  SHA-256 of the normalized visual-paragraph text
paragraph      visual paragraph ordinal, used as a hint
word           word index inside the paragraph, or NULL for a paragraph bookmark
char_offset    0-based character offset inside the paragraph
snippet        short display text only; never used to resolve
```

The paragraph key survives an edit that inserts or removes earlier paragraphs.
The ordinal makes the common case fast and disambiguates duplicate paragraph
text. The snippet is for the bookmark list, not matching.

### Resolution rules

1. **Missing file**: keep the bookmark, state `Unavailable`, disable jump. The
   library's normal re-link prompt handles the file.
2. **Moved file with the same content hash**: re-link the path, keep the
   `document` row, and resolve the anchor exactly.
3. **Same document hash and same paragraph key at the stored ordinal**: `Exact`.
4. **Changed document hash**: find paragraphs with the same `paragraph_key`.
   Resolve to the match nearest the stored ordinal and state `Rekeyed`.
5. **No key match, stored ordinal still exists**: state `Approximate`, jump to
   that ordinal, and show that the anchor moved.
6. **No key match and the ordinal is out of range**: state `Stale`. Retain the
   bookmark for the list and label it unresolved; do not delete it or jump.
7. **Duplicate paragraph text**: choose the matching paragraph nearest the
   stored ordinal; `Rekeyed` when the document hash changed, `Exact` otherwise.
8. **Legacy or corrupt row with no key**: fall back to the ordinal path, then
   `Approximate` or `Stale`. This is the only migration path needed.

Word and character offsets are clamped to the resolved paragraph so a shorter
rewrite still lands on a valid position.

### Self-heal rule

Resolve read-only on load. Only after the user explicitly jumps to or plays
from a non-exact bookmark, rewrite that bookmark's `document_hash`,
`paragraph_key`, `paragraph`, and offsets to the resolved current values. A
stale anchor stays visible until the user deletes it.

### Re-link semantics

- Automatic re-link requires the new path to produce the same content hash.
- A changed hash is not the same file; the user may open it, but anchors resolve
  through the key/ordinal rules above and are visibly marked when approximate.
- A missing file never deletes bookmarks or changes their anchors.
- Bookmarks are owned by the library `document` row, not by the path, so
  updating the path does not touch them.

### Schema impact for tickets 12 and 53

`bookmarks` already has `document_id`, `visual_paragraph`, `word`, `label`, and
`created_at`. Add:

```sql
document_hash TEXT NOT NULL,
paragraph_key TEXT NOT NULL,
char_offset   INTEGER NOT NULL DEFAULT 0,
snippet       TEXT
```

The same columns belong on `positions` so the reading position uses the same
resolver. A migration should backfill legacy rows by computing the current
paragraph in the app, not by guessing SQL.

### Prototype result

Captured on branch `prototype/09-bookmark-anchor` in `7028b0b`. The throwaway
example is `examples/bookmark_anchor_spike.rs`.

```text
cargo run --example bookmark_anchor_spike
```

Self-check results: same document, moved path, inserted paragraph, rewritten
paragraph, shorter document, duplicate paragraph, and missing file all passed
(7/7). The prototype covers the resolution state machine only; SQLite writes,
list UI, and the `m` key belong to ticket 53.

## Comments

The model deliberately does not use a fuzzy snippet search. A key match plus a
nearest-ordinal hint handles insertion and reordering; a rewritten paragraph
falls back to approximate by position. Fuzzy text matching can be added later
if real books show frequent approximate anchors, but it is not needed for v1.
