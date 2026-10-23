#!/usr/bin/env bash
# HANDOFF BACKGROUND-JOB CENSUS — maintainer standing rule (2026-08-30, ported by REASONBRAID-MAINTENANCE.2.5).
#
#   "at a handoff point, that is whenever I am ready to /exit, ensure there is
#    no background job running."
#
# WHY THIS EXISTS. In the originating project a task tree was opened on a checkout that the
# resume pointer said was clean and that was in fact being REWRITTEN under it: a chain script
# from a session that no longer existed had been running for 1 h 24 m, overwriting three
# TRACKED artifacts of an already-closed leaf at a different configuration, with its log gone
# with the session. A background job outlives the session that spawned it, and its output
# paths are tracked files.
#
# ⛔ HOW IT DETECTS — PATTERN-FREE, and that is the whole point.
# The first cut matched COMMAND LINES against a list of project tokens, and the maintainer
# refuted it in one question: `caffeinate -i -t 300`, spawned by this session with its cwd
# inside the repo, was invisible to it because "caffeinate" was not on the list. A census
# built from a list of things you thought of cannot see the thing you did not.
#
# So detection is now a property, not a vocabulary — ONE `lsof` call over this uid:
#   * OPEN HANDLE under the repo (any fd, including `txt`, the executing image) -> PROJECT WORK
#   * command line naming this checkout                                          -> PROJECT WORK
#   * cwd under the repo but ZERO handles and no project token                   -> ADVISORY
# ⭐ The cwd/handle split is the discriminator that stops it crying wolf, and it is principled
# rather than an allowlist: **cwd is INHERITED**, so every shell and helper this session spawns
# has one, while a process actually doing project work holds a FILE. Measured: `caffeinate`
# reports `fd=cwd` under the repo and zero handles.
#
# ⛔ SCOPE — a HANDOFF check, deliberately NOT a doctrine and NOT wired into .githooks/pre-commit.
# A commit may legitimately land while a job runs (commit completed work FIRST, then wait for the
# job). A commit-blocking form would punish exactly that behaviour.
#
# HONEST LIMIT, stated so a green verdict is not over-read. The HANDLE arm reads this uid's open
# files (`lsof -u`), so another user's job holding a repo file is not seen by it; the COMMAND-LINE
# arm reads every uid's processes (`ps -A`), so another user's job IS seen when its command line
# names this checkout. A process that has finished its writes and closed every handle, with a
# command line naming no repo path and a cwd outside, is invisible to both arms.
#
# ⛔ EXCLUSIONS (SIGNOFF-REPAIR.11.2.11). Only the caller's own ancestry, and any process running
# this script by name, because that ancestry walk can truncate when an intermediate shell exits and
# the wrapper that ran this check names it. A harness or editor wrapper is NOT excluded by name: the
# ported version dropped every command line containing `.claude/shell-snapshots`, `/.codex/` or
# `/.cursor/` BEFORE the handle test, and every shell this project's harness starts contains the
# first, so it printed `handoff: OK` while a background job of the session held repository files.
#
# Usage:  bash scripts/check_no_background_jobs.sh [--all | --self-test]
#   --all        also list ADVISORY rows (inherited-cwd session infrastructure); never changes the exit code
#   --self-test  classify probes this script starts itself, over their own lsof/ps rows (not the whole uid,
#                which costs ~6 s): three holding a repo file under harness-, Codex- and Cursor-shaped
#                command lines must be BLOCKING, one running this script by name must be excluded, and an
#                idle one with only an inherited cwd must be ADVISORY
# A clean result requires successful ps/lsof reads, the checker's own process row,
# and a known read-only repository descriptor in the handle census. Denied, empty
# or unusable observations are UNVERIFIED, never proof that work has finished.
# Exit:   0 = no project work running · 1 = project work still running · 2 = usage error
#         3 = UNVERIFIED: process or open-file inspection is unavailable/unusable

set -uo pipefail

SHOW_ALL=""; SELF_TEST=""
case "${1:-}" in
  -h|--help)
    awk 'NR == 1 {next} /^#/ {sub(/^# ?/, ""); print; next}
         /^[[:space:]]*$/ {print; next} {exit}' "${BASH_SOURCE[0]}"
    exit 0 ;;
  --all) SHOW_ALL=1 ;;
  --self-test) SELF_TEST=1 ;;
  "") : ;;
  *) printf 'usage: bash scripts/check_no_background_jobs.sh [--all | --self-test]\n' >&2; exit 2 ;;
esac

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)" || exit 2

