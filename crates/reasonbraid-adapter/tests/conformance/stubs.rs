//! Subprocess stubs shared by the real-adapter conformance scenarios AND each
//! adapter's own test file: a POSIX shell script standing in for the provider CLI,
//! written under the build dir, so the tests exercise the REAL subprocess boundary
//! (spawn, JSONL parsing, exit-status verdicts, kill) — only the provider is fake.

use std::path::PathBuf;
use std::sync::OnceLock;

/// EVERY stub, written before ANY scenario can spawn.
///
/// On Linux, `execve` returns `ETXTBSY` ("Text file busy") for a file that is
/// still open for writing ANYWHERE in the system. A `fork` copies the whole
/// descriptor table, so a thread that forks to spawn one stub inherits the
/// open write descriptor of a DIFFERENT stub that another thread happens to be
/// writing, and holds it until its own `exec` completes.
///
/// The superseded version gave each adapter kind its own `OnceLock` and its
/// comment claimed that left "no window at all". That was wrong, and remote CI
/// disproved it: `failed to spawn …/conformance-stubs/codex-14645/codex: Text
/// file busy (os error 26)`, with the write that leaked into the fork being
/// the CLAUDE stub's. One lock per kind serialises each stub against itself
/// and against nothing else.
///
/// One lock for ALL of them closes it. `get_or_init` blocks every other thread
/// until the initializer returns, so no scenario can hold a stub path — and
/// therefore cannot spawn — until every write and chmod has finished. The race
/// is removed rather than retried around. macOS does not enforce `ETXTBSY` at
/// all, which is why this passed locally for the project's whole life.
struct Stubs {
    codex: PathBuf,
    claude: PathBuf,
}

// ⛔ NO CLEANUP GUARD HERE, AND THE REASON IS STRUCTURAL RATHER THAN AN
// OVERSIGHT (`SIGNOFF-REPAIR.11.2.1.3.2.6`). Every other fixture producer in
// this workspace now returns a `reasonbraid_core::fixture::Fixture`, whose
// `Drop` removes the directory when the test passes and keeps it when the test
// fails. A `static` is NEVER DROPPED, so a guard stored in this `OnceLock`
// would never run and would be decoration.
//
// ⭐ And the design is right as it stands: these two stubs are written once per
// test BINARY precisely so that every test in it shares them, which means there
// is no moment at which *this test passed* is even a question about them.
// ⛔ AND THE OBVIOUS RETROFIT IS REFUSED, not merely unchosen: per-test stubs
// would let each hold a guard, and would put concurrent writes back beside
// concurrent spawns — reintroducing the ETXTBSY race documented above, which
// the remote runner has already caught once. Trading a defect a gate has
// caught for 272 KiB of disk is not a repair.
// Decided, with the trigger that would revisit it:
// docs/decisions/2026-09-21_one-fixture-family-keeps-no-cleanup-and-the-reason-is-a-race.md
static STUBS: OnceLock<Stubs> = OnceLock::new();

fn stubs() -> &'static Stubs {
    STUBS.get_or_init(|| {
        // The base follows the PROCESS, not the build (§12). `CARGO_TARGET_TMPDIR`
        // was measured UNSET in this project's runs, so the compile-time fallback
        // this replaces was the live path, baking one checkout's absolute path
        // into the binary (SIGNOFF-REPAIR.11.2.1.2.1).
        let base = reasonbraid_core::repository_root()
            .expect("the tests run inside the repository")
            .join("target");
        // The lock keeps this process's writes apart from every spawn. What
        // keeps this RUN apart from every other is exclusive creation, not the
        // name: a process id separates concurrent binaries, because two live
        // processes cannot share one, but it is REUSED across runs — and
        // `create_dir_all` turns that reuse from a refusal into an adoption of
        // whatever an earlier run left behind (SIGNOFF-REPAIR.11.2.1.1).
        let parent = base.join("conformance-stubs");
        std::fs::create_dir_all(&parent).unwrap();
        let dir = parent.join(uuid::Uuid::now_v7().to_string());
        std::fs::DirBuilder::new()
            .create(&dir)
            .expect("the stub directory is new");
        Stubs {
            codex: write_stub(&dir, "codex", CODEX_SCRIPT),
            claude: write_stub(&dir, "claude", CLAUDE_SCRIPT),
        }
    })
}

