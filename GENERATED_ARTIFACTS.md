# Generated artifacts stay out of Git

Authority: director instruction, 2026-11-18. This project-owned policy supersedes
earlier instructions to commit regeneratable outputs, including proof archives,
snapshots, generated code and derived indexes. Previous tracking, small size,
compression, encoding and renaming do not exempt an output.

Keep authored sources, generators, build/test recipes, dependency declarations,
hand-authored inputs and canonical documentation. Keep needed local outputs in
ignored repository-derived storage on the repository's volume. Never store
project-owned outputs in another repository or an off-volume temporary/cache root.

Declare output destinations in `.gitignore`. The normal commit hook and CI check
the complete index, including forced additions, with
`python3 -B .githooks/check_generated_artifacts.py`. Review the staged diff before
every commit. A passing checker covers its declared destinations and recognizable
output formats; authors still classify outputs by their producers and consumers.

When tracking is discovered, own and schedule the repair immediately: remove
tracking while retaining needed local bytes, fix the producer and consumer
workflow, preserve authored work and unique source inputs, and verify regeneration.
Record concise outcomes and commands instead of committing bulk proof output.
Disclose unavailable historical replay; never manufacture replacement evidence.

Inspect unpublished history before publishing: deletion at the tip leaves old
blobs in history. Coordinate any already-published history rewrite explicitly.
`GENERATED-ARTIFACTS.2`–`GENERATED-ARTIFACTS.4` own the initial schema, proof/source
snapshot and history repairs; publication stays held until those are resolved.
The rule applies now; that schedule records incomplete remediation, not an exemption.

Derived documentation keeps its existing local paths for reader and mdBook
compatibility, but those paths are ignored and untracked:

```bash
knowledge-map/scripts/gen_knowledge_map.sh > KNOWLEDGE_MAP.md
python3 -B scripts/project_env.py python3 -B scripts/build_book_pages.py
make book
```

The hook, doctrine driver and book build regenerate views from their authored
sources. Only those sources are staged. A fresh checkout needs no committed view.
Source-only enforcement does not establish runtime or release qualification.

Other repositories remain read-only. Adoption in this project does not update
other agents or establish retroactive enforcement in earlier sessions.
