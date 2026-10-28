---
answers:
  - How is the optional guest's operator profile admitted safely?
  - How do publisher assets stay bound from verification to preparation?
  - Does a qualified asset profile authorize a guest or provider launch?
---
# A runtime profile pins assets without authorizing launch

- **Type:** `implementation + qualification`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.2.1`, REPAIR-0683.
- **Status:** protected profile/public assets qualified locally; launch false.

## Fixed operator snapshot

`scripts/harness_runtime_profile.py` is a read-only prequalification tool. Only
the trusted host operator selects its repository-relative private profile;
peer envelopes do not choose runtime configuration, paths or credentials. It
accepts exactly four fields, at most 4096 bytes, with strict UTF-8/JSON,
duplicate/unknown/type/version refusal. The supported candidate is exactly
`codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1` on Darwin/arm64. Unsupported
hosts refuse before reading the profile; no broad-access or TCG fallback.

```json
{
  "version": 1,
  "profile": "codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1",
  "assets": "target/harness-gateway-probes/assets",
  "attempts": ".project-data/harness/attempts"
}
```

This example describes pre-existing operator-prepared storage. The tool never
creates these directories or repairs their permissions. Every path is bounded
to 1024 ASCII characters/16 safe components; absolute/traversal/empty/Git-boundary
components and overlapping assets/attempt roots refuse. Profile directory/file,
asset directory and attempt root use REPAIR-0682's protected held descriptors:
owner, mode, native ACL, same device, no symlink/nonregular/multiple-file-link
admission. Asset bytes are public, so an owned non-writable 0644 asset is allowed
inside the required private asset directory; a writable asset is refused.

## Held publisher assets

Current prepared-session extension: R0921 now also retains and rechecks the
original runtime-profile file itself. The original result below qualified
read-and-close operator snapshot admission and held assets; it did not prove
profile-file lifetime after guest preparation. See
`docs/decisions/2026-10-28_original-runtime-profile-file-is-held-through-consumption.md`.

`scripts/harness_guest_assets.py` carries the one immutable publisher pin set,
shared by the original boot/channel probes and the new profile. Exact public
Alpine 3.24.2 ISO/minirootfs and Linux Codex 0.160.0 binary-distribution sizes
and hashes are unchanged from the publisher captures in
`docs/decisions/2026-10-03_guest-boot-is-not-harness-qualification.md` and
`docs/decisions/2026-10-03_a-guest-channel-binds-by-name-not-enumeration.md`.
No asset download, package script or implementation-source inspection occurs.

Each asset opens relative to the protected asset descriptor, with no-follow,
nonblocking and close-on-exec flags. A finite publisher size at most 256 MiB
bounds hashing in 64 KiB reads; wrong size/digest, growth/truncation or changed
descriptor metadata refuses. The verified descriptor stays open at offset zero
until its consumer closes the qualified profile. Before consumer use, `check`
refuses changed file metadata or replaced directory names. This avoids reopening
a replaceable name after hashing; preparation must consume that held descriptor
and apply its own resource bounds. The checks do not promise safety against
privileged/authorized host writers or later hypervisor escapes.

The actual retained three publisher files pass these checks with a fresh
synthetic operator snapshot. Receipt:
`target/peer_harness_runtime_profile_actual.json`; matching private producer
record under its `evidence` directory. It records `protected-assets-qualified`,
three exact pinned digests, zero VM starts/provider requests, and explicitly
`launch_qualified: false`, `runtime_dependencies_qualified: false`. These fields
state this prequalification tool's actual scope. They are not a running attempt,
provider receipt, spend settlement or authorization to launch.

## Controls and remaining boundary

Seven controls pass, zero fail/skip:

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_runtime_profile.py
```

Controls cover fixed profile/strict fields/types/paths, bounded file size,
unsupported host before even profile I/O, unsafe/missing/changed assets, mode,
links and synthetic nested Git refusal, cleanup after later-asset failure,
actual mutation during hashing, replaced directory binding and simulated
runtime-root relocation on this repository's volume. Subprocess construction is
instrumented and never called in these cases. The native ACL behavior remains
qualified by REPAIR-0682's actual Darwin controls, not invented by these profile
fixtures.

Thirteen affected boot/channel/inference/assessment controls pass, zero
fail/skip, after pin extraction. Logs:
`target/peer_harness_runtime_profile_controls_qualified.log` and
`target/peer_harness_profile_guest_regression.log`. The book builds; no Rust
interface or existing node/fake behavior changes. This leaf performs no VM
regression or provider call: the actual guest evidence from DOC-0268 remains
separate. The next child verifies installed runtime dependencies through bounded
public version/help commands; image preparation/lifecycle, real credential/TLS,
host-authoritative spend, adapter/actions/both node budgets and bounded live
qualification remain due. A matching declaration alone cannot enable opt-in.
