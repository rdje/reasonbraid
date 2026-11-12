#!/usr/bin/env bash
# TASK-ACCEPTANCE — for staged CODE, check the deepest leaf this commit closes:
# required question lead-ins, a tool signature in its own/attached sections, and
# any path-conditional evidence in a ticked box. Core question lead-ins accept
# eligible plain bullets as well as ticked boxes; unticked boxes answer nothing.
# Authors must still tick their acceptance checkboxes and cite actual commands
# and results inside each one's own bullet. This gate does not mechanically
# bind every question to its own tool signature or establish execution/truth.
#
# ⭐ THE DISCIPLINE, stated with no project's nouns: a change lands with (a) the CAUSE located,
# (b) the EFFECT measured, and (c) a statement that nothing regressed — each backed by output
# from a tool that was actually run, not by prose. "I fixed it" is a claim; a pasted verdict is
# an artifact someone else can re-run.
#
# ⭐⭐ WHY SCOPING IS THE SOUNDNESS PROPERTY, not a stylistic nicety. THREE leakage holes have
# been MEASURED on the project this was distilled from, each making the check weaker than it reads:
#   (1) cross-FILE leakage — the greps ran over ALL staged task files, so a co-staged, unrelated
#       tree file could supply the signature for a leaf that carried none. That is exactly how
#       one leaf passed: on tokens belonging to a different tree.
#   (2) incidental-PROSE leakage — a label mentioned in prose answered a question;
#       the required family must instead lead an eligible acceptance bullet.
#   (3) 🔴 cross-LEAF leakage — the extractor stopped at the FIRST box matching each label and
#       exited. A project that keeps one tree file per work unit has many leaves in one file:
#       measured at 194 `ROOT CAUSE` boxes, of which the gate read exactly ONE, at line 388, from
#       a leaf closed long before. EVERY code commit was validated against that same historical
#       bullet. Unlike (1) and (2) this was total, not occasional (`SIGNOFF-REPAIR.11.2.6`).
#   ⇒ the checklist must belong to THE LEAF THIS COMMIT CLOSES. Anything looser is a check that
#     reports green on evidence it never tied to the change in front of it.
#
# ⭐⭐ AND AN INERT CONTROL DOES NOT HOLD A LINE — IT HIDES THAT THE LINE MOVED. Because (3) made
# this gate vacuous for ~200 commits, its VOCABULARY drifted out of the corpus unnoticed. It
# hard-gated `ROOT CAUSE` (13 uses) and `ADDRESSED` (14) while the project wrote
# `REPRODUCE / ISSUE` (142), `FIX / LOCKSTEP` (192) and `NO REGRESSION` (203). Two defects, one
# cause. The label families are a project seam now (`.doctrine/acceptance_labels.txt`), derived
# from a census of the real corpus rather than chosen — the same discipline this gate demands of
# the changes it admits.
#
# ⚠️ WHAT "OWNS" MEANS HERE, and why it is derived from the DIFF rather than the commit message:
# a pre-commit hook runs BEFORE the message exists, so the message cannot be read. The owner is
# the leaf whose `Status:` line this commit turns to `done` — a fact carried by the staged diff
# itself. A commit closes 2.75 leaves on average and up to 5, because parent lanes close with
# their child and legitimately carry no checklist of their own, so the DEEPEST closed leaf is the
# one asked. Measured over 300 commits: scoping to every closed leaf refuses 57.7 %; to the
# deepest, with the corpus-derived vocabulary, 17.5 % — and that residual is real, not noise.
#
# ⚠️ A COMMIT THAT CLOSES NO LEAF IS `NOT CHECKED`, reported rather than silently passed. An
# acceptance checklist is the artifact of a leaf CLOSING; a code change mid-leaf is legitimately
# incomplete. Ownership of that change is a different doctrine's job, and it has one.
#
# ⚠️ HONEST LIMIT: question coverage and the core tool-signature check have leaf
# scope, not per-checkbox attribution. Conditional evidence separately requires
# a matching citation in a ticked box. Neither check proves a command ran or its
# result is true. Authors/reviewers must consume actual checks and evidence under
# COMMIT.md; a green result here is a structural check, not correctness proof.
#
# ── PROJECT SEAMS (this is what keeps the check neutral) ─────────────────────────────────────
#   .doctrine/code_paths.txt       one extended regular expression per line — what counts as a
#                                  CODE change here, for this gate AND TASK-TREE-OWNERSHIP.
#                                  Absent -> the built-in default below (Rust workspace shape).
#   .doctrine/evidence_tokens.txt  one regular expression per line — YOUR tools' output signatures,
#                                  ADDED to the universal defaults. Absent -> defaults only.
#   .doctrine/acceptance_labels.txt  <NAME><TAB><regex> per line — the hard-gated questions in
#                                  YOUR project's spellings. REPLACES the defaults below.
# ⛔ Never hardcode one project's tool names in this file. That is the difference between a
#   portable standard and a fork of somebody else's workflow.
#
# CONTRACT (DOCTRINE_ENFORCEMENT.md §4): exit code is the verdict; explains on stderr;
# deterministic; read-only; staged-scope-aware; path-agnostic.
set -uo pipefail
# The leaf reader sits BESIDE this script, not in the repository being checked
# (`SIGNOFF-REPAIR.11.84`): resolved after `cd "$ROOT"`, `scripts/leaf_reader.py`
# named the checked repository's copy, which a test fixture or any other
# repository does not have, so every leaf read failed and nothing closed.
LEAF_READER="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)/leaf_reader.py"
ROOT="$(git rev-parse --show-toplevel)"; cd "$ROOT"

