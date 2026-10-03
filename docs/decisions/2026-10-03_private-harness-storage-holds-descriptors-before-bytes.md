---
answers:
  - Why does the harness private store check native ACLs before writing bytes?
  - How does private runtime storage resist replaced directory names?
  - What private storage is qualified before the guest profile can launch?
---
# Private harness storage holds descriptors before bytes

- **Type:** `finding + implementation`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.1`, REPAIR-0682.
- **Status:** seven local Darwin controls pass; protected file primitive only.

## Before witness and requirement

A synthetic inheritable extended ACL survives a 0700 directory created and
admitted by the general mode-only `project_env.local_directory` helper. The
actual native receipt is
`target/harness-gateway-probes/private-store-before/receipt.json`: mode 0700,
inherited ACL present, mode-only admission true, secret bytes written false.
This is not a cross-user read through every ancestor and does not contradict
that helper's documented same-volume/symlink contract. It does refute using
mode alone to guarantee the new host sidecar's private request/receipt files.

The existing node identity protection and the public OS contracts inform the
new consumer; node persistence and SDK interfaces are unchanged. Native Darwin
ACL queries use descriptor-based public `acl_get_fd`/`acl_free` through
[ctypes](https://docs.python.org/3/library/ctypes.html); absent ACL requires
ENOENT, and unknown/error states refuse. Any extended ACL refuses, without
silently stripping operator permissions. Linux's [POSIX ACL mask](https://man7.org/linux/man-pages/man5/acl.5.html)
bounds named-user/group grants by the group mode class; private objects require
that class and other bits zero. That rule is implemented but this leaf runs no
Linux host qualification. Other platforms refuse.

## Implemented boundary

`scripts/harness_private_store.py` derives its root from this checkout at
runtime. A held root and component-relative descriptors require effective-owner
identity, same device, directory/regular-file type, no group/other write on
ancestors and private final directories/files. No symlink traversal, unsafe
component, nested Git boundary, nonregular file or multiply linked file is
admitted. Existing objects are never chmod-repaired. New private directories
are 0700; exclusive new files are descriptor-chmodded to 0600 and checked,
including native ACLs, before the first byte. Files and parent are synced after
success. All fixture paths are repository-derived on this volume.

Replacement of a pathname cannot redirect a held-directory write: the actual
control renames the admitted directory and puts a new directory at its old
name. Bytes land only in the retained original; `still_named_by` reports false.
That recheck is a point-in-time binding check, not a guarantee against later
privileged or authorized host writers. This boundary protects the trusted
sidecar from unsafe storage; guest content never selects these paths.

Private byte creation/read has an explicit positive bound, at most 2 MiB;
`read_file` reads at most the bound plus one and checks descriptor metadata
before/after. The internal reader scope requires bounded reads by its caller.
Concurrent size/time changes refuse. A FIFO is opened nonblocking and then
refused by type. A failed exclusive creation retains its empty/partial artifact;
no replaceable pathname is unlinked. Large publisher assets and boot disks need
the separately owned streaming/preparation implementation, not this small-file
API. No private consumer, broker, VM launcher or node option is integrated yet.

## Verification and durability

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_private_store.py
```

Seven controls pass, zero fail/skip on the actual Darwin host. They include
permissive umask, exact private modes, bounds/exclusive preservation, symlink,
FIFO, hardlink, mode, synthetic nested-Git and unsupported-root/platform
refusals, descriptor release, mocked foreign-owner/device rejection, real
replaced-parent writing and changed-file rejection. The real inherited-ACL
control inserts inheritance between parent validation and exclusive creation;
the new file remains zero bytes/0600 and independent public `ls -le` verifies
the inherited ACL remains. An unknown native ACL result refuses before creation.
Two native ABI controls explicitly skip on non-Darwin hosts; that is not a pass
for Linux ACL behavior.

The first expanded test incorrectly assumed mkdir(0755) survives the project's
077 umask; it created 0700, so private admission correctly succeeded. Setting
the intended synthetic public mode explicitly fixes the fixture, not the store.
Retain the failed log `target/peer_harness_private_store_controls_final.log` and
qualified log `target/peer_harness_private_store_controls_qualified.log`.
The book builds. Controls reconstruct their synthetic state; the native before
receipt and public OS contract preserve why the boundary exists. No real key,
provider or VM runs, and production qualification/status gates remain unchanged.
