---
answers:
  - Does an original prepared guest retain its runtime profile file through consumption?
  - Can identical runtime-profile replacement pass a later guest input check?
  - Does publishing an execution grant prove that the original VM entered?
---
# Original runtime profile file is held through consumption

Owner: PEER-COLLAB.4.3.2.2.2.4.4.5.6.2.4; REASONBRAID-REPAIR-0921.

The original native queued-execution control reproduced a profile-lifetime gap:
after Ready and a valid Node execution grant, identical-byte runtime-profile
replacement still reached actual QEMU entry. Existing checks observed no refusal.
Read-and-close operator snapshot admission retained assets and directories, but
no original profile file. The complete relevant module history (R0683/R0684/
R0824/R0857) is audited in the owning leaf; historical asset-only results remain
historical results, not evidence for this later prepared-session requirement.

`QualifiedProfile` now opens its original private profile read-only/no-follow/
nonblocking/close-on-exec, validates same-volume ownership/mode/ACL/type/link and
bounded extent, reads at most4097 bytes with `pread`, and binds parsed settings
to that original file's metadata stamp. The FD remains in its original ExitStack
through all asset/guest consumers. Existing `check()` calls compare held and
current named regular-file stamps as well as original directory/asset custody.
Content/version/mode changes, deletion or a replacement name refuse, including
equal bytes at a new inode. No name is repaired or a new snapshot substituted.
Cleanup relinquishes the FD before close and never retries an ambiguous number.

The existing cooperative preparation cut remains optional; later metadata
inspection and cleanup remain available after expiry without renewing work.
The receipt schema, publisher pins, supported host and resource guarantees do
not change. These checks are point-in-time input guards, not an adversarial-host
snapshot, execution lease, new Node admission or universal filesystem guarantee.

Focused actual-file controls reproduce then repair replacement/content/mode
refusal and verify FD retention/noninheritance/closure. The selected original
native control now has a calibrated real QEMU positive and live no-entry
runtime/provider/CA replacement plus runtime-mode refusals. Original guest
exits before parent EOF with original-cut headroom; a published Node execution
grant remains published even when no VM enters. Outer uncertainty/full parent
charge remain; no provider Call/Dispatch/terminal is created. Synthetic
preparation CA supplies no TLS/provider-completion qualification here.

Commands, original failed evidence, actual statuses, focused native counts and
limits live once in `docs/tasks/PEER-COLLAB.md`, R0921. Broader native/OS/central/
restart/full CI/API/remote and actual outer-result proof retain their own owners.