# ── what counts as a code change ─────────────────────────────────────────────────────────────
# ⛔ ONE definition, read by this gate and by TASK-TREE-OWNERSHIP (`--code-paths`), which kept a
# private glob until `SIGNOFF-REPAIR.11.40`: `scripts/` was code to this gate and not to that one,
# and neither counted a migration or a git hook. The seam is read from the INDEX, and ONLY from
# it: a commit is judged by the definition it carries, so an unstaged edit cannot narrow it.
default_code_re='(^|/)(crates|src|scripts|migrations|\.githooks)/|\.(rs|sh)$|(^|/)(Makefile|Cargo\.toml|Cargo\.lock)$'
seam="$(git show :.doctrine/code_paths.txt 2>/dev/null || true)"
code_re="$(printf '%s\n' "$seam" | grep -vE '^\s*(#|$)' | paste -sd'|' -)"
[ -n "$code_re" ] || code_re="$default_code_re"
if [ "${1:-}" = "--code-paths" ]; then printf '%s\n' "$code_re"; exit 0; fi

# ── the leaf, read through scripts/leaf_reader.py (SIGNOFF-REPAIR.11.70.5) ───────────────────
# ⛔ ONE reading, used by the gate, by `--debt` and by the self-test. This gate found a leaf only
# by a HEADING carrying its id, and a LIST-form tree (the form docs/tasks/TEMPLATE.md prescribes,
# every PHASE tree's) has no such heading, so every commit closing a list-form leaf was reported
# `NOT CHECKED`: no engine leaf's checklist was ever gated (scripts/census_leaf_forms.py). The
# self-test could not have noticed: it tested its own COPIES of the extractor. The reader handles
# both forms and reads a bullet WHOLE, its continuation lines included, because a long box wraps.

# ⛔ ONE definition of "the family is this bullet's LEAD-IN", used by the gate AND by `--debt`.
# Two copies of one rule drift — this repository has repaired that four times — and a debt
# census counting differently from the gate that produces the debt is exactly that bug.
# `[^[:alpha:]]*` steps over the checkbox, any emoji and the bold markers, stopping at the first
# letter, which must begin the label.
LEAD='^[[:space:]]*-[[:space:]]*(\[[xX]\][[:space:]]*)?[^[:alpha:]]*'

# Post-image line numbers of a unified diff's ADDED lines, read on stdin. The hunk header's third
# field is `+<start>[,<count>]`, the only sound way to say WHERE a line landed.
hunk_lines() {
  awk '
    /^@@/ { split($3, p, ","); n = substr(p[1], 2) + 0; next }
    /^\+\+\+/ { next }
    /^\+/ { print n; n++; next }
    /^ / { n++; next }
  '
}

# The leaves a set of added lines CLOSES: a status line of the leaf's OWN, `done`, landing on an
# added line. Emits "<depth>\t<leaf>", the depth being the number of dots in the id.
closed_from() {  # $1: added line numbers, $2: the blob they index
  python3 -B "$LEAF_READER" --statuses "$2" | awk -F'\t' '
    FNR == NR { add[$1 + 0] = 1; next }
    tolower($5) == "done" && (($4 + 0) in add) && !seen[$2]++ { print split($2, part, ".") - 1 "\t" $2 }
  ' "$1" -
}

# A leaf's lines: its own section and every section ATTACHED to it (a heading that names it, such
# as the template's `## Acceptance Checklist` or `## Commit acceptance — <ID>`), each without its
# opening line. A child's opening ends the parent's own section, so a parent never inherits its
# child's evidence.
leaf_section() {  # $1: the blob, $2: the leaf
  python3 -B "$LEAF_READER" --sections "$1" | awk -F'\t' -v want="$2" '$1 == want { print $3 " " $4 }' \
    | while read -r start end; do
        [ $((start + 1)) -le "$end" ] || continue
        sed -n "$((start + 1)),${end}p" "$1"
      done
}

# A leaf's bullets from an `--all-bullets` listing, each WHOLE, unticked boxes dropped: a box not
# yet done answers nothing. The gate and `--debt` both read bullets through this.
bullets_of() {  # $1: an --all-bullets listing, $2: the leaf
  awk -F'\t' -v want="$2" '$1 == want { sub(/^([^\t]*\t){4}/, ""); print }' "$1" \
    | grep -vE '^[[:space:]]*-[[:space:]]*\[[[:space:]]\]' || true
}

# The evidence a commit's paths DEMAND of the leaf it closes, a project seam:
# .doctrine/conditional_evidence.txt, <NAME><TAB><path ERE><TAB><evidence ERE> per line, the NAME
# first as in acceptance_labels.txt. A family is asked only when a staged path matches its second
# field, and answered when one of the leaf's TICKED boxes matches its third, case-insensitively,
# anywhere in the box: what is asked is that a run is CITED, not that a label leads.
# ⛔ A ticked box, never any bullet: the first control in place passed on a census note quoting
# CI's own clippy command — incidental prose, hole (2) above, walking back in through the new
# family (`SIGNOFF-REPAIR.11.81.1`). Prints "<NAME>\t<path ERE>" for each family asked and not
# answered. ONE definition, used by the gate, by `--calibrate-conditional` and by the self-test.
unanswered_conditions() {  # $1: the staged paths, $2: the leaf's bullets, $3: the seam's rows
  while IFS="$(printf '\t')" read -r name paths evidence; do
    [ -n "$paths" ] && [ -n "$evidence" ] || continue
    grep -qE "$paths" "$1" || continue
    grep -E '^[[:space:]]*-[[:space:]]*\[[xX]\]' "$2" | grep -qiE "$evidence" \
      || printf '%s\t%s\n' "$name" "$paths"
  done < "$3"
}

