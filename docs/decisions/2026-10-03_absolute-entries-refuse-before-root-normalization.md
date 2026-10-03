---
answers:
  - How did slash-only absolute archive entries bypass the census path guard?
  - Which shared rules preserve relative roots and guest-only symlink targets?
  - What proves the path repair leaves the actual publisher census unchanged?
---
# Absolute entries refuse before root normalization

- **Type:** `defect + repair`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.2.1.3.2.2.2.2.1`, REPAIR-0689.
- **Status:** shared lexical guest-path boundary repaired; strict parser due.

## Why and before witness

While preparing the independent tar parser, find DOC-0272's census normalizer
strips trailing directory slashes before rejecting absolute entry paths. Input
slash becomes empty, then returns the relative root alias dot. Slash-only absolute
names therefore bypass its claimed relative-entry guard. The native distributions
did not contain such entries; no host extraction/write occurred and no actual
publisher census result is changed. The latent validation defect is still owned
and repaired rather than dismissed as unrelated input.

Before any diagnostic/code change, decompose the parser parent into this shared
boundary repair and its remaining independent parser. Synthetic before witness:
`target/peer_harness_guest_paths_before.json`, old_result is dot for input slash.
The witness performs only pure lexical validation and reports no extraction,
VM/provider calls or foreign Git write. Reproduction is independent of tar
header generation: call the old canonical_guest_name with slash directly.

## Shared rule and scope

`scripts/harness_guest_paths.py` now owns pure bounded name and target validation,
reused by the public census and next parser. It checks absolute entry names after
removing leading relative-dot prefixes but before trimming trailing slashes or
normalizing the relative root. Slash, multiple slashes and relative-dot followed
by an absolute spelling refuse. Relative dot/./ remain the canonical root dot;
the caller still admits that representation only for a directory. This primitive
does not validate tar entry type, permissions, metadata or archive completion.

Admission accepts strings only, length1–1024 ASCII characters, no backslash,
control or non-ASCII characters. Normalized guest names have at most32 components,
without empty/interior dot/parent or Git-marker components. The caller chooses
trusted guest locations; no host path lookup, resolve, filesystem write or
symlink following happens. Limits are declared API bounds, not measurements of
all guest filesystem constraints or component capacity. Strict parser owns
format-specific admission and image emission owns kernel constraints next.

Link assessment requires an already-normalized guest entry. Absolute targets
start at guest root; relative targets start at the entry's containing directory.
Dot/parent normalization stays within that root, refuses traversal above it and
Git components, and enforces alphabet/length/depth bounds. The original literal
target is preserved as archive payload. This fixes entry-path validation without
breaking valid BusyBox guest-absolute links or treating them as host paths.
Examples: a usr/bin applet's absolute BusyBox target stays inside guest root;
a lib link to its parent can reach guest root but a second parent refuses.

## Verified repair and continuity

Six new pure/shared controls plus41 retained census/gzip/monitored/metric/owned
controls pass:47 tests, zero fail/skip. Direct before/after slash-only refusal is
joined by independently generated public USTAR directory headers: slash/multiple
slash entries refuse, relative ./ remains a directory root. Exact1024-character/
32-component boundaries, invalid primitive types, malformed Unicode/surrogates,
control/backslash/Git/parent components, invalid normalized link entry names,
absolute/relative/root targets and traversal/depth refusals are covered. A host
Path.resolve trap confirms these operations never call host resolution. One
initial fixture passed BytesIO where the census expects a gzip receipt reader;
use the actual bounded gzip interface and retain the failed log.

Actual fixed native census is rerun with two finite monitored workers. Both exit0,
final CPU observed, direct children reaped/group signals confirmed, stderr0;
Alpine CPU0.093364875s/current-footprint17,793,504B, Codex1.398716708s/18,629,112B.
No hard/tree/peak claim or general performance promise follows. All archive
facts, including raw/logical counts/hashes, headers, links and guest-root
assessments, exactly equal the prior DOC-0272 qualified receipts. A separate
held private-store read re-derives producer/report equality and strict judge.

Evidence retained on SSD:
`target/peer_harness_guest_paths_controls_first.log` and
`target/peer_harness_guest_paths_controls_final.log`;
`target/peer_harness_guest_paths_native_final.json`, stderr0;
private producer
`target/harness-gateway-probes/tar-contract/aa73b78e32fa4475b597b520c2b37c28/receipt.json`.
Installed Python/public OS metric libraries are necessary read-only external
inputs. No upstream implementation/submodule inspected, no package script/host
extraction/VM/provider/key, no foreign repository amended. This is shared path
validation, not strict tar/newc/prepared-image/production qualification; remaining
parser scope and hostile/per-entry native comparisons stay owned next.

Required maintenance in this same owned leaf: the live DEV_NOTES ledger had153B
headroom against the derived p90 entry1037B. Its guarded twenty-sixth rotation
retires15 records, keeps108 and leaves10,442B headroom (65,558B live). All75,847
before bytes reconstruct identically from retained prefix plus exact HEAD suffix;
source SHA256fff4b7638f2025cb8dbb029fa44afda4a3c808955f14402eaaa6353045cd328e.
Evidence: target/peer_harness_guest_paths_dev_notes_rotation_verified.json;
reachable predecessor and chain are in the ledger footer, no history is erased.
