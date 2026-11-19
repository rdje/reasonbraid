answers: where are generated JSON schemas stored; how are protocol contracts versioned without tracked goldens; does source-only storage change the compatibility window

# Version contract sources and regenerate their outputs

- **Type:** decision
- **Date:** 2026-11-18
- **Status:** implemented with focused checks; full verification owned by `GENERATED-ARTIFACTS.6`
- **Owner / source:** director's 2026-11-18 generated-artifact instruction;
  `GENERATED_ARTIFACTS.md`
- **Departs from:** `ROADMAP.md` §19.1 — recorded in the book's qualification review

## Decision

Version authored contract sources, generators, conformance examples and tests.
Regenerate JSON Schema into ignored repository-derived destinations; generated
schemas and goldens never enter Git. This replaces ADR-036's golden-storage
procedure, while preserving its strict vocabulary, version-bump rule and
one-version compatibility window.

## Application

The first slice removes only the two current core envelope outputs from the
index. Their paths and exported bytes stay the same. Core tests check authored
vocabulary/requiredness and strictness directly against the generated schema,
alongside the existing serialization and hostile-input controls. The explicit
export command is:

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-core --lib write_schema_goldens -- --ignored
```

The writer locates the current repository at runtime. A fresh checkout can run
the envelope tests before exporting either schema. Required historical source data
and compatibility controls must survive each later migration; an unavailable
historical replay is a stated blocker, never recreated as supposed old evidence.

The server command/catalogue and events-read migration follows the same rule:
its focused controls derive schemas directly, and the explicit
`write_command_schemas` and `write_read_schemas` tests export ignored local files
at their existing paths. Their shared writer locates the current root at runtime.

Current channel schemas also become ignored local exports. The full server
writer retains all sixteen paths, and the lightweight core writer exports just
the work pair. The ordinary core schema check compares authored report types;
server compatibility checks use source recipes for channel7/6/5 without
historical JSON inputs.

The historical `0.4` envelope now has a preserved authored source module and an
explicit `write_historical_envelope_schemas` recipe. Its export reproduces the
original publication exactly under the current toolchain, without depending on
a historical JSON file. Shared identifier/target-selector definitions remain core
contract sources; old-server runtime replay is not implied.

Channel7's authored message/work-item declarations are preserved from the
pre-channel8 source revision, alongside the existing versioned core report type.
The pure source profile is shared by unit and PostgreSQL integration-test
consumers. Its sixteen schemas reproduce exactly; cold compilation is not live
PostgreSQL/window qualification.

Channel6 reuses the archived message/field models whose primary declarations
match7, retaining its two original authored description differences and the
legacy core report contract. Its exact-byte recipe does not endorse the old
work-item wording as current behavior. Four ignored compatibility fields remain
accepted by the legacy reader and deliberately excluded from its publication.

Channel5 preserves its original pre-extension enrollment declaration and reuses
archived unchanged fields, removing only the later extension/range additions.
Its fourteen message exports reproduce exactly. No work-payload pair was
published in5, so the recipe creates none. This is current-toolchain schema
replay rather than execution of the old server.

`make schemas` exports the complete current/historical set serially with
locked dependencies. The storage-migration check ran with both schema directories
absent, compiled/ran all eight writers and reproduced all79 files exactly before
the current strictness correction below. CI invokes the same recipe
and uploads the two output directories as `reasonbraid-schemas`. Actual Linux
execution/upload remains pending publication; pre-push verification also runs
the export on the same clean revision as the complete checkpoint.
`GENERATED-ARTIFACTS.2.6` now repairs current8 enrollment/rotation response
strictness under ADR-036's existing core rule. The current schemas forbid extra
root fields; Rust enrollment validates original raw JSON with the mirrored
response type before returning the original value. Core fields, meanings,
serialized server bodies, versions and the8/7 window are unchanged. The exact
current-versus-frozen7 comparison permits only these two strictness flags;
archived5/6/7 sources/publications remain unchanged. Four actual HTTP reader
controls, the affected full-schema comparison and current exporter pass. This
adds no full server/window or old-runtime qualification.
Full verification remains separately owned by `GENERATED-ARTIFACTS.6`.

## Consequences

Consumers obtain fresh generated schemas through the export recipes and later
artifact distribution rather than treating a checked-in output as the authority.
A core field or meaning change still requires the ADR-036 process. Source-only
storage does not authorize a protocol change, historical rewrite or publication.