# The caller's own ancestry: this script, the shell that ran it, the harness above that.
# ⚠️ This walk CAN TRUNCATE if an intermediate shell has already exited and the caller is
# reparented (observed once, not reliably reproducible) — hence the by-name arm further down.
ancestry() {
  local p="${1:-$$}" guard=0
  while [ -n "$p" ] && [ "$p" -gt 1 ] 2>/dev/null && [ "$guard" -lt 64 ]; do
    printf '%s\n' "$p"
    p="$(ps -o ppid= -p "$p" 2>/dev/null | tr -d '[:space:]')"
    guard=$((guard + 1))
  done
}
EXCLUDE=" $(ancestry "$$" | tr '\n' ' ') "

# ONE lsof call, pattern-free: which pids hold a repo FILE, and which merely inherited a repo cwd.
# The selector is the caller's: the whole uid for the check, the probes' own pids for --self-test.
repo_handles() {
  lsof "$@" -Fpfn 2>/dev/null | awk -v R="$REPO_ROOT/" -v RE="$REPO_ROOT" \
    -v SELF="$$" -v PROBE="$REPO_ROOT/scripts/check_no_background_jobs.sh" '
  /^p/ { pid = substr($0, 2); next }
  /^f/ { fd  = substr($0, 2); next }
  /^n/ { n = substr($0, 2)
         if (pid == SELF && fd == "9" && n == PROBE) visible = 1
         if (index(n, R) == 1 || n == RE) { if (fd == "cwd") c[pid] = 1; else h[pid]++ } }
  END  { for (p in c) printf "%s cwd %d\n", p, h[p] + 0
         for (p in h) if (!(p in c)) printf "%s hnd %d\n", p, h[p]
         if (visible) printf "%s probe 1\n", SELF
       }'
}

unverified() {
  printf 'handoff: UNVERIFIED — %s; successful process and open-file inspection is required.\n' "$1" >&2
  return 3
}

# Open fd9 after starting the self-test children, so the idle probe does not
# inherit it. Include ourselves even in that probe-only census.
observe() {
  local -a handle_args=(-u "$(id -u)") process_args=(-Ao pid=,etime=,command=)
  local census_rc
  if [ -n "${1:-}" ]; then
    handle_args=(-p "$1,$$")
    process_args=(-o pid=,etime=,command= -p "$1,$$")
  fi
  if ! exec 9<"$REPO_ROOT/scripts/check_no_background_jobs.sh"; then
    unverified 'cannot open the read-only repository visibility probe'
    return 3
  fi
  if LSOF="$(repo_handles "${handle_args[@]}")"; then :; else
    census_rc=$?
    exec 9<&-
    unverified "open-file census failed (status $census_rc)"
    return 3
  fi
  if SNAP="$(ps "${process_args[@]}" 2>/dev/null)"; then :; else
    census_rc=$?
    exec 9<&-
    unverified "process census failed (status $census_rc)"
    return 3
  fi
  exec 9<&-
  # Consume complete streams: early-exit consumers can turn printf's SIGPIPE
  # into a false refusal under pipefail when the census is large.
  if ! printf '%s\n' "$LSOF" | awk -v P="$$" '
      $1 == P && $2 == "probe" && $3 == 1 {seen=1} END {exit !seen}'; then
    unverified 'open-file census did not observe the known repository descriptor'
    return 3
  fi
  if ! printf '%s\n' "$SNAP" | awk -v P="$$" '
      NF && ($1 !~ /^[0-9]+$/ || NF < 3) {bad=1}
      $1 == P {seen=1} END {exit bad || !seen}'; then
    unverified 'process census is malformed or did not observe the checker'
    return 3
  fi
  return 0
}

cwd_in_repo()  { printf '%s\n' "$LSOF" | grep -q "^$1 cwd "; }
handles_of()   { printf '%s\n' "$LSOF" | awk -v p="$1" '$1==p {print $3; exit}'; }

# Sort every row of SNAP (pid, etime, command) into BLOCKING and ADVISORY, reading LSOF.
classify() {
BLOCKING=""; ADVISORY=""
while IFS= read -r line; do
  line="${line#"${line%%[![:space:]]*}"}"     # ps PADS its pid column; without this trim the pid
  [ -n "$line" ] || continue                  # below is EMPTY and the exclusion silently never fires
  pid="${line%% *}"
  case "$pid" in ''|*[!0-9]*) continue ;; esac
  case "$EXCLUDE" in *" $pid "*) continue ;; esac
  cmd="${line#* }"; cmd="${cmd#* }"
  case "$cmd" in
    *check_no_background_jobs.sh*) continue ;;
  esac

  h="$(handles_of "$pid")"; h="${h:-0}"
  incwd=0; cwd_in_repo "$pid" && incwd=1
  names_repo=0; case "$cmd" in *"$REPO_ROOT"*) names_repo=1 ;; esac

  if [ "$h" -gt 0 ] || [ "$names_repo" = 1 ]; then
    BLOCKING="${BLOCKING}${line}"$'\n'
  elif [ "$incwd" = 1 ]; then
    ADVISORY="${ADVISORY}[inherited cwd, 0 repo handles] ${line}"$'\n'
  fi
