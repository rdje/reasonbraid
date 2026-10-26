---
answers:
  - Who selects the provider profile and maxima for a guest call?
  - Does a HostGuestCallPolicy reserve a call or grant provider execution?
  - How does guest provider policy differ from VM preparation configuration?
---
# Host-selected guest call policy data

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.1; REASONBRAID-REPAIR-0839.

Context: R0838/543b448f provides original FIFO reader custody. Protected staged
input exists, but original Node per-call broker binding is pending. Split3 now
owns policy1, private request/channel2, original maxima/hold3, protected producer/
Dispatch/completion4 and uncertain custody5. Execution/reply/outer join stays4;
actual native/VM qualification stays4.4. Roadmap14/17.4 and the current adapter
contract retain their gates. No guest-selected provider or reconstructed permit.

Decision: HostGuestCallPolicy holds a canonical repository-relative provider
profile path, nonzero local fixture port, existing HostBudgetLimits and fixed
preparation lifetime. It uses the unchanged relative-path validator. Exactly
one call and positive input/output token/wall/request/response maxima are needed;
HostBudgetLimits already refuses missing or inexact integer dimensions. Lifetime
must be1..30000ms and no greater than the call wall maximum. Private fields have
read-only getters; Clone copies data, Debug exposes no values.

The provider profile is independent of the VM runtime profile. Construction
opens no file or credential, performs no runtime query and starts no process.
No guest endpoint/model/key, copied scope/call identity, work path, FD, request
extent, completion or outcome is an input. It changes no hold, Dispatch, journal,
accounting, protocol1, SDK or node opt-in. A copied policy authenticates nothing;
request fit/original Node binding/fresh marker/original producer and cleanup
remain required at the later owned boundaries. Fixture selection remains local
synthetic only. Full/native qualification and fresh API publication remain later
4.4/38.3; no mirror tests for this reversible data-only prerequisite.

Validation: cargo check -p reasonbraid-node --lib --locked actual8f1f3d
exit=0/full,40.17s/no warnings. Raw/result retained under
target/guest_call_policy_2026-10-26/run-1. Cargo fmt5f0300/9ebd3f exit=0.
Type validation only; no runtime or broad-bank claim. Book example/live/task/pointer/
INDEX sync; README objective/layout/commands and macro snapshot unchanged.
No general lesson; scoped design fact is promoted here.

Final pagese54305/book3af1fb/historical API cache1aced9/diff0c8691 exit=0.
No fresh rustdoc/full CI; no source changes after focused type check.