fn write_stub(dir: &std::path::Path, file: &str, script: &str) -> PathBuf {
    let path = dir.join(file);
    std::fs::write(&path, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

/// The `codex` provider script.
const CODEX_SCRIPT: &str = r#"#!/bin/sh
# The adapter invokes: <binary> exec --json ... <prompt> — the prompt is the LAST arg.
for last in "$@"; do :; done
case "$last" in
  *stderr-utf8*)
    # `SIGNOFF-REPAIR.10.1.2`: 700 two-byte characters on stderr (1,401 bytes),
    # then a failing exit, so the old 1,024-byte tail cut a character in half.
    echo '{"type":"thread.started","thread_id":"stub_utf8"}'
    i=0; while [ $i -lt 700 ]; do printf '\303\251' >&2; i=$((i+1)); done; printf '\n' >&2
    exit 2
    ;;
  *long-line*)
    # One 3 MiB stdout line with no newline, then a clean exit.
    echo '{"type":"thread.started","thread_id":"stub_long"}'
    head -c 3145728 /dev/zero | tr '\0' 'a'
    exit 0
    ;;
  *stderr-tail*)
    # A 3 MiB stderr line, then the line that says what went wrong, then a failure.
    echo '{"type":"thread.started","thread_id":"stub_tail"}'
    head -c 3145728 /dev/zero | tr '\0' 'a' >&2; printf '\n' >&2
    echo "TAILMARK: the error the operator needs" >&2
    exit 2
    ;;
  *linger*)
    # `SIGNOFF-REPAIR.10.1.3`: report completion, then stay alive a second.
    # The reply carries this process's pid so a test can look it up.
    echo '{"type":"thread.started","thread_id":"stub_linger"}'
    echo '{"type":"item.completed","item":{"type":"agent_message","text":"pid:'"$$"'"}}'
    echo '{"type":"turn.completed","usage":{"input_tokens":1,"output_tokens":1}}'
    sleep 1
    exit 0
    ;;
  guard-abandon:*)
    # Read in this shell, with no helper child. The test owns the writer;
    # closing it gives EOF even when the adapter's cleanup fails.
    endpoint=${last#guard-abandon:}
    exec 3< "$endpoint"
    echo '{"type":"thread.started","thread_id":"stub_guard"}'
    echo '{"type":"item.completed","item":{"type":"agent_message","text":"pid:'"$$"'"}}'
    while IFS= read -r line <&3; do :; done
    echo '{"type":"item.completed","item":{"type":"agent_message","text":"guard:eof"}}'
    exit 0
    ;;
  *stdout-invalid*)
    # A stdout line that is not UTF-8 between real events. It cannot be an
    # event, so it is skipped; the old reader treated it as an I/O error and
    # ended the stream, losing the completion after it.
    echo '{"type":"thread.started","thread_id":"stub_stdout_invalid"}'
    printf '\377\376\n'
    echo '{"type":"item.completed","item":{"type":"agent_message","text":"after the invalid line"}}'
    echo '{"type":"turn.completed","usage":{"input_tokens":1,"output_tokens":1}}'
    exit 0
    ;;
  *stderr-invalid*)
    # A line that is not UTF-8, a pause long enough for the adapter's drain to
    # read it, then one more stderr line written by THIS shell, then a normal
    # completion. A drain that stops at the invalid line drops its reader and
    # CLOSES the pipe, so that later write raises SIGPIPE and kills this
    # process before its completion is printed.
    echo '{"type":"thread.started","thread_id":"stub_invalid"}'
    printf '\377\376\n' >&2
    sleep 1
    printf 'after the invalid line\n' >&2
    echo '{"type":"item.completed","item":{"type":"agent_message","text":"after the stall"}}'
    echo '{"type":"turn.completed","usage":{"input_tokens":1,"output_tokens":1}}'
    exit 0
    ;;
  *argv-probe*)
    # `SIGNOFF-REPAIR.10.1.1`: reply with the argv this stub RECEIVED, joined by
    # `|`, so a test can see where the prompt sits relative to `--`.
    IFS='|'
    echo '{"type":"thread.started","thread_id":"stub_argv"}'
    echo '{"type":"item.completed","item":{"type":"agent_message","text":"'"$*"'"}}'
    echo '{"type":"turn.completed","usage":{"input_tokens":1,"output_tokens":1}}'
    exit 0
    ;;
  *fail*)
    echo '{"type":"thread.started","thread_id":"stub_fail"}'
    echo "boom: simulated provider error" >&2
    exit 2
    ;;
  *lose*)
    echo '{"type":"thread.started","thread_id":"stub_lose"}'
    exit 0
    ;;
  *sleep*)
    echo '{"type":"thread.started","thread_id":"stub_sleep"}'
    # Busy-loop with NO child process: the killed script IS the pipe holder, so
    # start_kill ends the stream immediately (a `sleep` child would inherit the
    # stdout pipe and delay EOF past the test's bound).
    while :; do :; done
    ;;
  *)
    echo '{"type":"thread.started","thread_id":"stub_ok"}'
    echo '{"type":"item.completed","item":{"type":"agent_message","text":"hello '"$last"'"}}'
    echo '{"type":"turn.completed","usage":{"input_tokens":10,"output_tokens":2}}'
    exit 0
    ;;
