# 43: PDF verse and poetry detection

Type: task

**What to build:** Detect verse and preserve its line structure during reading.

**Blocked by:** 39 (geometric reconstruction and column order)

**Status:** ready-for-agent

- [ ] Short lines with a consistent left margin and stanza gaps are detected as verse.
- [ ] Line breaks are preserved and read line by line.
- [ ] Prose with occasional short lines does not regress to verse.
