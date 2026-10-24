# Documentation qualification instruments

Owner: `DEV-TOOLING.2.3.2.2.2.4` (TOOLING0013). These are verification producers,
not additional supported build commands. Normal `make docs` needs no Node.
Run commands from the repository root through `scripts/project_env.py`.
Generated inputs, logs, decoded data and output remain under
`target/dev_tooling/docs_confirmation/`; none belongs in Git.

`run_documentation_confirmation.py` preserves the exact actual-build producer:
its frozen direct/publication banks, focused-check and tiny-control receipts
must exist first. It refuses an existing `project_run`; retain that run before
replaying into a separately owned namespace. It calls the public `make docs`
command and checks the full asset graph, library inventory and stale/cache/
ownership controls. The current record binds its inputs to Git2fd68ad0.

`verify_documentation_artifact.py` independently joins actual driver/child exits,
Git-bound inputs, walk/rg inventories, file identities and local href/src
navigation. It requires `shared_resources_verified.json`; it does not ignore
native search changes. Its corruption controls are part of the invocation.
The original strict byte-oracle refusal and whole fresh output remain in
`project_run/byte_triage/`.

`prepare_rustdoc_search.py` obtains the official rustdoc1.98.0 search-test helper
from its tagged primary source and requires SHA256
`427b891c0fdc2b90617a35ce4fe5abc95af8ced9c721b47dc5c251be81f92231`.
The [upstream helper](https://github.com/rust-lang/rust/blob/1.98.0/src/tools/rustdoc-js/tester.js)
is read-only input, cached locally. The adapter preserves its loader/search
logic, omits the CLI execution suffix, and exposes the loader/decoded object.
No global package or browser is installed. The observed Node26.8.1 executable
is a read-only diagnostic dependency, not a documentation-build dependency.

After preparation, dump each complete corpus with the tracked Node producer:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/dev-tooling/prepare_rustdoc_search.py
python3 -B scripts/project_env.py node docs/tasks/artifacts/dev-tooling/rustdoc_search_dump.cjs target/dev_tooling/rustdoc_links/actual_copy-3/workspace/target/api-reference-build/doc target/dev_tooling/docs_confirmation/browser_search/prior_index.json
python3 -B scripts/project_env.py node docs/tasks/artifacts/dev-tooling/rustdoc_search_dump.cjs target/api-reference-build/doc target/dev_tooling/docs_confirmation/browser_search/fresh_index.json
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/dev-tooling/rustdoc_search_semantics.py
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/dev-tooling/qualify_rustdoc_shared_resources.py
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/dev-tooling/verify_documentation_artifact.py
```

The semantic comparison enumerates every decoded column and checks a complete
ID bijection, every reference, function signature, inverted membership and
query table (31 recorded queries). Only the exact native zero-detail signature forms are equivalent;
all other data stays checked. Seven semantic corruption controls and four
shared-resource corruption controls must refuse. Earlier edge-query
projections and the official CLI cases remain separate witnesses; they do not replace
the full column comparison. Read and preserve existing evidence before reruns.

`rustdoc_private_order_probe.py` reproduces the absent/empty detailed signature
forms with two native crates, one exposing a private type in its signatures,
generated in opposite orders. The matching public-only control and both order
query results are retained alongside it. It refuses an existing output namespace.
Its source and public rustdoc invocations are complete in the tracked producer.

Only after the frozen artifact qualifies, `refresh_documentation_note.py`
updates the book's note, holds the exclusive API writer lock, renders direct
`make book`, and composes the unchanged archived API. It checks targets before
and after index-last publication. The original actual run stays frozen; the
final narrative has its own input bank, manifest and exact changed-file delta.

This qualification covers default-feature library output, local file targets
and the stated search-engine controls. Remote URLs, all fragment/browser
behavior, bit-for-bit cross-run reproducibility, a stable external SDK and
public deployment are not claimed.

`qualify_documentation_ci.py` owns TOOLING0014's separate local CI controls.
Run it through the same environment launcher. It parses the actual workflow
with Ruby's standard YAML reader, checks untouched jobs against Git2a3b9cdc,
and runs the extracted Bash body with local instrumented Cargo/renderer tools.
Installer37, wrong renderer1 and docs101 must stop/propagate; the positive case
checks PATH and complete tiny fixture layout. Make help must match the actual
strict lint recipe. It refuses existing target/dev_tooling/documentation_ci/;
read and retain prior evidence before a separately owned replay. No compiler
installation, Linux runner or remote artifact upload is performed.
