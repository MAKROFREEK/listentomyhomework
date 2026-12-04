#!/usr/bin/env bash
# Build the nested-outline PDF fixture used by the PDF chapter tests.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/tests/fixtures/pdf/outline.pdf"
TMP="$(mktemp --suffix=.ps)"
trap 'rm -f "$TMP"' EXIT

cat > "$TMP" <<'PS'
%!PS
/Helvetica findfont 12 scalefont setfont
72 720 moveto (Opening page.) show
showpage
72 720 moveto (Middle page.) show
showpage
72 720 moveto (Closing page.) show
showpage
[ /Title (Opening) /Page 1 /Count 1 /OUT pdfmark
[ /Title (Section One) /Page 2 /OUT pdfmark
[ /Title (Closing) /Page 3 /OUT pdfmark
PS

gs -q -dNOPAUSE -dBATCH -sDEVICE=pdfwrite -sOutputFile="$OUT" "$TMP"
echo "wrote $OUT"
