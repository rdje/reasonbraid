---
answers:
  - Can retirement overtake a close made with another tenant's surviving grant?
  - Why does the early HTTP retirement gate not fence a queued close?
  - How is the closing-principal retirement baseline replayed?
---
# Close can commit after its foreign principal is retired

- Date: 2026-10-06
- Work unit: REASONBRAID-REPAIR-0733
- Owner: `PEER-COLLAB.4.3.2.2.2.3.18.1`
- Status: historical qualified defect at the named base; repaired by R0734/`.18.2`.
- Base: `8d887e2d46bb25b2e869297d423638b7018f26b0` (DOC0280, unchanged R0732 production).
- Requirements: ROADMAP8/10.5/10.7, ADR015, the book's retirement and complete-transition contracts.

## Actual result

The trusted public Rust `reasonbraid_server::create_grant` service issues a
finite A ThreadInvite grant for a real enrolled B role, under A's actual human
issuer and active boundary. The B role opens A's real thread through HTTP. A's
own role joins and supplies the eligible local panel. This qualifies trusted
grant issuance followed by development HTTP use; it establishes no untrusted
HTTP issuance or live deployment behavior.

Five temporary controls run against unchanged production:

| Control | Actual result | Required behavior |
| --- | --- | --- |
| Live foreign initiator | Close200, one real A panel | Passes |
| Minimum2 with one eligible joiner | Close409, open call/no panel | Passes |
| B retirement before a fresh request | Close403, open call/no new admission | Passes |
| Close passed middleware, then waits at A's guard; B retires before release | Close200, closed call/one A panel | Recheck retirement and refuse403 |
| Earlier close waits at panel INSERT; B retirement starts | Retirement200 while held; release closes200 with one A panel | Retain B's principal guard through close commit |

The queued close backend22276 waits on canonical A holder22204, with actual
`tenant_authority_guards ... FOR NO KEY UPDATE` and explicit blocker membership.
B's public retirement completes before that holder releases. The earlier
close backend22088 waits on panel holder22016 at the actual
`INSERT INTO recruitment_panels`; B's retirement finishes while it is held,
and PostgreSQL reports no B writer waiting behind the close. Every holder,
request and trigger cleanup is consumed before desired assertions.

Both negatives return200 and store one real A panel after B is retired. A's
selected grant stays active and A's epoch stays unchanged. B's own grant is
revoked, its epoch advances once, and its administrative record couples allowed
TenantAdmin admission with an applied role-retire effect. Each successful
close commits two admissions: an allowed invitation naming the exact A grant
and boundary, and a denied owner check. Together with the opening invitation,
the B actor has three A records. Minimum refusal preserves the same two close
admissions; fresh retirement refusal adds none.

Corrected attempt2 consumes101:186 passes, exactly two desired failures,
zero ignored/filtered tests or compiler warnings,140.51s runtime after36.33s
build. All183 existing controls and the three new positives pass. This is a
qualified negative baseline; production is not repaired by this commit.

## Root cause and relevant history

`crates/reasonbraid-server/src/api/recruitment_transitions.rs::close_call_core`
collects the call tenant and required local joiner execution scopes. It omits
the closing principal's identity/retirement tenant. `admit_close` evaluates
ThreadInvite and TenantAdmin on its borrowed connection, but
`authority::authorize_in_tx` does not impose global role liveness. The early
HTTP middleware reads retirement before the later guard wait and cannot fence
retirement after that read. B's retirement writer takes B's exclusive guard;
an A close that holds no B guard does not order it.

The relevant introductions were reviewed through scoped Git diffs:
PHASE3-0015 `1c2ee80071c73e3b885b280a48487cffc2dfe1b9` introduced close by named
actor or owner. R0560 `e9e9c5394a1eaa43db0ad8baf96057056466b6b4` added the
initiator's fresh invitation check. R0674
`bcc62abd4fe92bdd1f2a3dc920866c99b02ded8f` introduced retirement and its
tenant-bound grant/certificate revocations; R0676
`8be2586937759d3be620671a4c7dcbba36d0155f` added the early HTTP gate. R0724
`8f4d4c8cfa8343f36f14ec16bde4b3582431aeb4` retained complete call/candidate
coordination but did not add the closing-principal scope. This baseline
demonstrates that separate omission; it does not undo the earlier fixes.

Two relevant book defects are corrected with the baseline: retirement revokes
subject grants in the retiring tenant, rather than all tenants, and the open
ordering table now names R0732's global actor lock before its tenant lock.
The existing foreign-open baseline already qualified the surviving A grant.