# The staged diff's added lines of one file: the only git read in the closure, so the self-test
# replaces this one function and runs everything else as the gate does.
added_lines() { git diff --cached -U0 -- "$1" | hunk_lines; }

# The leaves this commit closes. Emits "<depth>\t<leaf>".
closed_leaves() {  # $1: the staged file, $2: its staged blob
  added_lines "$1" > "$tmp/added.txt"
  closed_from "$tmp/added.txt" "$2"
}

leaf_bullets() {  # $1: the blob, $2: the leaf
  local listing
  listing="$(mktemp "$ROOT/target/doctrine_scratch/task-acceptance-bullets.XXXXXX")"
  python3 -B "$LEAF_READER" --all-bullets "$1" > "$listing"
  bullets_of "$listing" "$2"
  rm -f "$listing"
}

# ── self-test ────────────────────────────────────────────────────────────────────────────────
# Two-sided, and the NEGATIVE arm is the extractor this gate REPLACED: a first-box scan over the
# whole file. It must FAIL the cross-leaf fixture that the real extractor passes, or arm (1) is
# passing for an unrelated reason (`a-control-that-passes-for-an-unrelated-reason`). Pure text in,
# verdict out — no git index, so it costs milliseconds and runs on every commit.
if [ "${1:-}" = "--self-test" ]; then
  fails=0
  scratch="$ROOT/target/doctrine_scratch"; mkdir -p "$scratch"
  st="$(mktemp -d "$scratch/task-acceptance-selftest.XXXXXX")"; trap 'rm -rf "$st"' EXIT

  cat > "$st/tree.md" <<'FIXTURE'
# A tree

### PROJ.1 — a lane that closed long ago
- [x] **ROOT CAUSE** — cargo test rc=0
- [x] **ADDRESSED** — test result: ok. 3 passed
- [x] **NO REGRESSION** — make -n rc=0
- Status: `done`.

### PROJ.2 — the lane closing now
- Opened: `pending`.
- Status: `done`.

#### PROJ.2.1 — the leaf closing now
- REPRODUCED: the probe returned rc=1 before the change.
- THE REPAIR: bind the identifier; test result: ok. 9 passed
- NO REGRESSION: the neighbouring suite is unchanged, rc=0.
- Status: `done`.

