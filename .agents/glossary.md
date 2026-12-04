# listentomyhomework

A local-first desktop reader that speaks documents aloud while following the spoken word.

## Language

### Reading surface

**Visual paragraph**:
The unit of visible text used for navigation and highlighting. It owns one or more TTS blocks.
_Avoid_: page, block, chunk

**Browse cursor**:
The keyboard-moved position marker that chooses where playback may start. It is independent of playback.
_Avoid_: caret, focus, selection

**Playback paragraph highlight**:
The overlay marking the visual paragraph currently being spoken.
_Avoid_: selection, active paragraph

**Playback word highlight**:
The overlay marking the word currently being spoken.
_Avoid_: karaoke highlight, cursor

**Reading position**:
The stored place a document resumes from.
_Avoid_: scroll position, bookmark

**Bookmark**:
A user-named anchor to a paragraph or word in a document.
_Avoid_: marker, flag

**Verse**:
Text whose line breaks carry meaning and must survive reading.
_Avoid_: poetry

### Speech and caching

**TTS block**:
The unit of speech synthesis and audio caching. It is derived from a visual paragraph, capped in length, and split at sentence or punctuation boundaries.
_Avoid_: paragraph, chunk, segment

**Segmentation version**:
The version identity of the rules that split visual paragraphs into TTS blocks. It is part of every cache key.
_Avoid_: schema version, format version

**Cache key**:
The composite identity of a synthesized block: document content hash, block hash, voice, speed, and segmentation version.
_Avoid_: cache id, hash

**Default voice blend**:
The eight-voice Kokoro mix active on first run.
_Avoid_: default voice, stock voice

**Voice override**:
A single voice or custom blend chosen instead of the default voice blend.
_Avoid_: custom voice, custom model

### Library and storage

**Document**:
A supported source file: EPUB, PDF, Markdown, or plain text. The `Document` loading seam exposes its ordered visual paragraphs.
_Avoid_: book, file

**Document record**:
The library's SQLite row for a document: id, path, content hash, format, title, and added time.
_Avoid_: document, book row

**Library**:
The user's set of documents the app knows about, including recents and reading state.
_Avoid_: shelf, catalogue

**Recent**:
A library entry for a document the user has opened.
_Avoid_: history, recent file

**Reference-in-place**:
The rule that the library stores a document's path, content hash, and metadata without copying the source file.
_Avoid_: import, link, attach

**Re-link**:
The recovery flow that connects a library entry to a document whose path has changed.
_Avoid_: repair, relocate, reconnect

**Content hash**:
The digest of a document's bytes that identifies its content independently of its path.
_Avoid_: checksum, file id

**Parsed cache**:
The stored extracted text for a document, keyed by content hash.
_Avoid_: text cache, extraction cache

**Audio cache**:
The stored synthesized audio blocks, keyed by cache key.
_Avoid_: speech cache, TTS cache

### Documents and extraction

**Text PDF**:
A PDF whose pages carry an extractable text layer.
_Avoid_: digital PDF, normal PDF

**Scanned page**:
A PDF page with no extractable text, shown as an image.
_Avoid_: image page, empty page

**Mixed document**:
A PDF containing both text pages and scanned pages.
_Avoid_: hybrid PDF

**Reading order**:
The sequence in which extracted text is spoken.
_Avoid_: flow, text order

**Unreadable text layer**:
An extracted text layer too degraded to narrate faithfully.
_Avoid_: mojibake, garbage text
