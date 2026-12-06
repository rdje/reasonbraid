# Prepare a normal Git push

## Audited boundary

The December 4 review observed origin advertising `main` at
`521c9c304361e6f41244dfff5d8ac851a9cfba0b`. The local tracking ref and merge
base matched. The audited local tip was
`9d54c9553db410a01204a5bff715e9ebea01153f`. The 607 commits in that range are
linear and unsigned. Origin advertised one branch and zero tags. Recheck the
remote base and the local source tip before publication.

Review the tree at the published base and the full path and object changes in
every intervening commit. Use the current project's ignore rules and the
generated-artifact index checker as classification inputs. Confirm each
candidate's producer and authorship. These commands provide the Git inputs.

```bash
git ls-remote --heads --tags origin
git ls-tree -r -z --full-tree "$published_base"
git rev-list --topo-order --reverse "$published_base..$source_tip"
git diff-tree --root --no-commit-id -r -m --raw --no-abbrev --no-renames -z "$source_commit"
git rev-list --objects --no-object-names "$published_base..$source_tip"
```

The audit found 125 generated paths across the range and its base. Of these,
123 appear in the published tip tree. Six paths carry 515 blob versions absent
from the published base's reachable history, totaling 51,004,324 logical bytes.

| Generated path | New blob versions |
| --- | ---: |
| `.doctrine/guest_action_premises.json` | 103 |
| `.doctrine/mailbox_source_worker_sources.json` | 16 |
| `.doctrine/mailbox_worker_sources.json` | 47 |
| `KNOWLEDGE_MAP.md` | 4 |
| `docs/book/src/book-index.md` | 172 |
| `docs/book/src/recent-changes.md` | 173 |

The audited source tip contains none of the 125 paths. The review found no
aliases for the 515 blob IDs outside the candidate paths. It also checked the
first 512 bytes of 3,046 other changed Markdown blobs for generated markers.
The byte total describes blob lengths. Git pack size is a separate measurement.

## Preserve history and verify the exact revision

The director instructed us to preserve Git history on December 4. Preparation
uses the existing commit chain and the ordinary fast-forward path. The earlier
audit included three projections in disposable alternate indexes. Those
projections changed only the audited paths, and they left the real index,
`HEAD` and refs stable. They established the artifact boundary without creating
commits or a candidate ref.

A fast-forward of the audited range would make the 515 older generated blobs
reachable on origin. The source-only index check passes on the current tree.
The published base already contains its older objects. The director authorized
one fast-forward with the 515 audited path/blob pairs under
`GENERATED-ARTIFACTS.4.2`. The exact pair digest is
`0c2a4c7c8a1d5b151bf292fac265cab505dd33b4ba9babb1e8f2c336fb21cd9b`.
Later commits and later pushes follow the source-only rule.

The pre-push hook binds this authorization to the exact `origin` `main`
base, audited prefix, and path/blob digest. It checks every later commit in
the same push normally. The December 6 fast-forward from `521c9c30` to
`e8c7e202` consumed the authorization. The subsequent fast-forwards to
`5b3b00c8` and `c5ce8880` passed the normal outgoing history and dependency
checks. All hosted checks passed on `c5ce8880`.
[GitHub publication check](https://github.com/rdje/reasonbraid/actions/runs/47674502025)

The ordinary artifact check applies from the current published tip.

1. Recheck the exact clean source tip and origin's current `main`. Confirm
   the source tip descends from the observed remote commit.
2. Verify the outgoing range. Run the normal complete checkpoint and serial
   schema export on the same clean revision. See `docs/ci.md` and `COMMIT.md`
   for the commands and receipts. Inspect failures and qualification limits
   before treating the revision as verified.
3. Before an authorized push, recheck the remote base and consume the actual
   pre-push results. Afterward consume the remote CI, rollback rehearsal and
   schema artifacts for the pushed revision.

```bash
git push origin main:main
```

All four exact secret-scan fixture fingerprints are anchored at or before the
published base. A maintained source scan found an unpublished commit reference
in a provenance comment for REASONBRAID-REPAIR-1485. The existing commit chain
preserves these references. Earlier native replays retain the qualification
limits documented in their owning tasks.