#### PROJ.3.1 — a leaf that TALKS about the labels without answering them
- **The finding.** The gate wants ROOT CAUSE, ADDRESSED and NO REGRESSION in every leaf.
- **The census.** `NO REGRESSION` appears 203 times; rc=0.
- Status: `pending`.
FIXTURE

  # The GATE'S OWN functions, given "every line was added": never copies of them. The copies this
  # self-test carried went blind with the gate and could not tell (SIGNOFF-REPAIR.11.70.5).
  owners_of() {
    local blob="$1"
    added_lines() { seq 1 "$(wc -l < "$blob")"; }  # the one git read, replaced: every line added
    tmp="$st" closed_leaves "(fixture)" "$blob"
  }
  section_of() { leaf_section "$1" "$2"; }

  # (1) all three leaves are seen as closed, and the DEEPEST is PROJ.2.1 — not PROJ.1,
  #     whose complete checklist is the bullet the old extractor would have read.
  got="$(owners_of "$st/tree.md" | sort -n | tail -1 | cut -f2)"
  [ "$got" = "PROJ.2.1" ] || { echo "SELF-TEST: deepest closed leaf was '$got', expected PROJ.2.1" >&2; fails=$((fails+1)); }
  [ "$(owners_of "$st/tree.md" | wc -l | tr -d ' ')" = "3" ] || {
    echo "SELF-TEST: expected 3 closed leaves in the fixture" >&2; fails=$((fails+1)); }

  # (2) a parent NEVER inherits its child's evidence: PROJ.2's own section is two bullets.
  section_of "$st/tree.md" "PROJ.2" > "$st/parent.txt"
  if grep -qiE "no.?regress" "$st/parent.txt"; then
    echo "SELF-TEST: the parent lane inherited its child's NO REGRESSION bullet" >&2; fails=$((fails+1))
  fi

  # (3) the closing leaf's own section answers all three families, in the project's spellings.
  section_of "$st/tree.md" "PROJ.2.1" > "$st/leaf.txt"
  for kw in 'reproduce' 'the repair' 'no.?regress'; do
    grep -qiE "$kw" "$st/leaf.txt" || { echo "SELF-TEST: PROJ.2.1 should answer '$kw'" >&2; fails=$((fails+1)); }
  done

  # (4) 🔴 THE NEGATIVE ARM — the extractor this gate replaced. It reads the FIRST box matching
  #     each label and stops, so it validates PROJ.1 and reports green while PROJ.2.1, the leaf
  #     actually closing, carries no box at all. If this degenerate scan does NOT pick PROJ.1,
  #     the fixture no longer reproduces the defect and arm (1) proves nothing.
  first_box="$(awk '
    /^#+[ \t]/ { cur = ""; if (match($0, /[A-Z][A-Z0-9-]+(\.[0-9]+)+/)) cur = substr($0, RSTART, RLENGTH); next }
    /^[[:space:]]*-[[:space:]]*\[[xX]\]/ { if (match(tolower($0), /root.?cause/)) { print cur; exit } }
  ' "$st/tree.md")"
  [ "$first_box" = "PROJ.1" ] || {
    echo "SELF-TEST: the degenerate first-box scan chose '$first_box', so the fixture does not reproduce the cross-leaf hole" >&2
    fails=$((fails+1)); }

  # (4b) 🔴 INCIDENTAL PROSE ANSWERS NOTHING — the defect this gate's own in-situ falsification
  #      found. PROJ.3.1 MENTIONS all three labels and answers none; its bullets lead with "The
  #      finding" and "The census". A family matched anywhere in the bullet passes it, which is
  #      how a leaf ABOUT the vocabulary satisfies the vocabulary. The lead-in anchor is the
  #      difference, so both directions are asserted here.
  lead='^[[:space:]]*-[[:space:]]*(\[[xX]\][[:space:]]*)?[^[:alpha:]]*'
  section_of "$st/tree.md" "PROJ.3.1" > "$st/prose.txt"
  if grep -qiE "${lead}(no.?regress)" "$st/prose.txt"; then
    echo "SELF-TEST: incidental prose answered NO REGRESSION" >&2; fails=$((fails+1))
  fi
  if ! grep -qiE "no.?regress" "$st/prose.txt"; then
    echo "SELF-TEST: the prose fixture no longer MENTIONS the label, so arm (4b) proves nothing" >&2
    fails=$((fails+1))
  fi
  # ...and the real answers still read, so the anchor is not simply refusing everything.
  section_of "$st/tree.md" "PROJ.2.1" > "$st/leaf2.txt"
  for kw in 'reproduce' 'the repair' 'no.?regress'; do
    grep -qiE "${lead}($kw)" "$st/leaf2.txt" || {
      echo "SELF-TEST: the lead-in anchor rejected a real answer to '$kw'" >&2; fails=$((fails+1)); }
  done

  # (5) an UNTICKED box does not answer its question.
  printf -- '### PROJ.9 — a leaf\n\n- Status: `done`\n- [ ] **NO REGRESSION** — not run yet\n' > "$st/unticked.txt"
  if leaf_bullets "$st/unticked.txt" PROJ.9 | grep -qiE "no.?regress"; then
    echo "SELF-TEST: an unticked box satisfied its label" >&2; fails=$((fails+1))
  fi

  # (6) the hunk parser reads POST-image line numbers, never line TEXT. Matching by text is the
  #     measured mistake: a `Status: done` line is byte-identical for every leaf.
  printf '%s\n' '@@ -1,0 +7,2 @@' '+alpha' '+beta' '@@ -20,1 +30,1 @@' '-old' '+gamma' > "$st/diff.txt"
  got="$(hunk_lines < "$st/diff.txt" | tr '\n' ' ')"
  [ "$got" = "7 8 30 " ] || { echo "SELF-TEST: hunk parser returned '$got', expected '7 8 30 '" >&2; fails=$((fails+1)); }

  # (7) ⛔ THE LIST FORM, docs/tasks/TEMPLATE.md's and every PHASE tree's (SIGNOFF-REPAIR.11.70.5):
  #     the closing leaf is found, its WRAPPED boxes answer every family, the evidence on a box's
  #     continuation line counts, and its parent inherits nothing.
  cat > "$st/list.md" <<'FIXTURE'
# P: a tree
## Task Tree

- ID: `PROJ.4`
  Status: `done`

  - ID: `PROJ.4.1`
    Status: `done`
    - [x] **REPRODUCED** — the probe returned
      rc=1 before the change.
    - [x] **FIX** — bind the identifier.
    - [x] **NO REGRESSION** — the neighbouring suite,
      test result: ok. 9 passed

  - ID: `PROJ.4.2`
    Status: `pending`
FIXTURE
  got="$(owners_of "$st/list.md" | sort -n | tail -1 | cut -f2)"
  [ "$got" = "PROJ.4.1" ] || { echo "SELF-TEST: list form: deepest closed leaf was '$got', expected PROJ.4.1" >&2; fails=$((fails+1)); }
  [ "$(owners_of "$st/list.md" | wc -l | tr -d ' ')" = "2" ] || {
    echo "SELF-TEST: list form: expected 2 closed leaves" >&2; fails=$((fails+1)); }
  leaf_bullets "$st/list.md" PROJ.4.1 > "$st/list-bullets.txt"
  for kw in 'reproduce' '\bfix\b' 'no.?regress'; do
    grep -qiE "${LEAD}($kw)" "$st/list-bullets.txt" || {
      echo "SELF-TEST: list form: PROJ.4.1 should answer '$kw'" >&2; fails=$((fails+1)); }
  done
  grep -qE 'test result: ok' "$st/list-bullets.txt" || {
    echo "SELF-TEST: list form: a box's evidence on its continuation line was not read" >&2; fails=$((fails+1)); }
  # (8) an ATTACHED checklist, the template's own shape: a section whose heading names the leaf.
  printf -- '- ID: `PROJ.5`\n  Status: `done`\n\n## Acceptance Checklist (PROJ.5)\n\n- [x] **ROOT CAUSE** — rc=1 before\n- [x] **FIX** — done\n- [x] **NO REGRESSION** — rc=0\n' > "$st/attached.md"
  for kw in 'root.?cause' '\bfix\b' 'no.?regress'; do
    leaf_bullets "$st/attached.md" PROJ.5 | grep -qiE "${LEAD}($kw)" || {
      echo "SELF-TEST: an attached checklist did not answer '$kw' for its leaf" >&2; fails=$((fails+1)); }
  done
  section_of "$st/attached.md" PROJ.5 | grep -qE 'rc=0' || {
    echo "SELF-TEST: an attached checklist's evidence was not in its leaf's section" >&2; fails=$((fails+1)); }
  if section_of "$st/list.md" PROJ.4 | grep -qiE 'no.?regress'; then
    echo "SELF-TEST: list form: the parent inherited its child's evidence" >&2; fails=$((fails+1))
  fi

  # (9) CONDITIONAL EVIDENCE (`SIGNOFF-REPAIR.11.81.1`): a family a staged path demands. Asked only
  #     when a staged path matches; answered by a ticked box citing the run, its command wrapped
  #     onto a continuation line included; an unticked box answers nothing, and neither does a
  #     plain bullet QUOTING the command (PROJ.7's census note, the shape the first control met).
  printf 'TOOL-RAN\t\\.src$\tthe-tool[^|]*--strict\n' > "$st/cond.txt"
  printf '%s\n' 'docs/notes.md' 'lib/core.src' > "$st/staged-code.txt"
  printf '%s\n' 'docs/notes.md' > "$st/staged-docs.txt"
  cat > "$st/cond.md" <<'FIXTURE'