## Capture, durability and repair

Master: `target/peer_recruitment_close_role_proof.json`. Attempt2 freezes338
declared compiler inputs and preserves eight historical producers. This is a
scoped bank, not a complete transitive-core claim. Whole progress snapshots are
pinned before reading; complete final captures and all338/eight identity checks
precede detailed outcome interpretation:

| Full capture | Bytes | SHA-256 |
| --- | --- | --- |
| `target/peer_recruitment_close_role_command_2_saved.log` | 84292 | `5fc502a2581f3aa910089afe71f54851516cb1d85cab3e029c2055b372e9ee3a` |
| `target/peer_recruitment_close_role_pg_2_saved.log` | 84553 | `d250085c7c782b0639140b1a6593d2b36bc984f07c96299fab79e14a08f3f89f` |
| `target/peer_recruitment_close_role_receipt_2_saved.json` | 348 | `c19c185cb4c04533f7e19e3021f31c268467c31a9ffc0f9e9162efe03d752b2a` |

Runner90794/PG90810/Cargo90826/test97643, their observed native children and
process groups are absent;59894 refuses61 and no postmaster.pid remains.
Stopped workspace `target/pg-tests/run-v7wuww4r` is retained. The corrected
compiler PID was not individually observed; no invented PID is published.
Observed Cargo group absence and the stopped supervision receipt supply that
boundary. Absence: `target/peer_recruitment_close_role_absence_2.json`.

Attempt1 also consumes101/186pass/two desired failures,134.71s runtime after
15m25s build, with one fixture warning: its captured blocker field was only
Debug-printed. Its full84815B command/85076B outer/348B receipt and both whole
fixture files are preserved before correction. Runner27500/PG28214/Cargo28629/
compiler29164/test12950 and observed groups are absent;58282 refuses61 and no
postmaster.pid remains. `target/pg-tests/run-3vohcg21` stays protected. Explicit
blocker assertions remove the warning for attempt2; no suppression is added.
Native compiler observations establish no whole-delay cause; existing P2 `.16`
retains diagnosis ownership.

The generated producer diff is now untracked. Recover its original five
cases from authored R0734 source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_close_retirement_recipe.py target/FRESH-close-retirement/retirement.patch
```

Three guarded changes restore the original introduction/reason and remove the
later scope-refusal helper. All five cases and their explicit blocker assertions
remain. Cold generation with the archive absent reproduces raw 20,855-byte/
published 20,854-byte diffs against DOC0280; the published SHA-256 is
`883c71a063a43023d9ad618ca0fb53c2a3cbf5be017a8be0cdca5958944f9e51`.
The original one blank context space is removed. Six standalone Git operations
check complete source populations and bytes, including module deletion/recreation.
The ignored receipt records source revisions, full fingerprints and native
mechanics. No patch blob or production mutation is used. This new source-only
result does not repeat Rust/PostgreSQL qualification; a fresh native replay
needs separately owned historical build/schema provisioning.

At original R0733 completion, reverse restored all337 inputs byte-exact and
removed the temporary module after full raw capture and native absence proof.
The earlier eight producers kept their own historical qualifications. Current
source-only retrieval instructions are in
`docs/tasks/artifacts/peer-collab/README.md`.

Immediate P1 `.18.2` owns minimal principal identity/retirement routing,
strongest sorted complete guards before domain locks, a fresh post-wait
retirement check, and retained coordination through commit. Preserve legitimate
two-admission closes and minimum refusals, hidden/closed responses, scope
bounds, atomic panel/status rollback and canonical commit uncertainty. Promote
matched ordinary controls, run adjacent PG, strict server lint/library/fmt,
and synchronize the book and durable records. No authority widening or
automatic retry. Standing categories and G6/G7/G8 do not advance.

Focused fmt/book/pages/check/links/paths/diff/runway checks consume0. All16
standing raw rows remain exact. Per-leaf doctrine hooks and clean native handoff
precede repair activation.

## Qualified repair follow-up

R0734/`.18.2` retains principal coordination and freshly checks retirement;
all five matched ordinary controls and additional scope-refusal scenario pass.
Profiles188 plus86 fresh adjacent PG total274, strict lint0/library293 with four
unchanged default ignores; full raw/frozen339/nine/native teardown qualified.
The historical negative and its producer stay unchanged. Current facts:
`docs/decisions/2026-10-06_close-retains-its-principals-retirement-coordination.md`.
