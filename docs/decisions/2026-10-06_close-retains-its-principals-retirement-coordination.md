---
answers:
  - How does recruitment close coordinate with retirement of a foreign caller?
  - Which guards survive a close scope-limit refusal?
  - Does retirement refusal add recruitment close admissions?
---
# Close retains its principal's retirement coordination

- Date: 2026-10-06
- Work unit: REASONBRAID-REPAIR-0734
- Owner: `PEER-COLLAB.4.3.2.2.2.3.18.2`
- Status: qualified implementation; all focused native checks and teardown consumed.
- Base: `103c171a03c13b9ac93c59716da971aecfa13d56` (qualified R0733 negative).
- Requirements: ROADMAP8/10.5/10.7, ADR015, complete transition and principal-liveness contracts.

## Root cause and repair

The R0733 baseline qualifies a real B role using a trusted public A
ThreadInvite grant to close A's call with a separate eligible A joiner.
The earlier and queued closes both commit after public B retirement. A's
surviving grant remains active; the early HTTP retirement read does not
coordinate the later guarded close. The complete candidate scope set omitted
the caller's identity and retirement scopes.

The existing open principal ID routing is extracted into the private
`api::recruitment_principal` module, preserving its two minimal ID queries.
Both open and close reuse it. Close unions the target, principal enrollment
and retirement scopes with required candidate scopes before acquiring the
canonical strongest sorted guards. The target remains Exclusive; additional
principal scopes are Shared. They remain held through commit.

After the guard wait and existing closed-call check, close re-reads principal
routing. Changed enrollment or an uncovered current scope returns the binding
conflict. A freshly retired role returns the existing retired-principal403
before either close admission. Legitimate live and minimum-refusal requests
retain their two existing admissions. No authority, schema or SDK contract is
widened, and no lock upgrade or automatic retry is added.

If the full scope set exceeds eight, the bounded refusal context retains the
target and principal scopes. It performs the ordinary close admission checks
and refuses the authorized overflow without evaluating foreign candidates or
writing a panel. The principal also counts toward the fresh scope bound.
Atomic panel/status rollback and canonical unconfirmed-commit errors retain
their existing owner and behavior.

## Actual qualification and durability

Five controls from the immutable R0733 producer are ordinary profiles tests.
Live close200 and minimum409 retain two close admissions; fresh-retired and
queued writer-first requests refuse403 without new close admissions or a panel.
The earlier close commits200 while its real public B retirement writer waits
at the principal guard: writer25632 is blocked by close25646. The scope-refusal
scenario closes400/open/no panel/two admissions, with retirement writer34776
waiting on the same guard behind close34515. Both controls assert the actual
`tenant_authority_guards` query and blocker membership, then consume all holds,
requests and trigger cleanup. A fixture INSERT wait alone cannot satisfy them.
A's grant/epoch stay unchanged; B retirement revokes B's grants, advances B's
epoch once and couples allowed admission with the applied effect.

The complete public PG runner consumes0: profiles188, cards12, federation6,
mcp_write7, retirement8, authority22, authority_transaction16,
authority_issuance14 and rls1,274 total. All nine suites have zero failures,
ignores, filters or compiler warnings. Profiles runtime181.94s. Strict
all-target server Clippy with `-D warnings` consumes0; library293 pass/four
unchanged default ignores,45.50s runtime; fmt check0. The four library ignores
are three manual schema publishers and one environment-driven Git probe.

Frozen attempt1 declares339 compiler inputs and nine immutable historical
producers. The scoped bank does not claim complete transitive-core coverage.
Whole progress snapshots and complete final logs are pinned after all339/nine
identity checks and before detailed interpretation. Master:
`target/peer_recruitment_close_role_repair_proof.json`.

| Complete capture | Bytes | SHA-256 |
| --- | --- | --- |
| `target/peer_recruitment_close_role_repair_pg_1_saved.log` | 98222 | `d399242e46599d231a54c3fe643bd179311e966a8089717f0d4fca344b207a9b` |
| `target/peer_recruitment_close_role_repair_profiles_1_saved.log` | 85689 | `9e30c7c2d05df9ee50aa3e1ee7d0c14ab23668d85790f901e724ba9d1aaa32f4` |
| `target/peer_recruitment_close_role_repair_library_2_saved.log` | 24557 | `53add6fb361576c58ce47bec7a486120134c07af156156e0129dd35b60942d4b` |
| `target/peer_recruitment_close_role_repair_clippy_2_saved.log` | 237 | `3023be2a772d7f7aa51b9e1a3e9bb3b505f6a28b749b0ef8bc4788ab3a851fd1` |