- ID: `PROJ.6`
  Status: `done`
  - [x] **FIX** — the repair; test result: ok. 2 passed
  - [x] **NO REGRESSION** — `the-tool --all
    --strict` rc=0

- ID: `PROJ.7`
  Status: `done`
  - Census: CI runs `the-tool --all --strict` at push, and nothing else does.
  - [x] **NO REGRESSION** — test result: ok. 2 passed
  - [ ] **LINT** — `the-tool --strict`, not run yet
FIXTURE
  leaf_bullets "$st/cond.md" PROJ.6 > "$st/cond-answered.txt"
  leaf_bullets "$st/cond.md" PROJ.7 > "$st/cond-unanswered.txt"
  got="$(unanswered_conditions "$st/staged-code.txt" "$st/cond-unanswered.txt" "$st/cond.txt" | cut -f1)"
  [ "$got" = "TOOL-RAN" ] || {
    echo "SELF-TEST: conditional: a staged path's family went unasked, or an unticked box or a prose note answered it (got '$got')" >&2
    fails=$((fails+1)); }
  [ -z "$(unanswered_conditions "$st/staged-code.txt" "$st/cond-answered.txt" "$st/cond.txt")" ] || {
    echo "SELF-TEST: conditional: a ticked box citing the run, wrapped onto its continuation line, did not answer" >&2
    fails=$((fails+1)); }
  [ -z "$(unanswered_conditions "$st/staged-docs.txt" "$st/cond-unanswered.txt" "$st/cond.txt")" ] || {
    echo "SELF-TEST: conditional: a family was asked although no staged path matches it" >&2
    fails=$((fails+1)); }

  if [ "$fails" -ne 0 ]; then
    echo "SELF-TEST FAILED: $fails arm(s)" >&2; exit 1
  fi
  echo "SELF-TEST: deepest-closed-leaf chosen over a complete sibling checklist, parent does not inherit its child's evidence, all three families answered in the project's spellings, incidental prose about a label answers nothing, the replaced first-box scan picks the WRONG leaf, an unticked box answers nothing, hunk parser reads post-image line numbers; in the LIST form the closing leaf found, its wrapped boxes answering every family with evidence on a continuation line, its parent inheriting nothing; and a conditional family asked only for a matching staged path, answered by a wrapped ticked citation, never by an unticked box or a note quoting the command"
  exit 0
fi

# grep a FILE, never `printf "$var" | grep -q`: under pipefail, grep -q exits at the first match
# and the producer takes SIGPIPE, so the pipeline reports FAILURE ON SUCCESS once the input is
# large. That failure mode is silent and, at a `|| continue`, fails OPEN.
# ⛔ §13: scratch is REPOSITORY-derived, never ambient. A bare `mktemp -d` follows
# TMPDIR, measured on a different volume from this checkout, so a gate that enforces
# doctrine would itself be writing project data off the repository's storage.
# `mktemp` still names the directory by EXCLUSIVE CREATION — the half of
# STORAGE-LOCALITY that a clock-proposed name gets wrong (SIGNOFF-REPAIR.11.2.2).
scratch="$ROOT/target/doctrine_scratch"; mkdir -p "$scratch"
tmp="$(mktemp -d "$scratch/task-acceptance.XXXXXX")"; trap 'rm -rf "$tmp"' EXIT
# ── evidence signatures ──────────────────────────────────────────────────────────────────────
# Universal defaults. Every entry is either standard Rust/Cargo tooling (this template is a Rust
# scaffold, so these apply to ANY consumer) or plain build-flow forensics available in ANY
# project. ⛔ No entry may name a specific project's tool.
#
# ⚠️ PRICED AGAINST A REAL CORPUS, and the first cut was TOO NARROW — measured, not guessed.
# The first version of this list rejected a leaf whose boxes cited `awk version 20200816`,
# `probes: 3 pass / 6 fail` and `exit=0`: all genuinely tool-emitted, none matched. That is the
# failure mode where *a signature family that does not fit the real corpus becomes a gate authors
# learn to waive*. Generic result shapes (`exit=N`, `rc=N`, `N pass / N fail`, version banners)
# were added because they are what tools actually print — not to make the gate easier.
DEFAULT_SIG='error\[E[0-9]{4}\]|could not compile|clippy::[a-z_]{3,}|panicked at|assertion (failed|`)|test result: (ok|FAILED)|running [0-9]+ tests?|cargo (test|build|bench|flamegraph)|flamegraph|self-time|call-graph|/usr/bin/sample|\bspindump\b|\bperf (record|stat)\b|\bvalgrind\b|git (ls-files|log -S|log --all -S|rev-list|fsck|reflog|diff-tree|merge-base|cat-file|show )|\bshellcheck\b|bash -n |sh -n |make -n |make --dry-run|\bE2BIG\b|\bENOSPC\b|\bEACCES\b|\bARG_MAX\b|exit(ed)?[ =:](code )?[0-9]+|\brc=[0-9]+|PIPESTATUS|[0-9]+ (pass|passed|ok)[ ,/]+[0-9]+ (fail|failed)|version [0-9]{4,}|[0-9]+\.[0-9]+\.[0-9]+'
SIG="$DEFAULT_SIG"
if [ -f .doctrine/evidence_tokens.txt ]; then
  extra="$(grep -vE '^\s*(#|$)' .doctrine/evidence_tokens.txt | paste -sd'|' -)"
  [ -n "$extra" ] && SIG="$SIG|$extra"