esac
"#;

/// The `claude` provider script.
const CLAUDE_SCRIPT: &str = r#"#!/bin/sh
# The adapter invokes: <binary> -p ... -- <prompt> — the prompt is the LAST arg.
for last in "$@"; do :; done
case "$last" in
  *long-line*)
    # `PHASE-8.6.7.4`: the Claude mirror of the codex control: one 3 MiB stdout
    # line with no newline after the init event, then a clean exit.
    echo '{"type":"system","subtype":"init","session_id":"stub_long","model":"stub"}'
    head -c 3145728 /dev/zero | tr '\0' 'a'
    exit 0
    ;;
  *linger*)
    # `SIGNOFF-REPAIR.10.1.3`: the Claude mirror: a result, then a second alive.
    echo '{"type":"system","subtype":"init","session_id":"stub_linger","model":"stub"}'
    echo '{"type":"assistant","session_id":"stub_linger","message":{"content":[{"type":"text","text":"pid:'"$$"'"}]}}'
    echo '{"type":"result","subtype":"success","is_error":false,"result":"ok","session_id":"stub_linger","usage":{"input_tokens":1,"output_tokens":1}}'
    sleep 1
    exit 0
    ;;
  guard-abandon:*)
    endpoint=${last#guard-abandon:}
    exec 3< "$endpoint"
    echo '{"type":"system","subtype":"init","session_id":"stub_guard","model":"stub"}'
    echo '{"type":"assistant","session_id":"stub_guard","message":{"content":[{"type":"text","text":"pid:'"$$"'"}]}}'
    while IFS= read -r line <&3; do :; done
    echo '{"type":"assistant","session_id":"stub_guard","message":{"content":[{"type":"text","text":"guard:eof"}]}}'
    exit 0
    ;;
  *stderr-utf8*)
    # `SIGNOFF-REPAIR.10.1.2`: the Claude mirror of the codex branch.
    echo '{"type":"system","subtype":"init","session_id":"stub_utf8","model":"stub"}'
    i=0; while [ $i -lt 700 ]; do printf '\303\251' >&2; i=$((i+1)); done; printf '\n' >&2
    exit 2
    ;;
  *argv-probe*)
    # `SIGNOFF-REPAIR.10.1.1`: reply with the argv this stub RECEIVED, joined by `|`.
    IFS='|'
    echo '{"type":"system","subtype":"init","session_id":"stub_argv","model":"stub"}'
    echo '{"type":"assistant","session_id":"stub_argv","message":{"content":[{"type":"text","text":"'"$*"'"}]}}'
    echo '{"type":"result","subtype":"success","is_error":false,"result":"argv","session_id":"stub_argv","usage":{"input_tokens":1,"output_tokens":1}}'
    exit 0
    ;;
  *fail*)
    echo '{"type":"system","subtype":"init","session_id":"stub_fail","model":"stub"}'
    echo "boom: simulated provider error" >&2
    exit 2
    ;;
  *typed-refusal*)
    echo '{"type":"system","subtype":"init","session_id":"stub_refusal","model":"stub"}'
    case "$*" in
      *typed-refusal-metered*)
        echo '{"type":"result","subtype":"error_during_execution","is_error":true,"stop_reason":"refusal","result":"private diagnostic","session_id":"stub_refusal","usage":{"input_tokens":7,"cache_read_input_tokens":2,"cache_creation_input_tokens":1,"output_tokens":0},"total_cost_usd":0.01}'
        exit 1
        ;;
      *typed-refusal-zeroed*)
        echo '{"type":"result","subtype":"error_during_execution","is_error":true,"stop_reason":"refusal","session_id":"stub_refusal","usage":{"input_tokens":0,"output_tokens":0},"total_cost_usd":0}'
        exit 1
        ;;
      *typed-refusal-budget-partial*)
        echo '{"type":"result","subtype":"error_max_budget_usd","is_error":true,"stop_reason":"refusal","session_id":"stub_refusal","usage":{"input_tokens":7,"output_tokens":1}}'
        exit 1
        ;;
    esac
    echo '{"type":"result","subtype":"success","is_error":false,"stop_reason":"refusal","result":"private diagnostic","session_id":"stub_refusal"}'
    exit 0
    ;;
  test-budget-stop\ *)
    echo '{"type":"system","subtype":"init","session_id":"stub_budget","model":"stub"}'
    printf '{"type":"result","subtype":"error_max_budget_usd","is_error":true,"stop_reason":"end_turn","session_id":"stub_budget","total_cost_usd":0.001,"usage":{"input_tokens":0,"output_tokens":0},"modelUsage":%s}\n' "${last#test-budget-stop }"
    exit 1
    ;;
  test-api-error\ *)
    echo '{"type":"system","subtype":"init","session_id":"stub_api_error","model":"stub"}'
    printf '%s\n' "${last#test-api-error }"
    exit 1
    ;;
  *ordinary-completion*)
    echo '{"type":"system","subtype":"init","session_id":"stub_completion","model":"stub"}'
    echo '{"type":"result","subtype":"success","is_error":false,"stop_reason":"end_turn","result":"The response mentions refusal.","session_id":"stub_completion"}'
    exit 0
    ;;
  *refuse*)
    echo '{"type":"system","subtype":"init","session_id":"stub_refuse","model":"stub"}'
    echo '{"type":"result","subtype":"error_during_execution","is_error":true,"result":"simulated provider refusal","session_id":"stub_refuse"}'
    exit 1
    ;;
  *lose*)
    echo '{"type":"system","subtype":"init","session_id":"stub_lose","model":"stub"}'
    exit 0
    ;;
  *sleep*)
    echo '{"type":"system","subtype":"init","session_id":"stub_sleep","model":"stub"}'
    # Busy-loop with NO child process: the killed script IS the pipe holder, so
    # start_kill ends the stream immediately (a `sleep` child would inherit the
    # stdout pipe and delay EOF past the test's bound).
    while :; do :; done
    ;;
  *)
    echo '{"type":"system","subtype":"init","session_id":"stub_ok","model":"stub"}'
    echo '{"type":"assistant","session_id":"stub_ok","message":{"content":[{"type":"thinking","thinking":"internal reasoning is not the reply"},{"type":"text","text":"hello '"$last"'"},{"type":"text","text":"world"}]}}'
    echo '{"type":"result","subtype":"success","is_error":false,"result":"hello '"$last"' world","session_id":"stub_ok","usage":{"input_tokens":10,"output_tokens":3,"cache_read_input_tokens":0,"cache_creation_input_tokens":0},"total_cost_usd":0.001234,"duration_ms":42,"num_turns":1}'
    exit 0
    ;;
esac
"#;

/// The `codex` stub: branches on the prompt (the LAST argument).
pub fn codex_binary(_name: &str) -> PathBuf {
    stubs().codex.clone()
}

/// The `claude` stub: branches on the prompt (the LAST argument).
pub fn claude_binary(_name: &str) -> PathBuf {
    stubs().claude.clone()
}
