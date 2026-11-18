#!/usr/bin/env bash
# scripts/check_doctrines.sh — THE GENERAL DOCTRINE ENFORCER (driver + registry).
#
# Runs every mechanizable doctrine check as one registry, reports per-doctrine
# PASS/FAIL, and exits NONZERO on any breach. Called by .githooks/pre-commit
# (fast local gate) and by CI (the backstop a local --no-verify cannot dodge).
#
# Enforcement layering (defense in depth):
#   E1 discovery  : the doctrine docs (README, MEMORY_ARCHITECTURE, TOOLBOX, docs/decisions/).
#   E2 self-check : THIS script + each registered scripts/check_*.sh (single source of truth).
#   E3 git hook   : .githooks/pre-commit calls this (activate via `git config core.hooksPath .githooks`).
#   E4 CI         : the same script runs in CI so a bypassed local hook still fails the build.
#
# To add a PROJECT-SPECIFIC doctrine, append a check to scripts/check_doctrines.project.sh
# (the pluggable slot) — never edit this driver's universal registry.
set -uo pipefail   # deliberately NOT -e: run ALL checks, collect every result, then report.

ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"
case "${1:-}" in
  ""|--full) mode=full ;;
  --fast) mode=fast ;;
  *) echo "usage: scripts/check_doctrines.sh [--fast|--full]" >&2; exit 2 ;;
esac
[ "$#" -le 1 ] || { echo "doctrine enforcement: extra arguments" >&2; exit 2; }

# Local views are disposable, ignored outputs. Prepare them on cold checkouts
# before any navigation/content check; never stage them (GENERATED_ARTIFACTS.md).
if [ -x knowledge-map/scripts/gen_knowledge_map.sh ]; then
  knowledge-map/scripts/gen_knowledge_map.sh > KNOWLEDGE_MAP.md || exit $?
fi
if [ -f scripts/build_book_pages.py ]; then
  python3 -B scripts/build_book_pages.py || exit $?
fi

# --- Self-guard: the registry is DATA, so it must not be executable ----------
#
# Each entry below is a bash DOUBLE-quoted string, so a backtick or a `$(...)`
# inside a description is command substitution — bash RUNS it when the array is
# assigned, in the pre-commit hook and in CI. This is not hypothetical: a
# description written with backticks around `- Status:` and `pending` printed
# "line 36: pending: command not found" and rendered with those words silently
# missing, because bash had executed them and substituted the empty result.
#
# The output damage is the visible half. The other half is that the driver every
# commit and every CI run depends on will execute whatever a description happens
# to contain. A registry is data; this refuses to let it be anything else.
#
# The scan reads this file's SOURCE TEXT and runs BEFORE the assignment below,
# so a breach is refused rather than executed. Describe a check in prose here and
# keep the backticked spelling for DOCTRINE_ENFORCEMENT.md, which is Markdown.
registry_source() {
  awk '/^DOCTRINES=\(/{inside=1; next} inside && /^\)/{exit} inside' "$1"
}
if offending="$(registry_source "${BASH_SOURCE[0]}" | grep -nE '`|\$\(|\$\{|\$[A-Za-z_]')"; then
  echo "DOCTRINE-REGISTRY: the registry must contain no shell expansion — it is data, not code." >&2
  printf '%s\n' "$offending" | sed 's/^/    /' >&2
  echo "  A backtick or \$(...) here is command substitution: bash RUNS it when the" >&2
  echo "  array is assigned, in the pre-commit hook and in CI, and the substituted" >&2
  echo "  result silently replaces the words in the rendered description." >&2
  echo "  Write the description in plain prose; DOCTRINE_ENFORCEMENT.md is where the" >&2
  echo "  backticked spelling belongs, because that file is Markdown." >&2
  exit 1
fi

