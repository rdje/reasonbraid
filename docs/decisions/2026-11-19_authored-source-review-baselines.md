---
answers:
  - How do source review alarms work without committed fingerprint snapshots?
  - What qualifies a new source review and where does its baseline come from?
  - Why does a shallow checkout refuse source-premise verification?
---
# Derive source review comparisons from authored Git sources

Owner: GENERATED-ARTIFACTS.3.1.1; REASONBRAID-POLICY-0011.

The guest-action source alarm previously compared current inputs with a
generated JSON hash map. The director prohibits committing those outputs.
Preserve the alarm with an authored review pointer, owning leaf and scoped
reason in `.doctrine/source_reviews.toml`. There is no automatic review updater.

For a committed pointer, find the Git commit introducing its canonical marker
line and read that revision's authored source blobs. Derive both its import/Rust
input closure and fingerprints when checking. Recover the profile, variant,
scope, root and qualification-owner literals from the authored checker at that
revision without executing archived code. Compare the review instruments' own
bytes as well: editing a selector cannot redefine both sides of the comparison.
Current metadata/source changes cannot
silently inherit that earlier review. Existing profile/import/path/source guards
remain required; submodules are never traversed.

A new pointer must use a new work unit, with a new staged change record under
its owning leaf. Its baseline is the exact index, compared with actual working
files. The policy must also match the index. Reusing an old marker or editing
its committed review meaning refuses. The review moves only after inspecting
the affected contracts and running the appropriate focused checks; the metadata
is a review decision rather than generated evidence. Normal commit integrity
and task acceptance remain independently mandatory.

Full local history is required. A shallow clone, unavailable historical source
or ambiguous/invalid metadata refuses; none is replaced with current data.
Using authored markers avoids persisting commit/hash inventories, but it does
not qualify any history rewrite. The separately owned history work must preserve
the markers and authored source history and verify retrieval after filtering.

`check_guest_action_premises.py --export` reproduces the old diagnostic inventory
under ignored `target/source-reviews/`. It neither updates review metadata nor
supplies an input to the checker. The initial export reproduces all 518 original
fingerprints exactly. Focused controls cover Git provenance and drift; actual
selected-runtime qualification and protected admission remain separate.

Both mailbox static alarms now use the same authored-marker mechanism, with
separate preparation and source-main closures and a complete shared search
namespace. Their scope, entrypoint, bounds, ignored cache names and review
instrument declarations are recovered as literal data from the reviewed checker.
Diagnostic exports reproduce both existing inventories exactly; their static
checks no longer consume JSON files.

Those two maps also serve as compiled runtime source-custody contracts. The
build-consumer migration remains3.1.3: preserve every distinct closure and
fixed-constructor/file/hash/namespace guard. The original embedded inputs remain
until the cold build recipe is verified. Do not replace them with an
automatically accepted current-source snapshot or imply new runtime evidence.
