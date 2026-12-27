#!/usr/bin/env bash
#
# Plants wrong answers in a copy of the hub's suite and runs the suite's reader on it. The reader
# has to fail, and to name every case planted. A reader that passes, or that misses one, is the
# fault. Four plantings are run: the hub's own (an index, a value, a verdict, a written text, a
# count and a value written under options), one wrong answer of each member the reader compares
# and a row in each of the README's tables that this hub leaves empty (scripts/plant-answers.py),
# the hub's faults of the parts that version 3 of the case format adds, and a fault of layout in two
# files. Needs python3 and the suite that scripts/fetch-references.sh fetches.

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

HUB=".references/hubs/ltr8-bytes"
CASES="$HUB/conformance/cases"
TOOLS="$HUB/conformance/tools/ltr8cases.py"
COPY="$(mktemp -d)"
trap 'rm -rf "$COPY"' EXIT

missed=0

# run <name>: the copy planted in $COPY/<name>/conformance/cases, and the list of what was planted
# in $COPY/<name>/planted, each line the id of a case or the name of a file that the output names.
run() {
  local name="$1"
  # A planting may change the README, and keeps the copy's own.
  local cases="$COPY/$name/conformance/cases"
  [ -f "$cases/README.md" ] || cp "$CASES/README.md" "$cases/"
  if LTR8_HUB_BYTES="$COPY/$name" cargo test --locked --test hub the_port_answers_every_case \
    >"$COPY/$name/output" 2>&1; then
    echo "the reader passed a suite with wrong answers in it ($name)" >&2
    missed=1
    return
  fi
  # A line is an id, and may be followed by a tab and the words that the reader's failure holds. A
  # failure begins with the id, and a fault of a case names it after its file.
  while IFS=$'\t' read -r id words; do
    if ! grep -q "[\" ]$id: .*${words}" "$COPY/$name/output"; then
      echo "the reader did not name $id${words:+ for $words} ($name)" >&2
      missed=1
    fi
  done <"$COPY/$name/planted"
}

# The hub's own plantings.
mkdir -p "$COPY/hub/conformance/cases"
python3 -I "$TOOLS" plant --kind answer --cases "$CASES" --out "$COPY/hub/conformance/cases" \
  | tee "$COPY/hub/planted"
run hub

# One of each member the reader compares, and the README's empty tables given a row.
mkdir -p "$COPY/members/conformance"
python3 -I scripts/plant-answers.py answers "$CASES" "$COPY/members/conformance/cases" "$TOOLS" \
  | tee "$COPY/members/planted"
run members

# The faults of version 3's parts: a count dropped, and one set to the bound it names, and options
# put beside a value. A value that its new options still write passes, and the README's table of
# capabilities, which counts its options, is what fails.
mkdir -p "$COPY/write/conformance"
python3 -I "$TOOLS" plant --kind write --cases "$CASES" --out "$COPY/write/conformance/cases" \
  | tee "$COPY/write/notes"
sed -e 's/^[^:]*: options of a length beside a value .*/README.md\tthe table of capabilities/' \
  -e 's/^\([^:]*\): .*/\1/' "$COPY/write/notes" >"$COPY/write/planted"
run write

# A fault of layout is a fault of the suite, which the reader names with its file.
mkdir -p "$COPY/layout/conformance"
python3 -I scripts/plant-answers.py layout "$CASES" "$COPY/layout/conformance/cases" \
  | tee "$COPY/layout/planted"
sed -i.bak 's/^\([^:]*\): .*/\1.json/;s/\.json\.json/.json/' "$COPY/layout/planted"
run layout

[ "$missed" = 0 ] && echo "the reader failed, and named each planted case"
exit "$missed"