fi

# ── the hard-gated questions, a project seam ─────────────────────────────────────────────────
# Portable defaults. Generic engineering words only — never one project's nouns. A project whose
# corpus says it differently declares that in .doctrine/acceptance_labels.txt, which REPLACES
# these; see that file for why the seam exists and how its regexes were derived.
LABEL_FILE=".doctrine/acceptance_labels.txt"
if [ -f "$LABEL_FILE" ]; then
  grep -vE '^[[:space:]]*(#|$)' "$LABEL_FILE" > "$tmp/labels.txt"
else
  printf '%s\t%s\n' \
    "ROOT CAUSE"    'root.?cause|reproduce|reproduced|\bissue\b|measured|the census|the defect' \
    "ADDRESSED"     'addressed|\bfix\b|decided|the decision|the repair|the rule|the result' \
    "NO REGRESSION" 'no.?regress' > "$tmp/labels.txt"
fi
[ -s "$tmp/labels.txt" ] || { echo "TASK-ACCEPTANCE: $LABEL_FILE declares no label families." >&2; exit 1; }

# LEAD, the lead-in rule, is defined ONCE with the shared reading above.

# ── the evidence a staged path demands, a project seam (`SIGNOFF-REPAIR.11.81.1`) ─────────────
# Read from the INDEX, like the code-path seam: a commit is judged by the families it carries.
# Absent ⇒ no family is conditional. unanswered_conditions, defined with the shared reading
# above, judges one leaf against it.
COND_FILE=".doctrine/conditional_evidence.txt"
{ git show ":$COND_FILE" 2>/dev/null || true; } | grep -vE '^[[:space:]]*(#|$)' > "$tmp/conditional.txt" || true

# ── pricing a conditional family against history, before it is relied on ────────────────────
#     scripts/check_task_acceptance.sh --calibrate-conditional [N]
# Replays the last N commits that touch a task tree (default 300). For each, the files it changed
# stand in for the staged set and its own tree for the index; the gate's functions find the
# DEEPEST leaf it closes and judge that leaf's bullets against the seam as staged NOW. Prints how
# many commits a family was asked of, how many would have been refused, and which.
if [ "${1:-}" = "--calibrate-conditional" ]; then
  limit="${2:-300}"
  [ -s "$tmp/conditional.txt" ] || { echo "TASK-ACCEPTANCE: $COND_FILE declares no family (stage it first)." >&2; exit 1; }
  asked=0; refused=0; : > "$tmp/refusals.txt"
  for c in $(git log --format=%H -n "$limit" -- 'docs/tasks/*.md'); do
    git diff --name-only --no-renames "$c^" "$c" > "$tmp/c-staged.txt" 2>/dev/null || continue
    : > "$tmp/c-owners.txt"
    git diff --name-only --no-renames --diff-filter=d "$c^" "$c" -- 'docs/tasks/*.md' \
      | grep -E '^docs/tasks/[^/]+\.md$' | grep -vE '(^|/)TEMPLATE\.md$' > "$tmp/c-trees.txt" || true
    while IFS= read -r tree; do
      [ -n "$tree" ] || continue
      git show "$c:$tree" > "$tmp/c-blob.md" 2>/dev/null || continue
      git diff -U0 "$c^" "$c" -- "$tree" | hunk_lines > "$tmp/c-added.txt"
      closed_from "$tmp/c-added.txt" "$tmp/c-blob.md" | while IFS="$(printf '\t')" read -r depth id; do
        printf '%s\t%s\t%s\n' "$depth" "$tree" "$id"
      done >> "$tmp/c-owners.txt"
    done < "$tmp/c-trees.txt"
    [ -s "$tmp/c-owners.txt" ] || continue          # closes no leaf: the gate does not ask
    deepest="$(cut -f1 "$tmp/c-owners.txt" | sort -n | tail -1)"
    : > "$tmp/c-unanswered.txt"; : > "$tmp/c-asked.txt"
    while IFS="$(printf '\t')" read -r depth tree id; do
      [ "$depth" = "$deepest" ] || continue
      git show "$c:$tree" > "$tmp/c-blob.md"
      leaf_bullets "$tmp/c-blob.md" "$id" > "$tmp/c-bullets.txt"
      : > "$tmp/c-none.txt"
      [ -n "$(unanswered_conditions "$tmp/c-staged.txt" "$tmp/c-none.txt" "$tmp/conditional.txt")" ] \
        && echo asked >> "$tmp/c-asked.txt"
      unanswered_conditions "$tmp/c-staged.txt" "$tmp/c-bullets.txt" "$tmp/conditional.txt" \
        | while IFS="$(printf '\t')" read -r name _; do printf '%s\t%s\n' "$id" "$name"; done >> "$tmp/c-unanswered.txt"
    done < "$tmp/c-owners.txt"
    [ -s "$tmp/c-asked.txt" ] || continue           # no staged path asks a family
    asked=$((asked + 1))
    if [ -s "$tmp/c-unanswered.txt" ]; then
      refused=$((refused + 1))
      sed "s/^/$(git log -1 --format='%h %ad' --date=short "$c")	/" "$tmp/c-unanswered.txt" >> "$tmp/refusals.txt"
    fi
  done
  echo "TASK-ACCEPTANCE conditional evidence, over the last $limit commits touching a task tree:"
  echo "  $asked closed a leaf while staging a path a family asks about; $refused would have been refused."
  sed 's/^/    /' "$tmp/refusals.txt"
  exit 0
