---
answers:
  - Which node channel versions does the current server implementation serve?
  - How are channel7 schemas preserved while publishing counted channel8 usage?
  - What exactly did the focused publication control prove?
  - How should existing6 and7 nodes move through the8/7 rollout?
  - Can the full schema writer target a compile-time checkout after relocation?
---
# Server8/7 window and frozen7 publication

Owner: PEER-COLLAB.4.3.2.2.2.3.3.3.1.2.2; REASONBRAID-REPAIR-0786.

Server current/previous constants become8/7 under ADR036, with current work
publication generated from WorkReportV8. The pre-change16 exact root schemas
were copied into7 before any publication edit (4f79b3 actual0);6/5 history stays
untouched. Both served versions keep extensions/range/enrollment and answer
in their request's own version. Version7 keeps strict success/failure reads and
legacy one-call accounting;8 uses the count-preserving decoder/settlement from
R0785. Retired6 and other outside versions refuse before effects; unversioned
enrollment still refers to retired5. Current Rust/Python nodes speak7 and stay
supported. SDK1 is unchanged; no provider producer/issuer is enabled.

A lightweight core publication writer replaces the retired7 root writer. It
checks frozen7 report against its unchanged type, current8 nonnegative optional
calls, and the entire wire schema equal to7 after removing only that new field
and normalizing descriptions/type names. It writes the current work pair via
Schema serialization, then checks all14 envelopes and work-item bytes against
the frozen7 copies and counts all16 frozen publications. No old frozen file is
regenerated. The full server publication/parity tests now name current8 and
frozen7; historical7-versus6 and6-versus5 remain fixed-snapshot comparisons.
Enrollment/range and raw previous-version fixtures move to8/7, authored only.
Current book payloads parse as V8 in their authored server control; headers and
exact proof-coverage JSON examples advance to8 together.

First selected publication346aef returns101:0pass/1fail/92filtered,
34.66s compile/0.00s test. Full log retained. Diagnostic3a396d reads and decodes
both complete native assertion vectors: old/new WorkItem JSON values are equal,
bytes differ only by ordering, and they match frozen/current files respectively.
The new writer had converted Schema to serde_json::Value before serialization,
sorting keys instead of using the existing Schema serializer. Restore direct
Schema serialization, keeping the exact unchanged-byte predicate. The earlier
diagnostic's whitespace matcher failed once; it supplies no product result.
Original log/receipt and decoded diagnostic remain under
target/channel_8_publication_2026-10-26/run-1.

Final cargo test -p reasonbraid-core --lib write_channel_8_work_schemas --locked
-- --ignored returns0/92e2eb, full output consumed:1pass/0fail/92filtered,
33.02s compile/0.01s test. Final core/publication inputs unchanged after launch;
receipt/process/log target/channel_8_publication_2026-10-26/run-2. This qualifies
actual type-driven JSON publication and the bounded frozen boundary, not server
types, HTTP/PG/window/certificate behavior, old-journal upgrade or rollback.
Those actual native controls remain3.3.4/38.3 before live opt-in. No full suite,
strict lint, fresh Rustdoc, network/provider or VM run was started here.

## Relocation write destination finding

Source58804c/fa3815 shows the existing full server schema writer constructing
its output from compile-time CARGO_MANIFEST_DIR. A compiled writer run after
moving a checkout could write to its old location, violating root-relative/
volume/repository-boundary rules. No old writer or outside write was executed.
Source da4435 verifies the existing core repository_root walks current working-
directory ancestors and errors outside a checkout. The full writer now uses
that same runtime API and a repository-relative publication suffix, as the
lightweight writer already does. Full-writer type/relocation runtime proof stays
owned3.3.4/38.3, not inferred from the core writer's current-root run. This finding
was surfaced explicitly and repaired in the affected publication unit.

## Operator and qualification continuity

Before moving an existing7 server to8, advance any remaining6 nodes to7 while
the7 server still serves them. Then upgrade the server before8 nodes. Node7
continues through the window; local counted reporting .3.3.3.1.3 and actual
trusted issuer .3.3.3.2 still follow their own prerequisites. The book's live
compatibility row was still6/5 and its recovery row still stated known failures
charge no tokens; related clauses now distinguish historical review evidence
from subsequent implementations and pending native qualification. This is
scoped parity, not a whole-book/history audit or a new G8 signoff. Macro statuses
and historical G8 limits remain unchanged; no generic lesson promoted.

## Source-only export follow-through — 2026-11-18

GENERATED-ARTIFACTS.2.3 replaces tracked current publications with ignored local
exports, keeping their paths and bytes. The lightweight core writer exports only
the work pair; its schema-boundary assertion is now an ordinary test against the
authored channel7 report type, with no exported file dependency. The server
retains the fourteen-envelope/previous-payload comparisons and generates all
sixteen current outputs directly from their types. Channel7's authored
pre-transition declarations are now preserved as a separate schema profile;
compatibility and both affected PostgreSQL test consumers share that profile
without generated JSON dependencies. Its sixteen exports reproduce exactly.
The two PostgreSQL targets cold-compile; live PostgreSQL/window execution is
still deferred. Historical6's source recipe also reproduces its sixteen exports,
including the original description differences; its legacy ignored fields are
read-compatible but unpublished. Historical5's fourteen messages also regenerate
exactly from its pre-extension enrollment source and archived shared fields;
its publication never included work payloads. None of the earlier runtime
qualification limits is removed. Regeneration recipes and
response-schema limitations are in the protocol and node-channel chapters.
