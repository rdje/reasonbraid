# Pending main push size — November 3, 2026

Owner: `PEER-COLLAB.4.4.13.3.1` / REASONBRAID-PUSH-0001.
This is a pinned read-only measurement, not a claim of upload or server acceptance.

Live `git ls-remote origin refs/heads/main` returns
`ad1c5b97c4817d272e1e7fbf5988660e7dd03238`. The measured local main is
`0abc2912a76b8cbeec2ad1f8e22f3e0e7f4f8ad6`,756 commits ahead. Scope is exactly
`HEAD:refs/heads/main`; there is no mirror/all-branches/tag push in this plan.
No configured push.default/followTags/origin.push/origin.mirror override is found.

| Measured quantity | Bytes or count |
| --- | ---: |
| Required objects beyond live remote main | 19,207 |
| Commits / trees / blobs | 756 / 7,925 / 10,526 |
| Uncompressed object bytes | 2,334,702,449 |
| Actual complete non-thin pack bytes | 17,295,179 |
| Largest required object (historical task-tree blob) | 5,848,192 |
| Independent verified missing / extra objects | 0 / 0 |

The director's roughly2.2GB figure is consistent with the uncompressed sum.
Git transfers a pack containing compressed objects and deltas, as specified by
the [Git pack documentation](https://git-scm.com/docs/git-pack-objects).
GitHub documents a [2GiB per-push limit](https://docs.github.com/en/get-started/using-git/troubleshooting-the-2-gb-push-limit).
The complete pack is16.49MiB, below that transfer limit. This resolves the size
concern for the measured main range; actual upload/auth/server-policy acceptance
remains unperformed. Refresh live remote/range and pack evidence at publication.

## Reproduction and independent validation

Custody: `target/push_size_2026-11-03/`; preserve this historical output. New
measurements use a fresh owned destination. `review.json` records actual command,
stdin revisions, native exit, counts, largest objects and SHA256:
`509718050f7a8e2877cacfe7d7b40627e66758b4f147cfbf76f703ba301bfaf2`.

```bash
git rev-list --objects 0abc2912a76b8cbeec2ad1f8e22f3e0e7f4f8ad6 ^ad1c5b97c4817d272e1e7fbf5988660e7dd03238
git cat-file '--batch-check=%(objecttype) %(objectsize) %(objectname)'
git pack-objects --revs --stdout
git index-pack --strict -o target/push_size_2026-11-03/main-to-push.idx target/push_size_2026-11-03/main-to-push.pack
git verify-pack -v target/push_size_2026-11-03/main-to-push.idx
```

For cat-file, feed every object ID from rev-list. For pack-objects, stdin is
the local revision above followed by the caret-prefixed remote revision, each
newline terminated; save binary stdout to a fresh same-volume pack path.
The pack header reports19,207 objects. Native strict index-pack returns0 and
pack identity `bd155dea42e89b42d381f80f69767c7f673be2fb`. Verify-pack's complete
ID set is compared in both directions with rev-list:19,207 equal, no omission or
extra. Actual coverage/results are in `pack-validation.json`. No Git object or
remote ref is written; only owned target pack/index/report files are created.

## Reviewed fallback options

GitHub's documented workaround for a genuinely oversized pack is to push
successive ancestor commits in smaller stages. A temporary branch is optional.
A temporary remote ref can receive ancestors in order, keeping main unchanged
until the final push; Git then sends necessary data absent on the server
([git-push](https://git-scm.com/docs/git-push),
[pack protocol](https://git-scm.com/docs/gitprotocol-pack)). That temporary-ref
variant follows the public Git contract; it is not a GitHub-specific requirement.

Use fast-forward ancestry and explicit refspecs; no force, history deletion,
rewrite or mirror is needed here. Each upload still obeys COMMIT.md's full local
CI boundary and post-push monitoring. This repository triggers CI on pushes,
including temporary branches, so unnecessary staging spends additional runs.
The selected approach is the ordinary main-only push after required checks.
No local/remote temporary branch or upload was created during this research.
