#!/usr/bin/env bash
# Writes the deterministic large document used by scripts/perf-bench.sh.
# Usage: scripts/make-perf-doc.sh [path] [paragraphs]
set -euo pipefail

output=${1:-/tmp/ltmh-perf/large-book.txt}
paragraphs=${2:-1800}

mkdir -p "$(dirname "$output")"

awk -v paragraphs="$paragraphs" '
BEGIN {
    srand(37);
    bank[1] = "The morning train crossed the bridge while the river carried the last of the winter ice toward the sea.";
    bank[2] = "Passengers watched the fields slide past and listened to the steady rhythm of the wheels.";
    bank[3] = "Every page in the old notebook held a different hand, as if the writer had changed with the seasons.";
    bank[4] = "Some entries were careful and exact; others leaned forward as though they could not wait to finish.";
    bank[5] = "A quiet room, a warm lamp, and a book open at the right page made the long evening feel shorter.";
    bank[6] = "She remembered the harbor at dusk, the gulls turning above the fishing boats, and the light on the water.";
    bank[7] = "The road beyond the village climbed through orchards and ended at a gate nobody had painted for years.";
    bank[8] = "He said that patience was a kind of listening, and that the forest rewarded those who walked slowly.";
    for (p = 1; p <= paragraphs; p++) {
        if (p % 17 == 1) {
            print "Chapter " int((p - 1) / 17) + 1;
            print "";
        }
        sentences = int(rand() * 4) + 5;
        line = "";
        for (i = 0; i < sentences; i++) {
            line = line bank[int(rand() * 8) + 1] " ";
        }
        sub(/ $/, "", line);
        print line;
        print "";
    }
}' > "$output"

wc -c -w "$output"
