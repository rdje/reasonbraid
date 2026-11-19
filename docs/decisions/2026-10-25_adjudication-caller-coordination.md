---
answers:
  - How does ambiguous-attempt adjudication retain its caller's lifetime?
  - Which adjudication contracts does the caller repair preserve?
  - Which source and fixture controls qualify the adjudication implementation?
  - Is the adjudication caller repair natively verified?
  - Which adjacent suites qualify the adjudication caller repair?
  - How is the caller repair's current Rust reference prepared and checked?
  - What happens when a reference attempt loses its outer tool-session receipt?
---
# Adjudication caller coordination

- **Type:** implementation and qualification
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.20.6.4.5.2 / REASONBRAID-REPAIR-0759
- **Date:** 2026-10-25
- **Named predecessor:** `aa553522c2413e92e2b1c84ea571fd132e52d2c9`
- **Custody:** `target/peer_adjud_r0759/repair/`

## Qualified original premise

DOC0305 qualifies both original caller-retirement races on unchanged production
source: all 87 prior tests pass, the live/fresh cases pass, and exactly the two
queued/earlier assertions fail. The four complete state records bind actual
waits, committed retirement, receipt/actor/grant/parent/clock and stored verdict
changes. All 520 original inputs were restored before this repair activated.
The immutable producer and exact scope remain in
`docs/decisions/2026-10-25_adjudication-caller-baseline.md`.

The API's `refuse_retired_principal` middleware checks before `next.run` enters
the handler. That preliminary query cannot retain the foreign caller's lifetime
across subsequent guard waits or through the final administrative commit.

## Bounded implementation

The writer follows the qualified prune principal-route pattern. A Role first
reads minimal enrollment/retirement coordination IDs under the target's Shared
guard. The final transaction retains the target and every distinct caller scope
in Shared mode, ordered/deduplicated by the existing transaction layer. A Human
keeps direct target acquisition. Routing and final decision share one 15-second
writer budget. After waits, the final transaction reloads the route, checks
binding/scope coverage, then checks retirement before admission.

Private `AdjudicationError` preserves transaction errors and commit uncertainty.
Retirement maps through the existing 403 retired-principal helper; changed
binding maps to 409 with inspection guidance. These refusals precede admission
and carry no authorization receipt. The HTTP handler remains byte-exact; only
a separate conversion is added. The new error re-export is crate-private.

The original clock/admission/verdict/reason/target selection/operator update/
effect/result body and every following writer remain byte-exact. Their combined
42,472-byte suffix has SHA256
1b496ef8bcca4583216ff5c0a1efb3c0fbcf732dd9616ea7ff67a61ab2c08d54.
Preceding writers remain exact apart from removing the now-unused `transact`
import. No target mode, epoch, tenant selection, allowed verdict, terminal/open
row, next-handshake, receipt or audit-body change belongs to this repair.

## Source and control preparation

The maintained repair preparer now exposes --source-only capture, documented
in `docs/tasks/artifacts/peer-collab/adjudication-repair.md`. It regenerates all
25,267 original archive bytes and six complete Git states without old native
banks/logs. Full preparation replaces only this specific generated blob with
fresh guarded target custody; the other 21 archives and original source/native
prerequisites remain strict. Existing bytes/receipts refuse overwrite and failed
source reconstruction stays unqualified. The worker also exposes --source-only
archive/collector preflight. Native archive reads and seal check the bank's target
custody, qualified reconstruction and source fingerprints. The four collector
functions must match DOC0305 exactly except for one declared guard replacement:
checked archive custody for the baseline collector, combined archive/registry
custody for the repair. Copied changes elsewhere refuse. Bad or conflicting command
usage exits 2 without a traceback. This preflight launches no PG and establishes
no full seal. Other historical restoration remains .3.2.5/.4.1. No fresh full
capture, Rust or PostgreSQL result is established.

The maintained adjacent and reference preparers also expose --source-only,
with commands in `docs/tasks/artifacts/peer-collab/adjudication-adjacent.md` and
`docs/tasks/artifacts/peer-collab/adjudication-reference.md`. Each reconstructs
all 25,267 bytes and six complete source states, then materializes a checked
target entry and fingerprints current producers. Full preparation replaces only
the selected inherited archive identity, requiring the other 21 to match named
Git and local bytes. All original native/source/reference prerequisites remain;
old banks are immutable. Archive-only success establishes no full historical
bank, native reconsumption or reference/Rust/PG result. The generated archive
is untracked and ignored; all seven maintained scoped entry points regenerate
exact bytes with its old source-tree path absent. Full historical restoration
remains separately owned, with no new native qualification.