The complete outer log contains all nine command outputs. Profiles also have
an individual complete capture before successful runner cleanup removes the
cluster/receipt. Initial and progress receipts remain preserved; no nonexistent
final stopped receipt is claimed. Actual profiles test52411/compiler92218 were
observed; intermediate unobserved compiler/test PIDs are not individually
claimed. All observed PIDs/groups are absent, cluster/postmaster PID are absent,
61525 refuses61 and the native handoff check consumes0. The first absence
selector self-matched its parent shell's literal project path; first raw is
retained and the corrected inspector-ancestry exclusion independently gives
zero actual project jobs (`target/peer_recruitment_close_role_repair_absence_2.json`).

The ordinary source and this record make the repair reproducible. The immutable
R0733 negative producer remains20854B/SHA
`883c71a063a43023d9ad618ca0fb53c2a3cbf5be017a8be0cdca5958944f9e51`,
with its original named base and whole-file replay identities. Its guide now
scopes temporary-module removal to that baseline completion and distinguishes
the current retained ordinary module. Every one of the nine producers is exact.

## Preserved failed attempts and diagnostic limits

The first library run consumes101:274 pass/19 failures/four unchanged ignores.
All19 failures are OS1 PermissionDenied on loopback server binds under the
default sandbox. Its complete32396B raw is pinned before interpretation; the
identical explicitly native command passes293 without source edits or skips.

The first strict attempt is deliberately interrupted after complete capture and
fresh identification of its five-member owned group59031. Session1220 consumes
130 and the whole group is absent before the identical native retry8588, which
consumes0. No lint verdict is claimed for the interrupted run. Its first
permission mode was not retained, so no causal sandbox comparison is qualified.

A read-only one-second native stack sample consumes0/full86000B report and234B
outer, pinned after339/nine checks before interpretation. Its795 worker samples
locate macro-library loading in dyld mapSegments/fcntl; main joins the worker
and the jobserver helper waits. This locates the sampled wait, not the whole
duration, syscall request, exact blocked artifact or OS-policy cause. A narrow
read-only syspolicyd query consumes0 with no matching events. These necessary
external OS diagnostic inputs introduce no external write or build dependency;
all outputs remain project-local. Whole-delay diagnosis stays owned by P2 .16.

Cargo's profiles71m22s, library43m00s and lint34m23s elapsed include build-lock
waits and cannot be published as pure compiler measurements. A mistyped
check_doc_paths.sh command127 is preserved and corrected to check_docpaths.sh0.
The cards error is its declared import-grant trigger; its500/full-state rollback
assertions pass. No skip, suppression or production trust change is added.

## Separate owned concern

Source review found that the administrative role-retirement writer guards its
target tenant and has no fresh caller-retirement check. This is a source-only
concern: legitimate foreign TenantAdmin grant reachability and an actual
privileged effect have not yet been qualified. P1 `.3.20.1` owns that public
premise and a bounded negative baseline immediately after this repair's clean
commit, before profile and MCP work. ThreadInvite qualification does not prove
the TenantAdmin premise; one writer also cannot establish a family-wide result.

Standing14 areas/16 raw rows and G6/G7/G8 remain unchanged.

## Permanent status preservation during qualification

LIVE_STATUS rotation defect: initial public apply0 removed its misplaced
permanent status section (all16 rows); preserved39033B output and independent
row-check failure. Restored original54901B, moved the complete5279B section
byte-exact before all dated entries, reran derived target9970B. Second apply0:
rotation36/17 retired/59 kept,44312B/headroom10688B. Both complete relocated
and original54901B reconstructions equal their captures; predecessor103c171a
blob79c7b10dc201f2e5f7474d862beca9339105ce08 retrieved via show/cat-file identically.
All16 rows are exact and leading. Public tool checks headings but not permanent
sections; P1 .21.1 owns mechanical refusal/controls before .20.1. Full proof:
target/peer_recruitment_close_role_repair_live_rotation_verified.json.

## Qualified shared-router follow-up — R0738

R0738 moves the same minimal enrollment/retirement ID queries to
`crates/reasonbraid-server/src/authority/principal.rs` for guarded retirement
reuse. The historical R0734 module name above is its original qualified layout,
not the current source address. Open/close now import the authority-local helper;
current shared-move qualification is recorded separately in
`docs/decisions/2026-10-06_role-retirement-retains-its-administrators-coordination.md`.
