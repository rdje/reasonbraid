#!/usr/bin/env bash
# scripts/check_lockstep_claim.sh — LOCKSTEP-CLAIM doctrine.
#
# A ticked LOCKSTEP box names the documents a leaf carried into its commit. It
# is a CLAIM about the commit, and nothing checked it: commit 6bf0c40 carried a
# ticked box naming MEMORY.md and LIVE_STATUS.md and staged neither. The cause
# chain was ordinary — a scripted multi-edit hit a failed assertion, the script
# exited non-zero, the compound command ran git add -A and git commit anyway,
# and -A staged whatever partial state existed.
#
# TASK-ACCEPTANCE cannot catch this. That gate proves the box is TICKED and
# CITES something re-runnable; it cannot prove the cited edit landed. This is
# the complementary half.
#
# The rule is keyed on the AUTHOR'S OWN CLAIM, not on a blanket requirement,
# and the census is why. Over the 25 commits before it was written, 10 closed a
# leaf, and of those CHANGELOG.md was staged 10/10 but MEMORY.md only 6/10,
# LIVE_STATUS.md 7/10 and DEV_NOTES.md 7/10. A blanket "closing a leaf must
# stage MEMORY" would have asserted a rule the project does not follow, flagged
# four pre-existing commits, and still missed 6bf0c40, which did stage
# CHANGELOG.md. Of the 6 commits in that window adding a bold LOCKSTEP bullet
# naming a core live document, exactly one — 6bf0c40 — named one it did not
# stage. Zero false positives across the rest.
#
# The honest escape, following the GAP-CLAIM-CENSUS precedent rather than
# parsing intent out of prose: a box that names a document in order to say it is
# UNCHANGED discloses that in the same heading section, as
#     lockstep: <doc> unchanged (<why>)
#
# Modes:
#   scripts/check_lockstep_claim.sh              the staged scope (the gate)
#   scripts/check_lockstep_claim.sh --self-test  the predicate, both directions
#   scripts/check_lockstep_claim.sh --against SHA  re-run over a past commit
set -uo pipefail
# The leaf reader sits BESIDE this script, not in the repository being checked
# (`SIGNOFF-REPAIR.11.84`): resolved after `cd "$ROOT"`, `scripts/leaf_reader.py`
# named the checked repository's copy, which a test fixture or any other
# repository does not have, so every leaf read failed and nothing closed.
LEAF_READER="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)/leaf_reader.py"
ROOT="$(git rev-parse --show-toplevel)"; cd "$ROOT"

HEADLINE="LOCKSTEP-CLAIM"

# The core live documents COMMIT.md lists under "Tracked files to keep in
# lockstep". Only root-level single documents belong here: docs/decisions/ and
# docs/book/ are directories a box names by area, not by file, and
# KNOWLEDGE_MAP.md is derived and has its own gate.
LIVE_DOCS=(README.md MEMORY.md LIVE_STATUS.md CHANGELOG.md DEV_NOTES.md)

# The claim shape: a BOLD LOCKSTEP bullet. Narrative prose that merely mentions
# the word ("its LOCKSTEP box overstated") is a report about a past commit, not
# a claim about this one, and is deliberately not matched.
CLAIM_RE='\*\*LOCKSTEP\*\*'

# Every document named on a claim line, as a whole filename: the leading guard
# keeps a path such as docs/archive/MEMORY.md from being read as the root one.
named_docs() {
  local line="$1" doc
  for doc in "${LIVE_DOCS[@]}"; do
    if printf '%s' "$line" | grep -qE "(^|[^A-Za-z0-9_/.])${doc//./\\.}([^A-Za-z0-9_]|$)"; then
      printf '%s\n' "$doc"
    fi
  done
}

# The added claim lines of one file, with the line numbers they land on, so the
# escape can be looked for in the claim's own heading section.
# Emits: <newlineno><TAB><text>
added_claim_lines() {
  local diff_cmd=("$@")
  "${diff_cmd[@]}" | awk '
    /^@@/ {
      # @@ -a,b +c,d @@ — c is the first new line number of this hunk.
      match($0, /\+[0-9]+/); n = substr($0, RSTART + 1, RLENGTH - 1) + 0; next
    }
    /^\+\+\+/ { next }
    /^\+/ { print n "\t" substr($0, 2); n++; next }
    /^-/  { next }
    { n++ }
  '
}