Historical original capture independently derived all 520 inputs and 22 earlier archives
from aa553522, and four copied public Git operations reconstructed the exact
23,758-byte DOC0305 module, SHA256
f02c832f57957be552c7a230dbf4d89b36836f0f99f0e5b209dd56aaf658055c.
The permanent module preserves that entire prefix, including all four original
assertions. Three appended controls specialize the existing prune Shared-holder
fixture for Human, same-tenant Role and foreign-caller scopes. An explicit SQL
lookup emits the caller's enrolled tenant for independent case validation.

Source check `8b8a97` returns 0 and rejects nine copied source faults covering surrounding
writers, admitted body, caller mode, HTTP handler, re-exports, ordinary test
registration and both fixture portions. The formatted module is 33,790 bytes,
SHA256 b88ad605f49711dbd3715a13bc9ba1a164fa6ae8defcac58ff990a390699c845.
The expected registry derives 87 prior names plus four lifetime and three Shared
cases: 94 total. Six instruments pass AST; prelaunch workspace formatting passes.

The maintained fixture writer now derives that registry from named R0759 Rust
sources and authored all-pass rules, writing a fresh checked target pair rather
than a source-tree JSON. Its bounded --expected-only mode needs no old catalog
or native bank; full fixture preparation still checks the original source,
four-case prefix and87 qualified prior names and compares the two populations.
Controls require checked registry custody. Their --retained-controls mode uses
the existing four original rows and named fixture while preserving every
synthetic/state/framing predicate. Both modes preserve current Rust and old
evidence; source/retained-input changes or altered custody refuse and no repaired
native outcome is inferred. Commands and limits are in the repair instruments
document. The PG worker's scoped preflight reconstructs both the archive and
registry with18 source fingerprints. Seal joins the fixture registry receipt with
qualified default controls, current fixture/producers and retained baseline
report, and binds both registry files. Runtime launch, qualification and closure
check the exact source-derived suite and paired custody. Missing/stale/changed
registry input refuses before the respective native/evidence step; full source
and native prerequisites stay intact. The generated catalog is now untracked and
ignored; all three bounded current commands pass with permanent absence. Old
historical native banks remain immutable and their full retrieval/requalification
is separately owned. No new full seal or native outcome is established.

Controls `c63a1a` return 0: the unchanged lifetime reader still accepts the four
retained original states and refuses both unsafe states as desired behavior.
Three synthetic Shared positives exercise Human/Role actor binding, scoped
holders and exact verdict/open-row state. Nineteen copied Shared state faults
and ten framing faults refuse. A 94-name synthetic framing pass deliberately
retains the original unsafe lifetime rows; those two still fail the semantic
predicate. None of these synthetic/copy results is a repaired native outcome.

Preparation session 88128 returns 1 (`e78dec`) at shared-parent `mkdir`, before
source mutation. Its V1 source, partial copy, full log and tool receipt remain in
`repair_prepare_attempt1`. An independent 520-input/22-archive byte census passes
before the one-flag correction. Retry 73719 returns 0 (`dc5d52`) and writes the
complete original bank. The first source
comparison stops on a nine-byte comment difference; its full candidate/checker/
log/diff remain in `source_checks_attempt1`. Aligning the new comment permits the
unchanged checker to pass. Successful pre-metadata fixture/source proof stays
in `fixture_revision1` and `source_checks_before_scope_metadata`. First controls stop
on a handwritten foreign-case name; `controls_attempt1` retains that witness, and
the corrected driver derives mappings from actual Rust declarations without
changing a predicate. All retained revisions are protected.

## Native status and remaining signoff

Seal `d39c62` binds 521 candidate inputs, 22 historical archives and 56 producer/
provenance files in 110,474 bytes, SHA256
b4ae4faff07d60aa9bd87954d58619398072c343a9a4eb22106b6510a0bada4a.
The new PG module contains four byte-identical collector functions copied from
the qualified DOC0305 source; its output namespace and bank belong to R0759.
It does not invoke the original checkpoint producer over later source.

