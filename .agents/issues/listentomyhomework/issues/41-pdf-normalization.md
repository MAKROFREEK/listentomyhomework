# 41: PDF text normalization

Type: task

**What to build:** Normalise extracted PDF text for faithful speech.

**Blocked by:** 39 (geometric reconstruction and column order)

**Status:** ready-for-agent

- [ ] Ligatures expand and smart quotes and dashes normalise.
- [ ] Line-end hyphenation is removed and wrapped lines are joined.
- [ ] Paragraphs stitch across page breaks when a sentence continues.
- [ ] Unreadable text layers report a typed error instead of mojibake narration.