# Which heading section a line falls in, and whether that section discloses the
# document as deliberately unchanged.
escape_sections() {
  local file="$1" doc="$2"
  awk -v doc="$doc" '
    { line[FNR] = $0; low[FNR] = tolower($0) }
    END {
      for (i = 1; i <= FNR; i++) if (line[i] ~ /^#{1,6} /) cur = i; else sec[i] = cur
      for (i = 1; i <= FNR; i++) if (line[i] ~ /^#{1,6} /) sec[i] = i
      pattern = "lockstep: *" tolower(doc) " +unchanged"
      for (i = 1; i <= FNR; i++) if (low[i] ~ pattern) print sec[i]
    }
  ' "$file"
}

section_of() {
  awk -v target="$2" '
    { if ($0 ~ /^#{1,6} /) cur = FNR }
    FNR == target { print cur + 0; exit }
  ' "$1"
}

# Whether a leaf discloses a document as deliberately unchanged, anywhere in its own section or a
# section attached to it: `lockstep: <doc> unchanged (<why>)`.
leaf_escape() {  # $1: the post-image, $2: the leaf, $3: the document
  python3 -B "$LEAF_READER" --sections "$1" | awk -F'\t' -v want="$2" '$1 == want { print $3 " " $4 }' \
    | while read -r start end; do sed -n "${start},${end}p" "$1"; done \
    | awk -v doc="$3" '{ if (tolower($0) ~ ("lockstep: *" tolower(doc) " +unchanged")) found = 1 } END { exit !found }'
}

# The claims one tree file makes, judged: the path the gate AND its self-test run.
# $1: the file (named in messages), $2: its post-image, $3: its added lines as
# "<line>\t<text>", $4: the changed paths, one per line. Prints one line per breach.
#
# ⛔ READ THROUGH scripts/leaf_reader.py (SIGNOFF-REPAIR.11.70.6), for two measured misses. A box
# is read WHOLE: this read the line carrying `**LOCKSTEP**` alone, and a long box wraps, so the
# documents on its continuation lines were never seen — REASONBRAID-REPAIR-0600 shipped a box
# naming four unstaged ledgers on its second and third lines, every doctrine green. And the escape
# counts only in the claim's OWN leaf (its section and any section attached to it): the unit was
# the heading section, and a LIST-form tree (docs/tasks/TEMPLATE.md's form) is ONE heading section,
# so any leaf's escape discharged every other leaf's claim. A claim in no leaf keeps the heading
# rule.
judge() {
  local file="$1" snapshot="$2" added="$3" changed="$4" leaf start end text section doc
  cut -f1 "$added" > "$added.lines"
  while IFS=$'\t' read -r leaf start end text; do
    printf '%s' "$text" | grep -qE "$CLAIM_RE" || continue
    section="$(section_of "$snapshot" "$start")"
    while IFS= read -r doc; do
      [ -n "$doc" ] || continue
      grep -qxF "$doc" "$changed" && continue
      if [ -n "$leaf" ]; then
        leaf_escape "$snapshot" "$leaf" "$doc" && continue
      elif printf '%s\n' "$(escape_sections "$snapshot" "$doc")" | grep -qxF "${section:-0}"; then
        continue
      fi
      echo "    $file:$start names $doc, which is not in the changed set"
    done < <(named_docs "$text")
  done < <(python3 -B "$LEAF_READER" --bullets-at "$snapshot" "$added.lines")
  rm -f "$added.lines"
}

# ── the self-test: the predicate, both directions ───────────────────────────
if [ "${1:-}" = "--self-test" ]; then
  fails=0
  claims=(
    '- [x] **LOCKSTEP** — task tree, frontier, `MEMORY.md` and `CHANGELOG.md` carry the same scope.'
    '- [x] **LOCKSTEP** — the book and `LIVE_STATUS.md`.'
  )
  for probe in "${claims[@]}"; do
    printf '%s\n' "$probe" | grep -qE "$CLAIM_RE" || {
      echo "SELF-TEST: the claim matcher missed: $probe" >&2; fails=$((fails+1)); }
  done
  for probe in \
    '- Correction, same leaf: its LOCKSTEP box overstated. Two scripted edits failed.' \
    '- The lockstep rule is enforced by a gate.'; do
    if printf '%s\n' "$probe" | grep -qE "$CLAIM_RE"; then
      echo "SELF-TEST: the claim matcher over-matched narrative: $probe" >&2; fails=$((fails+1))
    fi
  done
  got="$(named_docs '- [x] **LOCKSTEP** — `MEMORY.md`, `CHANGELOG.md` and the book.' | tr '\n' ' ')"
  [ "$got" = "MEMORY.md CHANGELOG.md " ] || {
    echo "SELF-TEST: named_docs returned '$got'" >&2; fails=$((fails+1)); }
  got="$(named_docs '- [x] **LOCKSTEP** — docs/archive/MEMORY.md only.' | tr '\n' ' ')"
  [ -z "$got" ] || {
    echo "SELF-TEST: a nested path was read as the root document: '$got'" >&2; fails=$((fails+1)); }
  got="$(named_docs '- [x] **LOCKSTEP** — `MEMORY_ARCHITECTURE.md` is a different file.' | tr '\n' ' ')"
  [ -z "$got" ] || {
    echo "SELF-TEST: a longer filename matched a shorter one: '$got'" >&2; fails=$((fails+1)); }

  # The list must still be what COMMIT.md says it is.
  for doc in "${LIVE_DOCS[@]}"; do
    grep -q -- "$doc" COMMIT.md || {
      echo "SELF-TEST: $doc is not named in COMMIT.md — the list has drifted" >&2; fails=$((fails+1)); }
  done

  # The escape, both ways, on a real file.
  work="target/doctrine_scratch/lockstep_claim"; mkdir -p "$work"
  probe="$work/selftest.md"
  cat > "$probe" <<'PROBE'
## A leaf

- [x] **LOCKSTEP** — `MEMORY.md` carries the same scope.
- lockstep: MEMORY.md unchanged (this leaf changes no resume pointer)

## Another leaf

- [x] **LOCKSTEP** — `CHANGELOG.md`.
PROBE
  [ "$(escape_sections "$probe" MEMORY.md)" = "1" ] || {
    echo "SELF-TEST: the escape was not found in its own section" >&2; fails=$((fails+1)); }
  [ -z "$(escape_sections "$probe" CHANGELOG.md)" ] || {
    echo "SELF-TEST: an escape was found for a document that has none" >&2; fails=$((fails+1)); }
  [ "$(section_of "$probe" 4)" = "1" ] || {
    echo "SELF-TEST: section_of mis-attributed line 4" >&2; fails=$((fails+1)); }
  [ "$(section_of "$probe" 8)" = "6" ] || {
    echo "SELF-TEST: section_of mis-attributed line 8 ($(section_of "$probe" 8))" >&2; fails=$((fails+1)); }
  rm -f "$probe"

  # ⛔ Through `judge`, the path the gate runs (SIGNOFF-REPAIR.11.70.6): a WRAPPED box, whose
  # documents sit on its continuation line, and the LIST form, whose tree is one heading section,
  # so an escape written in ANOTHER leaf must not discharge a claim.
  every_line() { awk '{ print NR "\t" $0 }' "$1"; }
  : > "$work/changed.txt"
  cat > "$work/wrapped.md" <<'PROBE'
### TREE.1 — a leaf

- Status: `done`
- [x] **LOCKSTEP** — the book and the live ledgers,
  `CHANGELOG.md` among them.
PROBE
  every_line "$work/wrapped.md" > "$work/added.txt"
  judge wrapped.md "$work/wrapped.md" "$work/added.txt" "$work/changed.txt" | grep -q 'CHANGELOG.md' || {
    echo "SELF-TEST: a wrapped box naming an unstaged document on its continuation line passed" >&2; fails=$((fails+1)); }
  printf 'CHANGELOG.md\n' > "$work/changed-cl.txt"
  [ -z "$(judge wrapped.md "$work/wrapped.md" "$work/added.txt" "$work/changed-cl.txt")" ] || {
    echo "SELF-TEST: a wrapped box whose document IS staged was refused" >&2; fails=$((fails+1)); }
  cat > "$work/listed.md" <<'PROBE'
## Task Tree

- ID: `LIST.1`
  Status: `done`
  - [x] **LOCKSTEP** — `CHANGELOG.md` updated.

- ID: `LIST.2`
  Status: `done`
  - lockstep: CHANGELOG.md unchanged (another leaf's own decision)
PROBE
  every_line "$work/listed.md" > "$work/added.txt"
  judge listed.md "$work/listed.md" "$work/added.txt" "$work/changed.txt" | grep -q 'CHANGELOG.md' || {
    echo "SELF-TEST: another list-form leaf's escape discharged this leaf's claim" >&2; fails=$((fails+1)); }
  sed 's/^- ID: `LIST.2`$/  - lockstep: CHANGELOG.md unchanged (this leaf decided it)/' "$work/listed.md" > "$work/own.md"
  every_line "$work/own.md" > "$work/added.txt"
  [ -z "$(judge own.md "$work/own.md" "$work/added.txt" "$work/changed.txt")" ] || {
    echo "SELF-TEST: a list-form leaf's OWN escape did not discharge its claim" >&2; fails=$((fails+1)); }
  rm -f "$work/wrapped.md" "$work/listed.md" "$work/own.md" "$work/added.txt" "$work/changed.txt" "$work/changed-cl.txt"

  [ "$fails" -eq 0 ] || exit 1
  echo "$HEADLINE self-test: 2 claim shapes matched, 2 narrative lines ignored, 3 naming cases, the escape both ways, ${#LIVE_DOCS[@]} documents confirmed in COMMIT.md"
  exit 0
fi

# ── scope ───────────────────────────────────────────────────────────────────
if [ "${1:-}" = "--against" ]; then
  sha="${2:?--against needs a commit}"
  changed="$(git show --name-only --format= "$sha")"
  diff_for() { git diff "$sha^" "$sha" -- "$1"; }
  content_of() { git show "$sha:$1"; }
  scope="$(printf '%s\n' "$changed" | grep -E '^docs/tasks/.*\.md$' || true)"
else
  changed="$(git diff --cached --name-only --diff-filter=ACM 2>/dev/null || true)"
  diff_for() { git diff --cached -U0 -- "$1"; }
  content_of() { cat "$1"; }
  scope="$(printf '%s\n' "$changed" | grep -E '^docs/tasks/.*\.md$' || true)"
fi
[ -n "$scope" ] || exit 0

work="target/doctrine_scratch/lockstep_claim"; mkdir -p "$work"
errs=0
while IFS= read -r file; do
  [ -n "$file" ] || continue
  snapshot="$work/$(printf '%s' "$file" | tr '/' '_')"
  content_of "$file" > "$snapshot" 2>/dev/null || continue
  added_claim_lines diff_for "$file" > "$work/added.txt"
  printf '%s\n' "$changed" > "$work/changed.txt"
  found="$(judge "$file" "$snapshot" "$work/added.txt" "$work/changed.txt")"
  [ -n "$found" ] || continue
  if [ "$errs" -eq 0 ]; then
    echo "$HEADLINE: a LOCKSTEP box claims a document this commit does not touch." >&2
  fi
  printf '%s\n' "$found" >&2
  errs=$((errs + $(printf '%s\n' "$found" | grep -c .)))
done < <(printf '%s\n' "$scope")

if [ "$errs" -ne 0 ]; then
  cat >&2 <<'EXPLAIN'

  A ticked LOCKSTEP box is a claim about THIS commit, and a box naming a
  document the commit does not carry is a false checklist entry — the exact
  shape 6bf0c40 shipped, where a partially-failed scripted edit was staged with
  `git add -A` and the box said the edits had landed.

  Discharge it either way:
    1. make the edit and stage the document, or
    2. disclose the intent in the claim's own leaf (its section, or a section
       naming it):
         lockstep: <doc> unchanged (<why>)

  ⛔ Do not remove the document's name to silence this. The name is the claim;
     removing it hides what the leaf decided instead of recording it.
EXPLAIN
  exit 1
fi
exit 0