Native PG session 51817 launches as `8a3316` at 2026-10-25T06:23:38.619380+00:00
and returns 0 (`b57016`) at 07:50:05.270892Z. The unfiltered administrative-effects
suite uses `RB_DEMO=0` and `CARGO_BUILD_JOBS=1` with the target override unset.
Compilation finishes in 82 minutes 56 seconds; the 94 tests finish in 80.31
seconds, all passing with zero ignored, measured or filtered tests.

Qualification `682f1d` returns 0: four desired lifetime records, three actual
Shared records, the same reader's original unsafe controls, 19 copied Shared
faults and six completion faults all qualify. The full raw is 972,277 bytes,
SHA256 `27ef07105146319d15566653f1fcc9015d6b1d57ebc4cb4bb69aa7c570398aa9`.
It occurs exactly once in the 972,605-byte outer log, SHA256
`20629f1355ae0d23bdd634a8e7d6a8839aea27d37e6c4d900f26f27b752eb873`.
All source, archive and provenance pins remain unchanged. Native closure
`1a8bc7` returns 0: all 1,056 sampled identities are absent, process/file
visibility controls pass, port 61474 refuses with errno 61, and the public
runner removes its successful fixture. Actual gate, reader and closure tool
results are consumed and retained separately.

The separate Rust controller copies the qualified prior `pin`, `verify` and
`main` functions byte for byte, authenticating their source before sealing.
It adds its own native observer, evidence join and 15 copied command/environment/
completion/raw/semantic controls. Retained 298-name library logs provide the
preparation positive; this establishes no current Rust outcome.

Current Rust source/library preflight and retained controls are documented in
`docs/tasks/artifacts/peer-collab/adjudication-repair.md`. Shared version-2
custody permits only the exact prior-controller outer entry bridge; its entire
prefix and all three function texts remain exact. It binds27 sources/31 files,
the generated library pair and authenticated prior raw. Retained controls pin
five original R0758 records/logs and preserve all fifteen original falsifiers,
including semantic raw-pin refreshes. Both bounded commands pass without the old
library catalog and record native_qualification:false. Sealing, run before
observer setup, qualification, closure and final join authenticate checked
library/map/producers plus independent PG archive/registry custody. Existing
banks/attempts remain immutable; missing custody refuses. No new native result
or full historical replay follows. The native preparation below is historical.

Its first launch returns 1 (`2ab882`) before Cargo: the copied runner expects a
local `source_identity.json`, while the first seal only binds the original
source-check report. Every source, bank, control, raw and actual tool receipt
is preserved in `target/peer_adjud_r0759/repair/rust_attempt1/` and
`target/peer_adjud_r0759/repair/rust_controls_attempt1/`. Native failure closure
and exact file/hash preservation pass. Only seal changes: it now copies and
binds the exact source proof locally. The inverse matches the retained V1,
the three copied functions remain exact, and all 15 controls pass again.

Corrected seal `a11ab7` binds 521 inputs, 22 archives and 79 provenance pins in
139,247 bytes, SHA256
`79a8662e7d89f931ffd8577f5e21e79c3b0d2da7b9c21e871df754734e35de1d`.
A preflight confirms the local prerequisite is exact and sealed. Native Rust
session 64829 starts as `5bddd8` at 07:59:40.259081Z, driver 64415, initial Cargo
64418. Strict server all-target lint returns 0 at 10:31:55.872396Z after
9,135.616 seconds (`39a64f`/`63233c` progress records). Its exact command is
`cargo clippy --locked -p reasonbraid-server --all-targets -- -D warnings`.
The complete warning-free raw is 652 bytes, SHA256
`9aff8b79dd1bec6fdad7a25b0f733bb9964c455302068e1015516499f536cb76`.
Library Cargo 78902 starts at 10:31:55.889698Z and returns 0 at
10:47:52.253259Z. Its 24,729-byte raw, SHA256
`c6b4f27d0abd66d22dca292a968a2ac13b857ee1d2bf5dcfbac97205698c0b6b`,
contains exactly 294 passes and the same four ignored tests: all 298 prior
names, zero failures, measured or filtered tests. Compilation takes 13 minutes
47 seconds; tests take 44.23 seconds. Formatting returns 0 with empty raw.

The enclosing native session returns 0 (`63d52c`) at 10:47:53.327749Z, with no
observer errors. The actual tool result is consumed before qualification.
Reader `7e89aa` returns 0 on all 298 exact names and all 15 copied faults over
the actual logs. Closure `271a3f` returns 0: all 2,087 sampled Rust identities
are absent and process/file visibility controls pass. Actual reader and closure
tool results are consumed. Final join `0b1110` returns 0, binding the same 521
inputs, 22 archives and 79 provenance pins to PG's 94 tests/seven records,
source preservation, controls, actual Rust results and both native closures.