done < <(printf '%s\n' "$SNAP")

BLOCKING="$(printf '%s' "$BLOCKING" | sed '/^$/d')"
ADVISORY="$(printf '%s' "$ADVISORY" | sed '/^$/d')"
}

# SIGNOFF-REPAIR.11.2.11: the exclusion that let three kinds of repo-holding process through, held
# from both sides over real processes. The fixture lives under target/, on the repository volume.
if [ -n "$SELF_TEST" ]; then
  dir="$REPO_ROOT/target/handoff-self-test/run-$$"
  mkdir -p "$dir" || exit 2
  holder='exec 3>>"$1"; sleep 30 3>&-; true'
  # Relative names, so no probe's command line names the checkout: the HANDLE is what must be seen.
  (cd "$dir" && exec bash -c "$holder" /probe/.claude/shell-snapshots/held claude) 2>/dev/null & p_claude=$!
  (cd "$dir" && exec bash -c "$holder" /Users/probe/.codex/held codex) 2>/dev/null & p_codex=$!
  (cd "$dir" && exec bash -c "$holder" /Users/probe/.cursor/held cursor) 2>/dev/null & p_cursor=$!
  (cd "$dir" && exec bash -c "$holder" /probe/check_no_background_jobs.sh self) 2>/dev/null & p_self=$!
  (cd "$dir" && exec bash -c 'sleep 30; true' /probe/idle) 2>/dev/null & p_idle=$!
  pids="$p_claude,$p_codex,$p_cursor,$p_self,$p_idle"
  for _ in $(seq 1 50); do
    [ -e "$dir/claude" ] && [ -e "$dir/codex" ] && [ -e "$dir/cursor" ] && [ -e "$dir/self" ] && break
    sleep 0.1
  done
  census_rc=0
  observe "$pids" || census_rc=$?
  failures=""
  # A BLOCKING row starts with its pid; an ADVISORY row carries a five-word tag before it.
  listed() { printf '%s\n' "$1" | awk -v p="$2" '$1==p || $6==p {found=1} END {exit !found}'; }
  if [ "$census_rc" -eq 0 ]; then
    classify
    for probe in "claude:$p_claude" "codex:$p_codex" "cursor:$p_cursor"; do
      listed "$BLOCKING" "${probe#*:}" || failures="$failures a repo-holding ${probe%%:*}-shaped process was not BLOCKING;"
    done
    listed "$BLOCKING" "$p_self" && failures="$failures a process running this script was not excluded;"
    listed "$BLOCKING" "$p_idle" && failures="$failures an idle inherited-cwd process was BLOCKING;"
    listed "$ADVISORY" "$p_idle" || failures="$failures an idle inherited-cwd process was not ADVISORY;"
  fi
  for p in $p_claude $p_codex $p_cursor $p_self $p_idle; do pkill -P "$p" 2>/dev/null; kill "$p" 2>/dev/null; done
  wait 2>/dev/null
  rm -rf "$dir"
  [ "$census_rc" -eq 0 ] || exit "$census_rc"
  if [ -n "$failures" ]; then
    printf 'check_no_background_jobs --self-test FAILED:%s\n' "$failures" >&2
    exit 1
  fi
  echo "check_no_background_jobs: self-test OK (repo-holding processes under harness-, Codex- and Cursor-shaped command lines are BLOCKING; one running this script is excluded; an idle inherited cwd is ADVISORY)"
  exit 0
fi

observe || exit $?
classify

if [ -n "$BLOCKING" ]; then
  printf 'handoff: %s project-owned process(es) STILL RUNNING — not handoff-ready:\n\n' \
    "$(printf '%s\n' "$BLOCKING" | wc -l | tr -d ' ')"
  printf '%s\n' "$BLOCKING" | sed 's/^/  /'
  printf '\nKill them AND THEIR CHILDREN — a parent'"'"'s death does not propagate (measured: killing\n'
  printf 'a driver left two of its children running) — then re-run this until it is empty.\n'
  exit 1
fi

printf 'handoff: OK — no project-owned background job is running (repo %s)\n' "$REPO_ROOT"
if [ -n "$ADVISORY" ]; then
  n="$(printf '%s\n' "$ADVISORY" | wc -l | tr -d ' ')"
  if [ -n "$SHOW_ALL" ]; then
    printf '  advisory: %s session process(es) hold an inherited cwd but no repo handle:\n' "$n"
    printf '%s\n' "$ADVISORY" | sed 's/^/    /'
  else
    printf '  (advisory: %s session process(es) with an inherited repo cwd and 0 repo handles; --all to list)\n' "$n"
  fi
fi
exit 0
