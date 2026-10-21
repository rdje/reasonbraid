---
answers:
  - Why can a read-only diagnostic leave the repository unready for handoff?
  - How was the idle computer-use runtime closed without weakening the census?
---
# Read-only diagnostics still need runtime closure

- **Type:** qualified continuity maintenance
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.24
- **Work unit:** REASONBRAID-DOC-0283
- **Date:** 2026-10-21
- **Clean original:** a5d8449c7091a9ee4978ba696c8e6fcbbdd13ccd
- **Custody:** target/peer_cua_handoff_2026-10-21/

## Observed refusal

R0749's code and documentation were committed, its message brief empty and
untracked, and every required test process consumed. The unchanged native
`bash scripts/check_no_background_jobs.sh` still consumed exit 1: four owned
computer-use kernel/trusted-worker processes retained this repository in their
command lines. They came from an earlier read-only UI inventory and had been
alive for over two hours. An idle persistent diagnostic runtime is still a live
owned runtime; completion of the query does not terminate it.

The failed census is preserved verbatim. Independent native PID/parent/command
readback identifies the four actual owned wrappers/workers, with no additional
descendant. Their identities are historical evidence, not a reusable kill list.
No project checker, Rust source or script was changed.

## Qualified lifecycle repair

The tool's documented `cua_repl.js_reset` lifecycle call returned
`js kernel reset`. The next native readback finds all four observed IDs absent
and no replacement repository-bound CUA runtime. The unchanged native handoff
census then consumes exit 0 and prints `handoff: OK`; its seven inherited-cwd,
zero-handle session advisories do not change that verdict.

Only the diagnostic runtime reset was requested; no app/tab-close command or
blanket process signal was sent. All 501 explicit R0749 source inputs, 15
historical producers, its complete outer/ten command-log hashes and the
permanent 5279-byte status section remain exact. R0749's Rust qualification is
reused; this maintenance operation establishes no new Rust or product result.

## Handoff procedure

After using a persistent diagnostic tool, consume its active work and close its
owned runtime through that tool's documented lifecycle. Then run the repository
census with native process visibility:

```bash
bash scripts/check_no_background_jobs.sh
```

If it lists a helper, establish ownership from actual identity and ancestry,
use the owning tool's lifecycle, and repeat the census. Preserve any refusal
before repair; keep the census strict rather than adding a harness-name
exception. The reset API above is the measured repair for this session's CUA
runtime, not a new project build dependency.

Re-derivation compares the four actual native identities with the census's four
rows and their subsequent absence. Falsification is the same unchanged check's
actual refusal before reset and success afterward. This record, the standing
checker and the owner's documented lifecycle preserve the procedure; local
raw captures remain historical evidence.