# Universal registry. Each entry: "ID|what it proves|relative/path/to/check.sh"
DOCTRINES=(
  "GENERATED-ARTIFACTS|the complete index contains no declared generated outputs, including forced additions|.githooks/check_generated_artifacts.py"
  "MEMORY-ARCH|durable 4-layer memory architecture invariants (MEMORY_ARCHITECTURE.md)|scripts/check_memory_architecture.sh"
  "DOCPATH|tracked .md files carry no checkout-specific absolute paths|scripts/check_docpaths.sh"
  "TASK-TREE-OWNERSHIP|every staged code change is owned by a task-tree leaf|scripts/check_task_tree_ownership.sh"
  "README-STABILITY|README.md stays a stable landing page — a line cap AND a byte cap (README_POLICY.md)|scripts/check_readme_stability.sh"
  "WAIVER-ROUTING|a task leaf saying a gate does not apply names the leaf that owns fixing it|scripts/check_waiver_routing.sh"
  "TASK-ACCEPTANCE|a staged code change is owned by a leaf whose ticked checklist carries tool output IN each box|scripts/check_task_acceptance.sh"
  "LIVE-DOC-CURRENCY|no tracked document reports its own currency (Last updated: …) — git carries it, a hand-kept date is false the day after|scripts/check_live_doc_currency.sh"
  "LESSON-PROMOTION|a new dated lesson in DEV_NOTES.md is PROMOTED to the retrievable layer (docs/knowledge or a decisions record gaining answers:) or EXPLICITLY DECLINED in its leaf — never silently dropped|scripts/check_lesson_promotion.sh"
  "ROUTING-EVIDENCE|a task leaf that routes a finding OUT to another tree records a ROUTING EVIDENCE section — what was measured, and whether the finding reproduces outside the family it is sent to|scripts/check_routing_evidence.sh"
  "GAP-CLAIM-CENSUS|a task leaf that ADDS a nothing-checks-X claim records the census it rests on, in the same section — such a sentence quantifies over the whole tree and is false the moment one reader exists. A tracked census instrument under scripts/census_ counts as that census, and for the gate's first two hundred commits it did not, so the gate refused a claim already discharged by the instrument built to enumerate it and the cheapest route to green was a raw grep pasted beside it — a less durable census than the one already cited|scripts/check_gap_claims.sh"
  "HEADING-DEPTH|no tracked Markdown carries an ATX heading deeper than level 6 — seven hashes is a PARAGRAPH in GFM, so a tree that encodes depth in heading level silently stops being structure and its deepest leaves are attributed to the heading above them|scripts/check_heading_depth.sh"
  "TASK-STATUS|a task-tree leaf carries exactly ONE Status line — a later one silently supersedes an earlier one, the frontier is written from these lines, and a leaf that closed while its first line still said pending sat on the frontier for seven commits|scripts/check_task_status.sh"
  "TABLE-ARITY-RATCHET|a staged markdown file may not RAISE the number of table rows whose cell count disagrees with their header — GFM silently drops the extra cells or pads the missing ones|scripts/check_table_arity.sh"
  "LOCKSTEP-CLAIM|a ticked LOCKSTEP box may not name a core live document the commit does not stage — the box is a claim about THIS commit, and a partially-failed scripted edit staged with add -A is exactly how a false checklist entry ships|scripts/check_lockstep_claim.sh"
  "INDEX-FRONTIER|the task-tree index may not name a frontier its own tree does not — a second copy nothing derived drifted for 39 commits, starting at the very commit that closed the leaf it kept naming|scripts/check_tree_index_frontier.sh"
  "FRONTIER-STATUS|a frontier row's status column agrees with the leaf it names, row 1 is not a finished leaf, no unfinished leaf holds two rows, and no blank line severs the table — the first two are copies of one fact and drifted three times, once at row 1 itself; the third is invisible to them because two rows for one unfinished leaf both AGREE with it; and the fourth is what keeps the other three honest, because a blank line ends a GFM table and this gate then exits 0 over one nobody can read|scripts/check_frontier_status.py"
  "LEDGER-RUNWAY|the changelog ledger has room for the NEXT entry — headroom under its rotation threshold at least the p90 entry size measured over the last 60 non-rotation commits. The rotation procedure specified identity, retrieval and losslessness and never said how MUCH to retire, so every rotation re-decided it and two consecutive ones stopped at the threshold, leaving 344 and 296 bytes against a historical minimum of 705; the first forced another rotation one commit later. Calibrated over all 661 ledger versions: it fires on 64 and misses 1 of the 45 rotations, where the median bar misses 13 — recall is what this rule is for. Remedy is one command, never a raised threshold|scripts/rotate_changelog.py"
  "POINTER-CURRENCY|the layer-A resume pointer names the present — its latest_commit is HEAD or the commit being made, and its frontier leaf and status agree with the active tree row 1. Calibrated over all 646 versions of the pointer: 16 breaches across 15 commits, one of them a hand-written hash that is not a valid object in this repository and went unnoticed for the life of its commit. The message names WHICH copy moved, because the disagreement is symmetric — in 5 of the 10 frontier instances the tree row was the stale one|scripts/check_pointer_currency.py"
  "LEAF-ID-UNIQUE|no two task-tree leaves share one id — a leaf id IS its address, and the one near-miss this project has had was refused by FRONTIER-STATUS only by accident, because that gate resolves an id to the FIRST heading carrying it|scripts/check_leaf_id_unique.sh"
  "SCAFFOLD-COVERAGE|every check the doctrine registry NAMES is carried by the scaffold's NEUTRAL list — the list is a second copy of the registry and nothing derived it, so it drifted by seven checks and a project that pulled the spine could not make its first commit|scripts/check_scaffold_coverage.sh"
  "RUST-FORMATTING|the workspace passes cargo fmt --all --check — nothing ran it per commit, so unformatted Rust reached main and sat there; pushes go out in batches of about 300 commits, and a pre-push-only check cannot say which commit broke it|scripts/check_rust_formatting.sh"
  "SELF-TEST|every check and census instrument passes its OWN --self-test — nothing ran them before this gate, and one had been failing since the very commit that added it, because its probe was a literal the file itself contained|scripts/check_self_tests.sh"
  "BACKTICK-SUBSTITUTION|a backtick in shell text bash will EXPAND is command substitution, and when a literal was meant it silently empties the line: a demonstration log printed node dev secrets () for 626 commits with CI green, because the roadmap reference between the backticks was replaced by the output of running it. Parsed, not matched — every false positive this family produced came from quote nesting the obvious matcher cannot see, and the restriction to output commands that noise forced buys nothing once the parser is right. It is UNCONDITIONAL, so while a defect is present it refuses every commit rather than only the ones touching shell: the instance it was built from stood for 626 commits. The number comparable to a rejected gate is the false-positive count and it is zero, every hit in the history being one of three real sites in one file. Ask for the figures, never read them from here, since they move as history grows: scripts/check_backtick_substitution.py --calibrate prints them with the commit they belong to|scripts/check_backtick_substitution.py"
  "RUNTIME-ROOT|a storage base that reaches generated project data derives the repository root at RUNTIME — never from env!(CARGO_MANIFEST_DIR), which rustc expands so the base names the checkout the ARTIFACT WAS BUILT IN, and never from an ambient variable handed in by the caller. §12 is a standing policy: the root may be moved, even onto another filesystem, without the project noticing. The ambient half read as the careful option and was the worse one — seventeen sites reached for a cargo temporary directory and fell back to the compile-time root, and that variable is UNSET in this project's runs, so the fallback was the only path ever taken while a source comment stated the opposite as fact. The rule is about where the base LANDS, not about the macro: 13 uses name tracked source that travels with its crate and are correct, so a pattern matching the macro itself would condemn all thirteen and teach bypass. Parsed, not matched, because decidability was the open leg: a base BOUND to a local and joined in a LATER statement looked unresolved at fifteen consecutive commits until the classifier followed the one name to the end of its statement. It FAILS CLOSED on a base it cannot place. Ask for the figures rather than reading them here, since they move as history grows: scripts/check_runtime_root.py --calibrate|scripts/check_runtime_root.py"
)
# Optional derived-artifact sync check (present only when the subsystem exists).
[ -x "knowledge-map/scripts/check_knowledge_map.sh" ] && \
  DOCTRINES+=("KNOWLEDGE-MAP|the derived Knowledge Map is in sync with its sources|knowledge-map/scripts/check_knowledge_map.sh")
