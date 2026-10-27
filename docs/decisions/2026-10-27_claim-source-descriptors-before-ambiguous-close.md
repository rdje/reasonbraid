---
answers:
  - Why must source wrappers claim their descriptor before calling native close?
  - Can repeated cleanup after an ambiguous close close another resource?
---
# Claim source descriptors before ambiguous close

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.3.2.1.1; REASONBRAID-REPAIR-0856. Priority: P1
source integrity before actual input-capsule adoption.

Context: clean6082784b/R0855 enables original turn loans. While inspecting the
protected source scopes needed for exact input binding, both HeldBytes.close
and Directory.close store fd=-1 only after os.close returns successfully.
An error can arrive after the kernel released the descriptor; retaining that
integer makes subsequent explicit/context cleanup target a reused unrelated fd.
This is owned here before capsule implementation, not deferred as a report.

Reproduction: python3 -B -m unittest discover -s scripts/tests -p
 test_harness_descriptor_close.py, baseline40f3de native1/full, two subcase errors
for file/directory. Inject only the native-close result: actually close the original
fd, then raise EIO. Open an unrelated private file on that same descriptor number;
repeat close and context exit. Before fix, fstat on the unrelated file returns
EBADF for both wrappers. Actual private files/directories and native descriptor
reuse expose the effect; no provider/query/credential/VM is involved.
Raw/result: target/source_descriptor_close_2026-10-27/baseline-1.

Decision: take the stored fd and mark the wrapper as no longer owning it before
attempting native close. Propagate the original close error. Never retry an
ambiguous raw integer; a later cleanup call is a no-op. The ownership marker is
not native cleanup confirmation and cannot settle usage or budget. No retry,
reopen, chmod, source replacement or resource reconstruction is introduced.

Same unchanged focused control final e452a2 exit0/full,1test/two subcases0.004s.
Raw/result: target/source_descriptor_close_2026-10-27/final-1. Original error
still propagates; explicit repeated close and __exit__ preserve the unrelated
fd's dev/inode and readable bytes. Both fixture scopes drain; no background job.
Normal SCRIPT-CONTROLS will run relevant base-module controls with first-failure
retention; no suppressed diagnostic or manual unchanged-suite repetition.

Native handoff investigation also captures an owned plan (still in progress):
 docs/decisions/2026-10-27_original-opened-input-capsule-plan.md. Selected Python
3.14.7 receives a same-object inheritable descriptor despite sender CLOEXEC;
public selected SDK lacks a MSG_CMSG_CLOEXEC declaration. Adopt rights in fixed
single-threaded startup before threads/exec, with a later direct Node-created
broker→producer bridge; no multithreaded Node rights receive. This is a recorded
native observation/design constraint, not implemented or generally qualified
handoff. Capsule library2 and actual bridge/producer/Node/native integration keep
their owners. No roadmap or unapproved product pivot.

Book/live/task/INDEX/pointer synchronize; README commands/product wire/SDK/schema/
macros stable. Scoped descriptor-close fact promoted here; no new general lesson.
Full CI/fresh complete API38.3 and actual producer/VM/native4.4 remain later.