This qualifies the bounded caller repair. Adjacent suites and complete current
API reference confirmation remain owned by separate child `.5.3`. The overdue
daily cleanup follows this repair's clean commit before that child activates.

## Live-document containment

The same 1,174-byte completion entry is inserted once in each live ledger;
removing it restores the predecessor's DEV_NOTES and LIVE_STATUS byte for byte.
The public changelog tool performs its eighty-third rotation, retiring one
whole record and keeping 40. The independent post-native instrument reconstructs
the complete predecessor from retained prefix and retrieved suffix, authenticates
Git show/cat-file identities, and rejects five copied custody faults.

It independently derives p90 2,477 bytes and median 1,556 over 60 non-rotation
commits. Final changelog size is 70,213 bytes, leaving 25,787 bytes of headroom
against the derived 24,770-byte target. The complete permanent status section
and all 14 macro statuses remain unchanged. Producer:
`docs/tasks/artifacts/peer-collab/adjudication_repair_ledgers.py`, 5,899 bytes,
SHA256 `c39a3fd7c9b7fe38ddc1bd4a46cff9549a22cc4d0ba98ec4c55ea2a73a75ce60`.
This producer is pinned separately; neither native bank is rewritten.

These are stored host/node/open-attempt fixtures. Successful adjudication
records `failed_known` and a reason while leaving the row open for the node's
later handshake. They invoke no provider and apply no node journal. Budget
snapshots cover empty collections for an otherwise unused fixture thread;
they establish no real work reservation or global accounting. Malformed target
IDs remain separately owned by P2 `.34`. No broader release gate is promoted.
Commands: `docs/tasks/artifacts/peer-collab/adjudication-repair.md`.

## Adjacent confirmation — DOC0307

Child `PEER-COLLAB.4.3.2.2.2.3.20.6.4.5.3.1` activates from clean DOC0306,
named source `a60772115f1afa0d672e908bb496a7d088175c52`. Its independent bank
binds 521 runtime inputs, 22 historical archives, 88 provenance files, all 222
files of the preceding adjudication custody and the complete old 1,971-file
API/book artifact. All nine root test sources remain exact from R0757, and
the original committed registry supplies all 220 expected names.

The nine suites are node_enrollment (26), node_channel (60), node_replacement
(2), retirement (34), authority (22), authority_transaction (16), command_api
(46), command_ordering (7) and mcp_write (7). The focused administrative-effects
94/seven records, strict lint, exact library 294+4 and formatting are checked
from their retained raw and source evidence; they are not executed again.
Checked-prune inbox/work retain their separately qualified R0758 scope.

The new collector/closure have exact scope-only inverses to the preceding
qualified instruments. The completion and corruption-control functions are
byte-exact. Preparation0365f0 returns0 on prior real logs and rejects eight
protocol/eight completion corruptions with synthetic framing. An absent actual
result refuses2. This establishes no fresh native test outcome.

Native session64183 starts at 2026-10-25T11:48:37.128136Z and returns0
(`2d4ad9`) at 12:28:58.446356Z, with RB_DEMO0/jobs1/target override unset.
All 220 exact names pass with no failures, ignores, measured/filtered tests or
warnings. All nine complete raw logs occur once in the 146,415-byte outer log,
SHA256 `69a5764d074006f4461b64b399de9f8c9832a47ed858a3085e6a5f86cb8810b3`.
Qualification47a408 returns0 and repeats all16 corruption refusals on the
actual logs. Source, prior custody and old reference remain exact.

Native close0f38d2 returns0: all573 sampled identities absent, positive
process/file visibility, port52133 refuses61 and successful fixture removal by
the public runner. Actual native/reader/closure results are consumed before
final join99926f returns0. The 169,382-byte bank has SHA256
`2f0771e45b02bd53ecc828d6a77d35e6c9097695bf2015bfb1479f2e0b5f8f37`.
This is a sampled-cohort closure, not exhaustive process history.

Complete current reference confirmation remains child `.20.6.4.5.3.2`; the
adjudication parent stays active until it closes. No Rust, runner, schema,
feature, provider, node-journal or release/Internet qualification changes.
Commands and limits: `docs/tasks/artifacts/peer-collab/adjudication-adjacent.md`.