fi

# ── the debt this gate did not ask about while it was inert ──────────────────────────────────
# ⛔ PRINTED, NEVER RESTATED IN PROSE. The gate was vacuous for ~200 commits, so leaves closed
# without being asked these questions. That population is real and it is NOT cleared by repairing
# the gate: the check is staged-scope-aware and only ever examines the leaf closing NOW, so
# history neither blocks a commit nor gets fixed by one.
#
# ⛔ AND IT MUST NOT BE BACKFILLED. Writing "NO REGRESSION: ..." into a leaf closed weeks ago
# would be manufacturing evidence after the fact — asserting a suite was run when no one ran it.
# That is the one thing this gate exists to prevent, so doing it to satisfy the gate would be
# self-defeating. The decision is recorded in docs/decisions/; this flag keeps the number honest
# and countable instead of letting it become a sentence nobody can re-derive.
#
#     scripts/check_task_acceptance.sh --debt
if [ "${1:-}" = "--debt" ]; then
  : > "$tmp/debt.txt"; total=0
  for tree in $(git ls-files 'docs/tasks/*.md' | grep -vE '(^|/)TEMPLATE\.md$'); do
    python3 -B "$LEAF_READER" --all-bullets "$tree" > "$tmp/all.tsv"
    python3 -B "$LEAF_READER" --statuses "$tree" \
      | awk -F'\t' 'tolower($5) == "done" && !seen[$2]++ { print $2 }' > "$tmp/closed.txt"
    while IFS= read -r id; do
      [ -n "$id" ] || continue
      total=$((total + 1))
      bullets_of "$tmp/all.tsv" "$id" > "$tmp/b.txt"
      missing=""
      while IFS="$(printf '\t')" read -r label kw; do
        [ -n "$label" ] || continue
        grep -qiE "$LEAD($kw)" "$tmp/b.txt" || missing="$missing $label;"
      done < "$tmp/labels.txt"
      if [ -n "$missing" ]; then printf '%s\t%s\t%s\n' "$tree" "$id" "$missing" >> "$tmp/debt.txt"; fi
    done < "$tmp/closed.txt"
  done
  owing="$(grep -c . "$tmp/debt.txt" || true)"
  echo "TASK-ACCEPTANCE debt: $owing of $total closed leaves answer fewer than every question."
  echo "  Closed while this gate was inert (SIGNOFF-REPAIR.11.2.6). NOT backfilled — see"
  echo "  docs/decisions/ for why manufacturing the evidence afterwards would defeat the gate."
  sed 's/^/    /' "$tmp/debt.txt"
  exit 0
fi


# Every status, and a rename as its old AND new path: `--diff-filter=ACM` hid D and R, so a
# commit that only deleted or moved code was not a code change here (`SIGNOFF-REPAIR.11.40`).
staged="$(git diff --cached --name-only --no-renames 2>/dev/null || true)"
[ -n "$staged" ] || exit 0

printf '%s\n' "$staged" > "$tmp/staged.txt"
# A tree deleted by this commit owns nothing, so leaves come from the set without deletions.
git diff --cached --name-only --no-renames --diff-filter=d > "$tmp/present.txt" 2>/dev/null || true

grep -E "$code_re" "$tmp/staged.txt" > "$tmp/code.txt" 2>/dev/null || true
[ -s "$tmp/code.txt" ] || exit 0          # pure-docs change: this doctrine does not govern it

# ⛔ TEMPLATE.md is the blank form authors COPY — its boxes are deliberately unticked, so
# treating it as a leaf makes the doctrine block every commit that edits the template. Found by
# this check refusing its own commit: a FALSE POSITIVE, unlike the two refusals before it, which
# were correct. The same exclusion exists in the layer-C check in this repo (INDEX/TEMPLATE).
# A tree is docs/tasks/<TREE-ID>.md (TASK_TREE_README.md). Nested evidence is
# neither another owning tree nor a substitute for staging the real owner.
grep -E '^docs/tasks/[^/]+\.md$' "$tmp/present.txt" | grep -vE '(^|/)TEMPLATE\.md$' \
  > "$tmp/leaves.txt" 2>/dev/null || true
if [ ! -s "$tmp/leaves.txt" ]; then
  {
    echo "TASK-ACCEPTANCE: a CODE change is staged but NO owning task-tree leaf (docs/tasks/*.md) is."
    echo "  staged code:"; sed 's/^/    /' "$tmp/code.txt"
    echo "  Stage the docs/tasks/<TREE>.md that owns this change, carrying the acceptance checklist."
  } >&2
  exit 1
fi

