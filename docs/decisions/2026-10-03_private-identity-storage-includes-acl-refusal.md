---
answers:
  - Does mode 0600 make a workload key private on macOS?
  - Why does node identity storage refuse extended ACLs?
  - How are enrollment and rotation protected against symlink and hard-link writes?
  - Does private replacement make a certificate and key crash-consistent as a pair?
---
# Private identity storage includes ACL refusal

- **Type:** `decision`
- **Date:** `2026-10-03`
- **Status:** `active`
- **Owner / source:** `PEER-COLLAB.4.2.1`, public enrollment probes and native
  descriptor controls on the local macOS host.

## The fact / decision

Enrollment and rotation share a writer that creates owner-only replacement
inodes. On macOS it also requires extended ACL absence on the held directory
and every staged file before writing bytes. It refuses ACLs and unexpected
retrieval errors; it does not rewrite the operator's directory ACL.

## Why

The ordinary writer produced `0666` identity files under `umask 000` and followed
either destination's symlink. The first repair used exclusive `0600` files,
`fchmod`, sync and descriptor-relative replacement. A further public enrollment
probe, with synthetic DER in an operator-owned `0755` directory, still produced
a `0600` key carrying an inherited everyone-read ACL. The mode did not remove
that grant. The witness is `target/peer_identity_acl_probe/acl-evidence.txt`;
durable regression controls live in
`crates/reasonbraid-node/tests/rb_node_cli.rs` and
`crates/reasonbraid-node/src/node.rs`.

Apple documents a separate ordered ACL layer and automatic inheritance in its
[filesystem guide](https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/FileSystemProgrammingGuide/FileSystemDetails/FileSystemDetails.html).
Linux POSIX ACLs instead bind named-user/group permissions to the mask reflected
in group-class mode bits; changing mode changes those ACL permissions
([Linux ACL interface](https://man7.org/linux/man-pages/man5/acl.5.html)). The
writer's platform policy therefore names Linux POSIX permissions and macOS;
other host platforms refuse protected storage until qualified.

## How to apply

- Open and hold the journal's directory; require this effective user's ownership
  and no group/other write bits. Preflight both final destinations, refusing
  symlinks and other non-regular objects before publishing either file.
- On macOS, query the held descriptor with the OS C library's `acl_get_fd`.
  The native control observed null/ENOENT for ACL absence and a non-null
  allocated object for the inherited grant. Accept only absence; free a returned
  object with `acl_free` and refuse. Unexpected retrieval/free errors fail closed.
  Repeat the check on a staged file before bytes, catching inheritance at creation.
- The native boundary contains two calls and no pointer dereference: the Rust
  `File` keeps the descriptor alive, the returned allocation is never shared,
  and it is freed exactly once before any subsequent allocation or return.
  The public Darwin SDK header and Apple's
  [retrieval contract](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man3/acl_get.3.html)
  and [release contract](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man3/acl_free.3.html)
  supply the ABI. The SDK was read only as an OS/toolchain reference; no build
  reads another repository or depends on the inspected SDK pathname.
- Decode both enrollment hex fields before storage. Use the same byte-based
  decoder for rotation, preserving panic-free rejection of non-ASCII input.

This is a discretionary storage boundary between ordinary operating-system
users, not confinement from a harness sharing the node's user. Replacing an
inode also preserves old hard links and does not revoke an earlier certificate.
The certificate and key still publish by two renames: `PEER-COLLAB.4.2.2` owns
pair-level crash consistency and reader/migration qualification. The owning leaf
records final tests and strict lint; a storage failure still warns and leaves
rotation's new identity in memory.