DOC0307's public eighty-fourth changelog rotation retires one complete record
and keeps41 including its separate939-byte entry. Independent009a0c returns0:
Git show/cat-file reconstruct all71141 predecessor bytes from67500 retained
and3641 retired bytes; five copied faults refuse. Final69966 bytes leave26034
headroom above the24770 target re-derived from60 non-rotation deltas (p902477,
median1556). All three own entries and the complete permanent14-status section
remain exact. The post-native ledger instrument is separately pinned and does
not alter the native bank: `adjudication_adjacent_ledgers.py`,5917 bytes,
SHA256 `0d15a26d7abd1ee5543fe721784306ba99b11789e62179647bb41df5eec26f31`.

## Reference preparation and recovery — DOC0308

Parent `PEER-COLLAB.4.3.2.2.2.3.20.6.4.5.3.2` is split into preparation child
`.3.2.1` / DOC0308 and final native confirmation child `.3.2.2` / DOC0309.
This checkpoint commits verified setup before another long build. It does not
close the reference or node-writer parents.

Named predecessor6d1ad924 supplies all521 code inputs and22 historical archives.
The49 publication inputs have only three declared deltas: an Annex note about
private caller-coordination source, authority reference-method wording and the
derived book index. The first two have exact Git inverses; the public page
generator derives the index. Cargo's nine libraries match tracked roots.
There is no Rust, xtask interface, feature, visibility or public SDK change.

The initial bank binds97 provenance files,290 prior evidence files and both
complete old1971-file reference attempts. Existing API1890/standalone book82
files are copied before public refresh. Old cached caller source fails the
new freshness predicate. Ten graph/navigation, eight prune semantic/scope and
nine caller-source/private-item corruptions refuse. Raw custody separately
rejects symlinks, FIFOs and non-directory roots before reading. Two coverage
faults remove a type link or choose another existing type: ordinary target
navigation accepts them while per-page file-target coverage refuses.

The first preparer returns1/a61af9 before output creation because the reused
HTML manifest rejects checkout paths in raw logs. All four V1 sources/logs/
actual results remain retained. Only raw sampling changes to a same-volume
regular-file walk/rg census, with three refusal controls; exact inverse5739f0
reconstructs V1. Retryf5d9fc returns0. An auxiliary link driver initially uses
a published API root whose backlink needs the book context; its failed log
and actual1 remain. Correcting only the supplied current input to source files
returns0/f7dbbb, without changing the tracked predicate.

Public make docs starts2026-10-25T12:56:16.727013Z and its real child exits0 at
14:04:56.414714Z. The complete2286-byte raw has SHA256
`ada7f7b0bb167f654c2c3f993528b9f19df1a974efdcb4760a63a2fe2fcdab38`.
However, a daemon restart makes session35241 inaccessible while native driver
54043, make54049 and shell54042 remain live. The original outer tool exit is
unknown and no success receipt is invented. This is an observed transport/
completion-evidence gap; it does not establish an implementation cause inside
the daemon. P2 `PEER-COLLAB.4.3.2.2.2.3.36` owns a bounded durable-supervision
repair after the P1 caller work and malformed-ID qualification, before optional
xtask migrations. No other repository or daemon is amended.

A separately pinned recovery observer waits for the original identities to
leave, preserves actual public-child status/full artifact and checks native
visibility and lock release. Observer21897 consumes0/7711b4: all842 sampled
identities and the three original roots are absent; process/file controls pass
and the writer lock is absent. Its receipt explicitly retains outer exit=null
and does not qualify the lost original outer result. All11 preflight files are
copied with matching source/copy manifests (44152e0).

Replay preparation1 returns0/9d2214 but integrityec8cbc returns1: its output log
was mistakenly redirected inside the frozen original corpus, pinned empty and
then printed172 bytes. Independent6e3e4a finds precisely that one mismatch.
Preserve the complete3864-file preparation by same-volume rename and retain
its bank, before copies, controls, raw and actual receipts. Only the exact
unused sentinel/two single-file probes are copied and retired, with identities
and hashes rechecked; full source/book return to the first artifact (0a6ed90).
Retry output goes outside the protected root. No predicate or source changes.