# ── who OWNS this commit: the leaf whose Status turns to `done` in the staged diff ───────────
# POST-image line numbers of the added lines. `-U0` so a hunk is exactly its additions; the
# hunk header's third field is `+<start>[,<count>]`, which is the only sound way to say WHERE a
# line landed. ⛔ Matching added lines by their TEXT is not sound and was tried: `- Status:
# `done`` is byte-identical for every leaf, so one commit appeared to close dozens.
# added_lines and closed_leaves are defined with the shared reading, above the self-test.

# ⚠️ The line numbers above index the STAGED blob, so the content read beside them
# must be the staged blob too. Reading the working tree would silently misalign
# every attribution whenever a file is edited after `git add` — a pre-commit hook
# is exactly where that happens.
staged_blob() {
  git show ":$1" 2>/dev/null
}

: > "$tmp/owners.txt"
n=0
while IFS= read -r leaf; do
  n=$((n + 1))
  blob="$tmp/staged-$n.md"
  staged_blob "$leaf" > "$blob" || continue
  [ -s "$blob" ] || continue
  printf '%s\t%s\n' "$leaf" "$blob" >> "$tmp/blobs.txt"
  closed_leaves "$leaf" "$blob" | while IFS="$(printf '\t')" read -r depth id; do
    printf '%s\t%s\t%s\t%s\n' "$depth" "$leaf" "$id" "$blob" >> "$tmp/owners.txt"
  done
done < "$tmp/leaves.txt"

if [ ! -s "$tmp/owners.txt" ]; then
  echo "task-acceptance: NOT CHECKED — this commit closes no task-tree leaf."
  echo "  A code change mid-leaf is legitimately incomplete; the acceptance checklist is the"
  echo "  artifact of a leaf CLOSING. Ownership of the change is TASK-TREE-OWNERSHIP's question."
  exit 0
fi

# The DEEPEST closed leaf is the one asked: a parent lane closes with its child and carries no
# checklist of its own. Ties (two equally deep leaves) are all asked.
deepest="$(cut -f1 "$tmp/owners.txt" | sort -n | tail -1)"

# ── the checklist of the leaf that owns this commit ──────────────────────────────────────────
fail=0
while IFS="$(printf '\t')" read -r depth file id blob; do
  [ "$depth" = "$deepest" ] || continue

  # The leaf's own section: every line whose nearest preceding leaf heading is this leaf. A
  # child's heading ends it, so a parent never inherits its child's evidence.
  leaf_section "$blob" "$id" > "$tmp/section.txt"

  if [ ! -s "$tmp/section.txt" ]; then
    echo "TASK-ACCEPTANCE: $file — leaf $id closes here but has no section to read." >&2
    fail=1; continue
  fi
  # A bullet answers a question unless it is an UNTICKED box: `- [ ] ROOT CAUSE`
  # is the shape of a checklist not yet done, and it must never satisfy the gate.
  leaf_bullets "$blob" "$id" > "$tmp/bullets.txt"

  # ⛔ THE FAMILY MUST BE THE BULLET'S LEAD-IN, never a word anywhere inside it. Found by
  # falsifying this gate in situ against its own leaf: that leaf DISCUSSES the label
  # `NO REGRESSION`, so five prose bullets mentioning it satisfied the question and deleting
  # the real checklist bullet changed nothing. That is leakage hole (2) — incidental prose —
  # walking back in through the widened vocabulary, and a self-referential leaf is exactly where
  # it bites. `[^[:alpha:]]*` steps over the checkbox, the emoji and the bold markers and stops
  # at the first letter, which must begin the label. Priced: 17.5 % -> 20.6 % refused over 300
  # commits, and the extra refusals are prose that was never a checklist answer.
  while IFS="$(printf '\t')" read -r label kw; do
    [ -n "$label" ] || continue
    if ! grep -qiE "$LEAD($kw)" "$tmp/bullets.txt"; then
      {
        echo "TASK-ACCEPTANCE: $file — leaf $id closes in this commit but no bullet answers '$label'."
        echo "  The checklist belongs to the leaf THIS commit closes, not to the file's first leaf."
        echo "  Add the bullet, or declare your project's spelling in $LABEL_FILE."
      } >&2
      fail=1
    fi
  done < "$tmp/labels.txt"

  # A tick is a claim; the leaf must cite something re-runnable. Scoped to this leaf's own
  # section — which is what holes (1) and (3) were both about.
  if ! grep -qE "$SIG" "$tmp/section.txt"; then
    {
      echo "TASK-ACCEPTANCE: $file — leaf $id answers every question but cites no tool output."
      echo "  A claim is not an artifact. Paste the invocation and its real result into the leaf,"
      echo "  or declare your project's signatures in .doctrine/evidence_tokens.txt."
    } >&2
    fail=1
  fi

  # The evidence this commit's paths demand of it, declared in the conditional seam.
  unanswered_conditions "$tmp/staged.txt" "$tmp/bullets.txt" "$tmp/conditional.txt" > "$tmp/unanswered.txt"
  while IFS="$(printf '\t')" read -r name paths; do
    [ -n "$name" ] || continue
    {
      echo "TASK-ACCEPTANCE: $file — leaf $id closes in this commit, which stages a path matching"
      echo "  '$paths', and no ticked box of the leaf cites '$name' ($COND_FILE)."
      echo "  Run it, and paste the invocation with its result into a ticked box of the leaf."
    } >&2
    fail=1
  done < "$tmp/unanswered.txt"
done < "$tmp/owners.txt"

[ "$fail" -eq 0 ] || exit 1
echo "task-acceptance: OK (the leaf this commit closes answers every question, with tool output)"
exit 0