# The pluggable project-specific slot (starts as a no-op stub).
[ -x "scripts/check_doctrines.project.sh" ] && \
  DOCTRINES+=("PROJECT-SPECIFIC|this project's own doctrine checks|scripts/check_doctrines.project.sh")

run_check() {
  case "$id:$mode" in
    SELF-TEST:fast) "$path" --affected ;;
    PROJECT-SPECIFIC:*) "$path" "--$mode" ;;
    *) "$path" ;;
  esac
}

fails=0
began=$SECONDS
printf '=== doctrine enforcement (%s mode, %s checks) ===\n' "$mode" "${#DOCTRINES[@]}"
if [ "$mode" = fast ]; then
  echo '  Deferred to full checkpoint: unchanged instrument self-tests, secret history scan, prose completion.'
fi
for entry in "${DOCTRINES[@]}"; do
  id="${entry%%|*}"; rest="${entry#*|}"; proves="${rest%%|*}"; path="${rest##*|}"
  if [ ! -x "$path" ]; then
    printf '  ?? %-22s (missing/not executable: %s)\n' "$id" "$path"; fails=$((fails+1)); continue
  fi
  started=$SECONDS
  if out="$(run_check 2>&1)"; then
    printf '  ✅ %-22s [%ss]\n' "$id" "$((SECONDS-started))"
    if [ "$id" = SELF-TEST ] || [ "$id" = PROJECT-SPECIFIC ]; then
      [ -z "$out" ] || printf '%s\n' "$out" | sed 's/^/       /'
    fi
  else
    printf '  ❌ %-22s [%ss] %s\n' "$id" "$((SECONDS-started))" "$proves"
    printf '%s\n' "$out" | sed 's/^/       /'
    fails=$((fails+1))
  fi
done

if [ "$fails" -ne 0 ]; then
  printf '=== %d doctrine breach(es) — commit blocked ===\n' "$fails" >&2
  exit 1
fi
printf '=== all doctrines green ===\n'
printf 'doctrine enforcement: %s mode, %ss elapsed\n' "$mode" "$((SECONDS-began))"
exit 0
