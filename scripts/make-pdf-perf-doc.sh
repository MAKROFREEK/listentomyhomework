#!/usr/bin/env bash
set -euo pipefail

# Build a deterministic PDF that is at least 100 MB. The pages carry ordinary
# text; an unreferenced padding stream makes the file large without making the
# text layer huge. This is a size fixture, not a realistic book.
output="${1:-/tmp/ltmh-pdf-100mb.pdf}"
bytes="${LISTENTOMYHOMEWORK_PDF_FIXTURE_BYTES:-104857600}"

python3 - "$output" "$bytes" <<'PY'
import sys

path = sys.argv[1]
target = int(sys.argv[2])
page_count = 120
lines = [
    f"Large PDF fixture page text line {line:03d}. "
    "The reader must open this file without reading the whole text layer."
    for line in range(1, 81)
]

objects = []

def add(body):
    objects.append(body if isinstance(body, bytes) else body.encode("ascii"))
    return len(objects)

def text_stream(page):
    stream = ["BT", "/F1 11 Tf", "72 720 Td", "14 TL"]
    for line in lines:
        escaped = line.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)")
        stream.append(f"({escaped}) Tj")
        stream.append("T*")
    stream.append("ET")
    data = "\n".join(stream).encode("ascii")
    return b"<< /Length %d >>\nstream\n" % len(data) + data + b"\nendstream"

font = add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
catalog = add("")  # filled after the page tree object number is known
pages = add("")    # filled after page objects exist
page_refs = []

for page in range(page_count):
    content = add(text_stream(page))
    page_refs.append(
        add(
            f"<< /Type /Page /Parent {pages} 0 R /MediaBox [0 0 612 792] "
            f"/Resources << /Font << /F1 {font} 0 R >> >> "
            f"/Contents {content} 0 R >>"
        )
    )

kids = " ".join(f"{number} 0 R" for number in page_refs)
objects[pages - 1] = f"<< /Type /Pages /Kids [{kids}] /Count {page_count} >>".encode("ascii")
objects[catalog - 1] = (
    f"<< /Type /Catalog /Pages {pages} 0 R >>".encode("ascii")
)

# One opaque padding object. It stays unreferenced, so readers should skip it,
# but its bytes still count toward file size.
padding_body = b"<< /Length " + str(target).encode("ascii") + b" >>\nstream\n"
padding_body += b"A" * target + b"\nendstream"
add(padding_body)

with open(path, "wb") as handle:
    handle.write(b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n")
    offsets = [0]
    for number, body in enumerate(objects, start=1):
        offsets.append(handle.tell())
        handle.write(f"{number} 0 obj\n".encode("ascii"))
        handle.write(body)
        handle.write(b"\nendobj\n")

    xref = handle.tell()
    handle.write(f"xref\n0 {len(objects) + 1}\n".encode("ascii"))
    handle.write(b"0000000000 65535 f \n")
    for offset in offsets[1:]:
        handle.write(f"{offset:010d} 00000 n \n".encode("ascii"))
    handle.write(
        f"trailer\n<< /Size {len(objects) + 1} /Root {catalog} 0 R >>\n"
        f"startxref\n{xref}\n%%EOF\n".encode("ascii")
    )
PY

size=$(wc -c <"$output")
if (( size < bytes )); then
    echo "fixture is only $size bytes, expected at least $bytes" >&2
    exit 1
fi
echo "wrote $output ($size bytes, at least $bytes requested)"