Corrected preparation87816 consumes0/193aaa. Its3689118-byte bank has SHA256
`f23bcb7a90e7516762e845bd2cc68d58ddf4489956b45732e5c459cd31585ef0`.
All521 code/49 publication/22 archive identities remain exact. It binds98 native
provenance files,8144 protected files and three complete prior artifacts. Five
copied code/publication/archive/producer/original-outer-status faults refuse.
The adapter changes only frozen readers' output directories and final-mode
arguments. Original four producers and first bank remain immutable.

Separate post-native preparation readerfe96ec returns0 on the actual preserved
first artifact: source1890/publication1891/book1971 files, nine libraries,
29867 valid local references, all29 copied graph/source/link faults and exact
preflight custody. It verifies current caller route/error-conversion source
and absence of private error/writer item pages. The unchanged main reader
still refuses2 without fresh actual metadata in the replay namespace.
This establishes preparation/readers and the retained child/artifact/closure;
it is no original outer success or fresh native confirmation.

That post-native reader is separately pinned, not retroactively inserted into
either native bank: `adjudication_reference_preparation_checks.py`,5240 bytes,
SHA256 `74596ad422db636d5b8df9b134d0ecd9995f271e6bfa9e8e49f549e5d5b6471c`.
Current commands, preservation and scope limits are in
`docs/tasks/artifacts/peer-collab/adjudication-reference.md`. The fresh native
run/actual tool result/full graph/source/coverage/control/native closure join
remains DOC0309. There is no all-fragment/browser/remote URL, deployment,
provider, node-journal or release/Internet qualification change.

## Complete current reference — DOC0309

The final child runs from clean committed preparation6aabf3f3, through the
unchanged public make docs adapter and the same sealed source/publication bank.
Fresh native65979 starts2026-10-25T14:32:09.793518Z and consumes0/3a2aba,
finishing14:36:42.306201Z. The nine-library Cargo stage reports4m19s; complete
command elapsed272.518s includes publication. Its full1813-byte raw has SHA256
`7c3e467695eaa59043fd84b8f9dfe59f519251c918d78eef7319002f8adc692f`.

Actual reader94fa97 returns0: complete source1890/publication1891/book1971,
nine libraries and29867 valid local file targets. All ten graph/navigation,
eight prune semantic/scope, nine caller-source/private-item and two link
coverage corruptions refuse. The prior per-page/file-target coverage remains
intact. Adjudication's route/budget/Shared/fresh checks and error conversion
appear in generated source, while the private error and writer have no item
pages. This is no new SDK or HTTP execution.

Native close3dc364 returns0: all70 sampled identities absent, process/file
visibility positive and writer lock released. Actual native/reader/closure
results are consumed separately. Final974999 returns0 and joins the same
521 code/49 publication/22 archive/98 provenance identities,8144 protected
files, three complete prior artifacts, raw/manifests and all controls/closure.
The951488-byte full manifest has SHA256
`e5f2bc84b008593ed425576c079b568e8547795a1138d32c6aa744a9e2652994`.
Original outer status remains null; neither first nor failed preparation
records are relabeled. Native bankf23bcb7a stays immutable.

The complete combined artifact is refreshed; its already accurate narrative
source was committed in DOC0308 and is unchanged during this confirmation.
The node-writer branch20.6 closes on its individual bounded children, including
DOC0307's separate adjacent220 and R0759's focused94/seven records/strict/
library294+4/fmt. No aggregate new runtime execution, all-fragment/browser,
remote URL, deployment, provider or release/Internet qualification follows.
The director's disk-note review PEER-COLLAB.4.3.2.2.2.3.37 takes the next clean
checkpoint before profile20.7 and any new heavy build/CI. The P2 durable-exit
owner36 and compiler-delay owner16 remain separate. Commands and limits remain
in `docs/tasks/artifacts/peer-collab/adjudication-reference.md`.

DOC0309's eighty-fifth public changelog rotation retires one complete record
and keeps42. Independente88141 returns0: Git show/cat-file reconstruct all70986
predecessor bytes from67539 retained and3447 retired; five copied faults refuse.
Final70009 bytes leave25991 headroom above24770, re-derived from60 non-rotation
deltas (p902477/median1556). All three941-byte own entries and complete permanent
14-status block remain exact. The separately pinned post-native producer is
`adjudication_reference_confirmation_ledgers.py`,5917 bytes, SHA256
`fe1c9b0cfcd5417fa43048a05ed92e63564a532ce0d8fe65bb182cca1212ec39`.
It does not alter either native evidence bank.
