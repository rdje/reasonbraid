# DEV_NOTES.md

## 2026-10-04 — Protect offered work before receipts (`PEER-COLLAB.4.3.2.2.2.3.6.2.2`)

`REASONBRAID-REPAIR-0720`.

- Commit hooks correctly refused prose-only acceptance evidence and three
  renamed registry readers. Ticked boxes now cite actual results. Re-adjudicate
  own-node profile/certificate reads under their existing canonical verdicts;
  exact census31 remains31, only replay→replay_prefix_in_tx labels move, no
  table/derivation/predicate-marker or disclosure change. Restating corpus
  checked; baseline refresh owned by this offer leaf, no gate bypass.
- R0719 qualified a failed dispatch leaving an unmeasured active hold that could
  be re-lent after expiry. Protect potentially consumed allowance before an
  offer can reach either older or current nodes: durable potentially_consumed_at
  commits with offered_at, while replay preserves first stamps. Shared holding
  predicate covers admission/breakers/inspection; optional marker is shown
  without a usage/unknown-outcome fiction. Unoffered expiry still frees holds.
- Canonical Exclusive guards resolve actual inbox/card-import local/origin
  scopes before stable ceiling/inbox/reservation locks. Shared administration
  previously locks inbox before ceiling, so guards prevent inverted row order.
  Fresh database time follows waits; wake/authority/credential/role/reservation
  bindings are rechecked. Eight-tenant cursor prefixes never skip deferred work;
  commit uncertainty returns no commands and does not infer rollback.
- Migration127 backfills only bound active existing offers, including expired
  and quarantined rows, with a creation-date floor for replaced references.
  Legacy missing offers are not fabricated. Public role_execution retains its
  object/columns and uses statement-time expiry. Actual before127 cached-BEGIN
  resolution and post127 refusal, field fidelity and idempotence pass.
- Seven PG suites137pass/0fail/0ignored/0filtered: work28/channel60/budget14/
  upgrade13/ordering7/cards9/federation6. Eleven new controls and strengthened
  settled-invite withholding/distinct revision fold pass. Final worker rerun28
  passes after a named test row replaces its complex tuple. Strict Core/Server
  all-target lint --locked -- -D warnings0; Core budget7pass/79filtered and full
  Server library293pass/4declared ignores. Public schema writer changes exactly
  one expiry description; all constraints and14frozen5 schemas unchanged.
- Failed borrowed-ID compilation, old replay expectation, incomplete upgrade
  fixture, tuple lint and stale schema-description results/logs/input banks
  retained; each repaired without relaxing checks. Final366 source/book/schema
  pins match. Successful clusters removed; native absent52531/69421 and closed
  54718/56416 independently observed. No jobs remain. Book explains retention,
  operator inspection, migration limits and prefix behavior; channel6/SDK1 stay.
- Native test sample corrects the no-harness inference: all601 test-thread hits
  in actual ApiState/Fetcher native-trust setup,597/601 certificate-worker hits
  at directory enumeration. No directory identity/full-span/kernel-cause claim.
  Setup repair .3.8 follows central receipt/journal before host .3.2; separate
  compiler760 loader samples retained. Next .3.7 qualifies guarded recruitment
  helper time, then late receipts .6.2.3.1, typed report .6.2.3.2 and atomic
  failure/event journal .6.2.4. Synthetic evidence, no live spend authority.
  Promoted: docs/decisions/2026-10-04_offered-work-retains-central-allowance.md.

## 2026-10-04 — Trace ordinary failure into central expiry (`PEER-COLLAB.4.3.2.2.2.3.6.2.1`)

`REASONBRAID-REPAIR-0719`.

- Real worker/SQLite/disposable PG with synthetic output then reason-only failure:
  dispatch1, failed_known1, no initial event/contribution, next-tick terminal
  dead letter1. Server active/usageNULL/unknownStampNULL. Public admission of
  full ceiling(10calls/10000in/10000out/600s) denied expires-1s, accepted expires+1s;
  supplied ledger clock only. Existing25 controls pass, desired-denial alone
  fails rc101/0ignored;25.16s compile/48.78s execution. Root: failure emits no
  usage, terminal dead letter is not unknown stamp, expired unstamped row lends
  again. R0718 local in-memory charge does not replace durable central accounting.
- First invalid instrumentation cancelled before execution rc130; next25pass/
  formatter StripPrefixError rc101, repaired with public runtime repository_root.
  All logs/inputs/failed private journals retained; supervisors stopped/endpoints
  closed. Compiler26m33s on earlier run; diagnostic rc255/1 children exited,
  no sample or exact kernel-cause claim. Later controls clear PG tables: retained
  clusters are not frozen ordinary-failure ledger snapshots. Original module
  exact restoration and strict lint/book/pages/path/ledger verification owned here.
- Correct book's already-stamped hold lapse claim; actual operator verdict
  controls pass release/full settlement. Next protect possibly consumed work
  before offering including old/lost-receipt nodes, then authoritative report
  channel7 with frozen6 served unchanged (ADR-036), then atomic failure/event
  SQLite journal and replay without provider retry. Production repair remains
  pending; no live provider/cost/deployment qualification.
- Strict all-target server lint rc0/38m06s on frozen instrument, then exact
  original135546-byte module restored; no net Rust/Cargo changes. Fmt/book/pages/
  paths/ledger gates pass. LIVE runway601 < p90 853 required rotation34:8 retired/
  67 kept, full old bodies verified in HEAD/table bytes exact, threshold55000
  unchanged. Correct default footer owner to this executing leaf only; all
  before/after evidence in final proof. Late receipt after reservation replacement
  is a source-derived risk, runtime qualification/repair owned .6.2.3.1.
  Promoted: docs/decisions/2026-10-04_ordinary-failure-outlives-central-accounting.md.

## 2026-10-04 — Separate failure proof from token use (`PEER-COLLAB.4.3.2.2.2.3.6.1`)

`REASONBRAID-REPAIR-0718`.

- Both supervisor failure arms settled unknown tokens without the held fallback;
  local subtraction left token spend zero. Three unchanged-code direct/lookup/
  output-overflow controls reproduce(0,0) versus held(5000,5000), rc101. SDK1
  carries reason only; no live billing is observed. Keep failed verdict and
  absent receipt, share dispatched_charge(None,hold,elapsed), charge one call
  and measured elapsed time; core arithmetic unchanged/false rustdoc corrected.
- All10 budget controls pass, including pre-dispatch unused release/next-reserve
  availability and refusal to re-lend failed token use. Full node+core suite
  consumed0/248pass/0fail/26blocks, inputs stable. Five default-ignored entries:
  manual schema writer, fixture doctest, parent-exercised publication child hook,
  two paid live controls unrun/owned .4.3.4. Strict node/core clippy --all-targets
  --locked -- -D warnings consumed0/6m58s; fmt/book/pages/docpaths/ledger pass.
- Retain2448B baseline log, exact-hash reconstructed19234B baseline tests, three
  private failed journal fixtures/eight regular files, final24441B test log and
  394B lint log under target/peer_harness_failed_charge_ final proof. Native
  sample consumed0/84dlopen-mapSegments-fcntl samples; exact kernel cause not
  established, no restart/bypass. Compile baseline19m00s/tests0.08s; final compile
  5m07s. Book separates local charging/operator adjudication and pending central
  ordinary failure settlement; .6.2 is next before host receipt admission.
  Promoted: docs/decisions/2026-10-04_failed-results-do-not-prove-zero-token-use.md.

## 2026-10-04 — Keep lifecycle assertions ahead of guard closure (`PEER-COLLAB.4.3.2.2.2.3.5.2`)

`REASONBRAID-REPAIR-0717`.

- Source census finds three external kill blocks targeting recorded PIDs. Adopt
  qualified per-attempt FIFO guards; abandonment must reap before guard Drop,
  shared-operation first Drop must reap only first and leave second live, then
  adapter cancel/stream drain must reap second before either endpoint closes.
  Remove two unused abandonment branches, preserve all other static stub cases.
- Five-second PID readers and synthetic silent-stream control settle through a
  consumed Tokio task. Actual catch_unwind guard cleanup with adapter handle live
  proves EOF/stream end/reaping and intentionally retains one private panic FIFO;
  all ordinary lifetime fixtures remove themselves. Native lifecycle controls
  pass (Claude14/Codex24); all95 adapter tests pass/0fail0ignored, stale kill stderr absent. Strict final adapter
  clippy --all-targets -- -D warnings/fmt/book/pages/docpaths pass, no SDK/production
  adapter/package change. Final book is frozen before the full-suite compile.
- Diff caught an overbroad case edit before runtime testing; incorrect9282B
  candidate/first lint log retained. Restore exact HEAD cases and remove only13
  abandonment lines; repair neighboring comment. A misplaced process-helper
  comment is moved to its prompt test; final lint verifies final source.
  Promoted: docs/decisions/2026-10-04_lifecycle-tests-retire-stale-PID-signals.md.

## 2026-10-04 — Give test cleanup its own endpoint (`PEER-COLLAB.4.3.2.2.2.3.5.1`)

`REASONBRAID-REPAIR-0716`.

- Existing abandonment stubs busy-loop forever; numeric-PID fallback removal
  needs independent cleanup. Add private held RDWR FIFO/opt-in shell builtin read,
  ready PID only after read-end open, EOF event/exit0 when test endpoint closes.
  Fixture checks runtime root/same volume/private family/inode; closes endpoint
  before success cleanup or panic retention. Shared static stub write order stays.
- Native blocking RDWR/read-ready/EOF proof consumes two monitored children and
  controller, retains2479B receipt. Three actual Rust closure/Drop controls prove
  live-before/reaped-after with adapter handle retained; all93 adapter tests pass
  with native process observation, no fail/ignored. Successful FIFO family empty.
- Initial import/store API prototype failures retained; first lint E0432 needs
  core test-support dev feature, repaired using established node pattern. Strict
  adapter clippy --all-targets -- -D warnings/fmt/book/pages/docpaths pass. No new
  package/production adapter/SDK version change. Legacy kill blocks still present,
  separately owned .5.2, including bounded PID startup and unwind qualification.
  Final book bindings10pass. Lossless29th rotation retires32/keeps74 records;
  derived runway restored and stale active-index future clauses reconciled.
  Promoted: docs/decisions/2026-10-04_test-lifetime-pipes-own-failure-cleanup.md.

## 2026-10-04 — Keep malformed output usage at its reservation (`PEER-COLLAB.4.3.2.2.2.3.1`)

`REASONBRAID-REPAIR-0715`.

- Actual unchanged public Adapter normalizer baseline: five controls/two passed/
  three failed, rc101; input -1 preserved, output10/reasoning -5 becomes5, maximum
  signed output+1 panics in debug. Present invalid reasoning previously defaulted
  to zero; source root is unrestricted as_i64/unwrap_or/unchecked addition.
- Filter nonnegative representable counts, distinguish absent extra reasoning
  from invalid presence, checked_add. Invalid output stays unknown so existing
  supervisor settlement keeps its hold; known input/valid sum/zero/maxima survive.
  SDK_VERSION1/types preserved, no new provider receipt semantics or money claim.
- Final90 adapter tests/zero fail or ignored/strict clippy/formatting/book/pages/
  docpaths pass. Initial85pass/five denied-ps failures retained; unchanged native
  process observation rerun verifies lifecycle assertions. Redundant stale-PID
  test cleanup discovered/source-rooted and owned next as .3.5. Preserve baseline and public OS sample/counters locating the
  procedural-macro dlopen/segment validation wait; no restart or policy bypass.
  Book adds receipt examples and reservation effect, host response admission next.
  Promoted: docs/decisions/2026-10-04_codex-invalid-usage-preserves-the-hold.md.

## 2026-10-04 — Consume actual credential TLS failures (`PEER-COLLAB.4.3.2.2.2.2.3.2.2.3.2`)

`REASONBRAID-REPAIR-0714`.

- Extend fixed shared server with closed TLS version/private material/fresh paired
  arrival-release Events; add post-HTTP disconnect classification. Generate three
  synthetic TLS material sets/query runtime before typed input/key handoff.
- Native trusted positive168B POST/six-event2024B passes. Untrusted CA/name exit60
  and TLS1.2-only exit35 makeHTTP0. Active cancel and actual150ms deadline reach
  matching POST/hold response then stop-15/zero data; all actual cleanup consumed.
- Seven pre-child port/cancel/expired/body/CA/key/profile replacements start0
  children; four original/replacement pairs equalbytes/distinctinodes retained,
  fresh snapshots isolate later cases. Source bytes unchanged/FDs and controller/
  server threads closed; ten children/three fixture POSTs, private diagnostics only.
- Seven new/103 controls/current source readback/22 predicate refusals/book pass,
  CLIstderr0. Close local input/config/key/TLS fixture parents with stated limits;
  host accounting/spend/journal next, no real key/provider/VM/production/launch.
  Earlier book sections now describe completed local integrations accurately,
  replacing obsolete forthcoming/next language while preserving primitive limits.
  Promoted: docs/decisions/2026-10-04_credential-TLS-lifecycle-consumes-failed-attempts.md.

## 2026-10-04 — Prove private reflection refusal through the actual producer (`PEER-COLLAB.4.3.2.2.2.2.3.2.2.3.1`)

`REASONBRAID-REPAIR-0713`.

- Extend shared fixed fixture server with closed response-case set; unknown case
  refuses before TLS/server. Repeatable matrix feeds unchanged actual monitored
  transport/held inputs/anonymous stdin to private response admission.
- One positive2024B/six events and nine raw/escaped value/key/status500/type/
  redirect302/duplicate/partial/oversize cases each make one exact171B POST with
  Authorization/TLS1.3. Nine refuse coarse/no accepted data/no follow or retry;
  oversize actual output_limit/-15/partial retains16384 and observes16385 bytes.
- Twelve children/all groups/pipes/FDs/server threads consumed, source bytes
  unchanged/no header or raw response file/stderr0. Seven new/96 controls/final
  focused7/current private proof/25 predicate refusals/book pass. Reflected raw
  output only in trusted memory, no public hash/ID/usage/spend/auth/production/
  VM/launch claim; actual trust/cancel/deadline/identity remains next owner.
  Promoted: docs/decisions/2026-10-04_actual-TLS-response-refusals-keep-reflection-private.md.

## 2026-10-04 — Carry protected stdin through actual TLS admission (`PEER-COLLAB.4.3.2.2.2.2.3.2.2.2`)

`REASONBRAID-REPAIR-0712`.

- Fixed32-argument loopback-only wrapper checks held body/CA complete bytes and
  names, rewinds private descriptors, uses checked synthetic lease/anonymous
  stdin and constructor-bound native provider runtime query before dispatch.
- Actual engine output is privately filtered only after consumed child/resource/
  input evidence; no raw bytes on refusal or automatic ambiguity retry. Diagnostic
  retains scopes during pending cleanup for all children, defers interruption.
- One actual169B POST/TLS1.3/Authorization/six-event2024B response/2068B combined
  output qualifies, three children/groups/pipes/descriptors/threads consumed,
  source bytes unchanged/no header file/stderr0. Eleven new/89 controls/current
  private proof/15 predicate refusals/book pass; first flat-import loader failure
  retained/corrected. Commit scanner resource-prose false match retained and
  wording repaired without allowlist; unchanged scanner passes. System trust/
  production/provider usage/spend/launch false.
  Promoted: docs/decisions/2026-10-04_fixed-credential-TLS-producer-keeps-output-private.md.

## 2026-10-04 — Bound provider data before any guest handoff (`PEER-COLLAB.4.3.2.2.2.2.3.2.2.1`)

`REASONBRAID-REPAIR-0711`.

- New AcceptedStream checks exact held key/request/profile before/after bounded
  stdout/metadata/diagnostic, complete child evidence, HTTP200/verify0/no redirects/
  event-stream type and measured single-data-line SSE/JSON tree/type subset.
- Raw plus decoded JSON keys/values detect exact key/Unicode-escaped reflections;
  coarse refusals/private repr/count receipt and copied event snapshots preserve
  safe original bytes. Unsupported/partial/deep/oversize/unknown cleanup refuse.
- Nine new/55 controls and private native six-event2024B/eight-refusal/source/FD
  readback pass; child evidence is synthetic/actual children0/HTTP0/provider0/VM0.
  Not every event payload/API schema or ID/usage/spend semantics, no public hash.
  Actual TLS producer/authority integration next; book/live/task align, all jobs done.
  Promoted: docs/decisions/2026-10-04_provider-response-filter-is-private-data-admission.md.

## 2026-10-04 — Keep credential stdin owned through monitored cleanup (`PEER-COLLAB.4.3.2.2.2.2.3.2.1`)

`REASONBRAID-REPAIR-0710`.

- New anonymous pipe takes checked exact lease, nonblocking positive writes
  <=1024B before child, closes writer, binds FIFO/read-only/CLOEXEC identity.
  Native PIPE_BUF512; maximum-key header exceeds it without atomicity assumption.
- Private _run seam refuses source+asset/wrong/closed/cancel mismatch/long-worker
  before Popen; public wrappers/VM policy unchanged. Native synthetic76B stdin,
  key FD absent/argv/env redacted/one monitored child reaped/four refusals pass.
- First inline regex newline compile error and incorrect broad module invocation
  retained/corrected; pure header_valid=1 dict-equality admission repaired to exact
  bool/schema/guard/cleanup checks. Nine new/57 controls/private current proof/
  book pass; no header file/source key unchanged/FDs closed/stderr0, no wipe claim.
  Raw private child output still requires forthcoming TLS reflection filter.
  Promoted: docs/decisions/2026-10-04_credential-stdin-is-an-owned-anonymous-pipe.md.

## 2026-10-04 — Require physical TLS minimum and trust controls (`PEER-COLLAB.4.3.2.2.2.2.3.1`)

`REASONBRAID-REPAIR-0709`.

- Public OS curl8.7.1 backend/flag matrix corrects premature SecureTransport
  attribution: default LibreSSL3.3.6 negotiatesTLS1.3 but --tlsv1.3 returns4.
  Dropping minimum permitsTLS1.2 despite max1.3. Preserve exact failure matrix;
  no internal build/library cause inferred or required policy weakened.
- Add distinct held provider-curl PATH role; installed8.22.0/OpenSSL3.6.4 passes
  actual matching fixture CA/TLS1.3, system trust60/hostname60/TLS1.2-only35 and
  one302/no follow. Two fixture POSTs/no API key/provider/VM; production false.
- Fix unsupported compact curl syntax and expected pre-HTTP disconnect logging;
  final two counted disconnects/zero unknown handler errors/stderr0. Eleven new/
  59 controls/current immutable11233B receipt/private readback/book pass; nine
  public children/FDs/pipes/server threads consumed, no hard/peak/tree claims.
- Required standing changelog rotation retires16/keeps120 to85546B/10454B
  headroom against derived10180B target; independent frozen Git/body/hash proof
  preserves all119 predecessor records still kept and reachable retired chain.
  Promoted: docs/decisions/2026-10-04_curl-tls-negotiation-does-not-prove-a-minimum.md.

## 2026-10-04 — Bind a redacted credential lease to admitted input (`PEER-COLLAB.4.3.2.2.2.2.2.2`)

`REASONBRAID-REPAIR-0708`.

- New ValidatedRequest binds exact profile and admitted bounded broker bytes;
  credential lease validates deadline/cancel before key open, then private1024B
  exact versioned envelope, held/named metadata, reflection and recheck lifecycle.
- Native synthetic key/input-before-creation/absent-key pre-cancel/cursor/read-only
  FD/stdin-only fixed child/reaped/equal-byte replacement refusal all pass. Fresh
  private readback preserves both files; receipts/repr/error redact, no key hash.
  Close drops reference/closes FD; memory zeroization explicitly false.
- Nine new/39 affected controls/book pass; actual TLS and trusted spend/revocation
  remain separate. Valid input is not authorization and API-key kind is intent.
  Promoted: docs/decisions/2026-10-04_credential-lease-holds-identity-without-granting-spend.md.

## 2026-10-04 — Hold operator configuration without reading credentials (`PEER-COLLAB.4.3.2.2.2.2.2.1`)

`REASONBRAID-REPAIR-0707`.

- New private4096B profile snapshot binds held/named metadata and parent paths,
  exact canonical HTTPS/DNS/443/Responses/TLS1.3/system-trust intent and reference.
  No key read/HTTP/VM; absent-key native profile481B/same-byte different inode
  refusal/closed FD/current CLI and fixed redacted missing-file failure agree.
- Pure public OS census roots127.1/0x7f.1 acceptance as legacy numeric addresses;
  alphabetic initial final DNS label repairs grammar, no DNS/connect claim.
  Eight new/30 controls/private ACL and current proof pass, all jobs consumed/book aligned.
- JIT credential lease then actual TLS/trust/redirect/reflection remain owned;
  configuration intent never promotes transport/production/node/spend/launch.
  Promoted: docs/decisions/2026-10-04_provider-configuration-intent-does-not-read-a-key.md.

## 2026-10-04 — Validate nested provider data before transport (`PEER-COLLAB.4.3.2.2.2.2.1`)

`REASONBRAID-REPAIR-0706`.

- Pure native census reproduces list-only broker acceptance of file_url/image_url/
  mcp_call; no network/key read. Bounded typed text/function/reasoning/item/schema/
  option visitor repairs gap before reflection/call charging/_transfer.
- Literal URL text and two actual29389B Codex request bodies remain byte-identical;
  fresh actual guest passes all8 physical/one synthetic POST/200+403+403/cleanup.
  Explicit stateless opaque reasoning subset, no stored/remote references or full
  JSON Schema/API claim.7new/85 affected controls and current source proofs pass.
- Book/live/task/current records align; protected operator endpoint/credential/TLS
  next, production authority false. All jobs consumed.
  Promoted: docs/decisions/2026-10-04_provider-fetch-inputs-refuse-before-dispatch.md.

## 2026-10-04 — Cancel only after the actual provider arrives (`PEER-COLLAB.4.3.2.2.2.1.3.3.2.2`)

`REASONBRAID-REPAIR-0705`.

- Fixed typed10s synthetic response gate and observer ordering prove unpaused
  guest reaches admitted POST before cancellation. No completed turn/response,
  one retained call charge,2848B partial console; final CPU/peak/tree unknown.
- Native missing/mode channel and pre-cancelled admission refuse before VM child.
  Current source/artifact/refusal judge and fresh full pins/zero source disk agree;
  every VM/curl/server/observer/channel resource consumed.5new/78 controls pass.
  Retain direct-API fixture framing failure; corrected JSON fixture/native unaffected.
- Book/live/task close diagnostic parents, production TLS/auth/input next.
  Promoted: docs/decisions/2026-10-04_active-guest-cancellation-retains-the-admitted-call.md.

## 2026-10-04 — Repair actual boot filename and serial assumptions (`PEER-COLLAB.4.3.2.2.2.1.3.3.2.1`)

`REASONBRAID-REPAIR-0704`.

- Paused five-FD startup never verified Linux. Unpaused descriptor paths silently
  hit CPU30.01346225s guard. OS size hypothesis falsified; shared cursor observed,
  same pinned regular-name transport boots. Current3 driver/disk FDs plus held/
  named/full-byte checks; exact internal QEMU sequence uninspected.
- Eight physical metadata/proc/Codex positives and one synthetic POST/200+403+403,
  host-canary/config/endpoint controls qualify. Serial CRLF parser fixed; same
  native run rejudged with fixed configuration/source/lifecycle authority checks.
-5new/73 affected controls pass/zero skips; full fresh source and original1GiB
  zero-disk proofs match, all jobs consumed/book pass. No production promotion.
  Promoted: docs/decisions/2026-10-04_prepared-guest-boot-needs-independent-file-opens.md.

## 2026-10-04 — Supply both public disk access modes (`PEER-COLLAB.4.3.2.2.2.1.3.3.1`)

- Native QEMU fdset asks flags0x0 but only RDWR disk FD supplied; bind same inode
  RDONLY/RDWR pair, five image FDs/no directories. Source artifact disk unchanged.
- Separate fixed diagnostic sampled CPU30s/current3GiB/wall45s/log64KiB policy,
  configured guest2GiB/1CPU, private engine seam; public preparation bounds intact.
  Native paused cancellation exits0 gracefully; judge negative-exit assumption
  corrected, final CPU remains unknown. Same run rejudged/full pins rehashed.
- Nine new/65 controls pass after retained misspelled-module failure; native
  children reaped/all jobs consumed/book pass. Full guest remains next.
  Promoted: docs/decisions/2026-10-04_qemu-disk-fdsets-need-both-access-modes.md.

## 2026-10-04 — Verify complete artifact bytes (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.4`)

- Fixed eight private inputs verify before output; trusted Program reconstructed,
  six exact reservations hold generated newc/gzip/copies/zero sparse disk.
  Cancellation/late pins/metadata/ceilings retain incomplete gzip before copies.
- Native165604936B gzip/440099040B decoded/all eight pins/independent headers and
  bodies/copies/full1GiB zeros agree. Worker CPU12.017399666s/sampled22577680B;
  hard/peak/tree/physical volume unknown, no VM/provider/launch promotion.
-13new/79 controls pass; final judge adds independent CRC/emission checks and
  same-artifact current qualification, no worker rerun; all jobs consumed.
  Promoted: docs/decisions/2026-10-04_complete-guest-artifacts-have-independent-byte-proofs.md.

## 2026-10-04 — Bind fixed synthetic program content (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.3`)

- Required nc bridge path was absent from eight-entry policy; owned repair
  admits ninth fixed bridge before any complete image. Shared templates keep
  original six byte hashes and helper names; misplaced docstring import corrected.
- Fixed Program binds immutable metadata/body hashes, literal input/canary files,
  synthetic model/channel flags and protected physical-path/ownership/proc checks.
- Nine new/40 controls/native retained metadata/syntax/book pass, all jobs consumed;
  no physical runtime or production authority. Promoted: docs/decisions/2026-10-04_generated-guest-content-includes-its-http-bridge.md.

## 2026-10-04 — Verify both held private passes (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.2`)

- PreparedSource admits explicit private1GiB pins through full initial hashing,
  then independent consumed count/hash/EOF, metadata/cursor/cancel checks.
  No partial-state rewind; context/constructor failures close descriptors.
- Preserve exact fixed decoded base bytes into reserved raw length, complete
  framing/decoded/consumed source hashes before completion; retain refusals.
- Actual401MB prepared input/raw28.5MB matches private source/parent pins;
  15new/54 controls/native direct worker/book pass, no VM/provider/launch.
  Promoted: docs/decisions/2026-10-04_prepared-inputs-verify-complete-private-passes.md.

## 2026-10-04 — Preserve original binding while prefixing (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.1`)

- Optional fixed prefix requires a canonical source metadata pin before output;
  default tar/APK behavior retained. Source names and destination names compare
  separately, bodies/full-source checks precede trailer.
- Actual401687156B/full output pin and independent transformed/floored datasets
  match parent/public readback. Fixture hardlink-metadata conflict corrected to
  reach intended second-pass check; native first pass succeeds.
- First commit gate refuses LIVE_STATUS runway898<p90 1109; orchestration
  masked the failed precheck with a later status. Await failed hook then rotate
  losslessly:33rd/14 full-record retrievals retired/55 kept/11106B headroom.
  Independent predecessor blob/full records verified, threshold unchanged;
  subsequent checks use independent exit statuses.
- Seven new/62 controls pass; sampled direct worker/four bounded public readers
  consumed, no image/launch authority. Promoted: docs/decisions/2026-10-04_codex-prefix-keeps-source-and-output-bindings-separate.md.

## 2026-10-04 — Validate placement before bytes (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.3.2`)

- Fixed metadata pins/exact overlays and bounded scalar validation precede
  serialization/plans; frozen Entries preserve source metadata and parent order.
- First synthetic size/time positional fixture corrected with named fields;
  native refusal root cause is measured existing root opt, now explicitly bound.
  Nested JSON/serialization allocation guards have negative controls.
- Fourteen new/46 affected controls/actual retained source metadata/census equality
  pass; one-byte generated size fixtures have no content/output authority.
  Promoted: docs/decisions/2026-10-04_guest-placement-binds-metadata-before-output.md.

## 2026-10-04 — Read control counts from captured summaries (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.5.1`)

- DOC-0277 inferred12 controls from prior mixed totals, but its actual focused
  retained log reports8 tests/OK. Commit completed before interruption; no process
  signalled. Own/correct historical claim, parse/hash existing full run.
- Implementation/native Writer/gzip results unchanged; docs/task/book corrected,
  no extra test count manufactured, next placement policy after clean commit.
  Promoted: docs/decisions/2026-10-04_encoder-chunk-policy-is-smaller-than-storage-cap.md.

## 2026-10-04 — Distinguish chosen chunk policy from storage capacity (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.5`)

- Reading actual Writer API exposes a false REPAIR-0697 explanation: global cap
  256 KiB, encoder policy64 KiB; observed65827B fits Writer but encoder splits it.
- Native exact positive/negative API boundaries and derived327971B private rehash
  pass; initial fixture sum corrected by deriving constants, prefix unchanged.
  No implementation/category change; record/book/task corrected, focused/book pass.
  Promoted: docs/decisions/2026-10-04_encoder-chunk-policy-is-smaller-than-storage-cap.md.

## 2026-10-04 — Measure type transitions before overlay policy (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.3.1`)

- Qualified base/root/APK/Codex metadata measure45 overlaps including three
  bin/sbin/lib symlink-to-directory changes; source alias targets establish root
  cause. Plain last-row selection cannot qualify physical extraction semantics.
- Next policy/actual guest regression own exact changes and virtual proc/mounts;
  no host resolution/body extraction. Codex preserves1001 IDs, prefix adds536 B
  and51 fractional timestamp representation choices remain explicit.
- Six new/32 controls/final finite census/book pass, zero child/provider starts;
  initial exploratory APK receipt key corrected to stream before tracked probe.
  Promoted: docs/decisions/2026-10-04_guest-layers-have-three-directory-type-transitions.md.

## 2026-10-04 — Finish gzip only after complete source verification (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.2`)

- Fixed wrapper/raw deflate/private reservation streams bounded chunks, verifies
  exact input/final checkpoint before finish/footer and preserves failure prefixes.
- Actual largest returned block65827 B exceeds chosen64 KiB encoder writes;
  shared Writer allows256 KiB (DOC-0277 correction). Split within
  128 KiB returned-block software ceiling. Track known OS bytes separately from
  complete-chunk hashes/counts and sampled current memory separately from peak.
- Actual pinned base10,229,904 B/output pin/two decoded digest readers agree;
  14new/50 controls/native current judge/book pass, worker consumed. Initial test
  storage-state label corrected to retained-incomplete, no storage change.
- Derived DEV_NOTES27th rotation retires17 predecessor-retrieved records/102 kept;
  independent identity/retrieval and rotation check pass, threshold unchanged.
  Promoted: docs/decisions/2026-10-04_gzip-output-finishes-after-the-input-checkpoint.md.

## 2026-10-04 — Measure base bytes before composing guest paths (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.1`)

- Base307 newc entries/one gzip/private134293B dataset qualify with complete
  source/public decoded digest/all public names/two independently streamed bodies.
- Preserve measured archive identity/trailer fields; do not infer overlap policy.
  Own/fix worker cwd-relative path, oversized private-read limit and late public
  option, retaining every refusal; producer lifecycle now saved before readback.
- Eleven new/55 controls/native current judge/private rehash/book pass; direct
  sampled scope separate from ordinary version query, image/launch false.
  Promoted: docs/decisions/2026-10-04_base-initramfs-is-a-bounded-measured-newc-source.md.

## 2026-10-04 — Bind selected APK output to complete source passes (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.2.3`)

- Optional fixed APK mode reuses held source/finite plan/exact reservation and
  second-pass body comparison; full APK and pin checks precede output trailer.
- Public selected snapshots independently derive geometry/read back every field
  and body digest; three actual private FD hashes and seven OS queries agree.
- Eleven new/98 controls/native consumed/book pass; exact seconds/0 floors,
  resource scopes and failure-prefix/trailer controls recorded.
  Promoted: docs/decisions/2026-10-04_selected-apk-conversion-settles-both-source-passes.md.

## 2026-10-04 — Preserve evidence during due cleanup (`PEER-COLLAB.4.3.2.2.2.1.3.2.4`)

- Existing guard's one eligible project worktree cluster matches frozen device/
  citation/size checks; guarded retire/residue/re-census verify52,665,224 logical
  bytes removed,259 kept/0 retirable and no strays within declared depth2 bases.
- Fixtures0 reducible/3 cited payloads kept; no logs in three Rust directories,
  9112 incremental cache bin files stay. Publisher pins and strict APK producer/
  selected datasets independently reverify, all jobs consumed/book pass.
- Promotion declined: same standing guarded procedure, no new lesson; exact
  evidence target/cleanup_2026-10-04/, latest docs/ARTIFACT_CLEANUP.md overwritten.

## 2026-10-04 — Keep APK effects explicit and verify link targets (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.2.2`)

- Shared strict tar seams preserve default mtime-only behavior; measured APK
  sibling validates local zero time/checksum metadata, settles streamed file/
  literal link hashes and bounds exact section spans before completion.
- First actual three workers refuse checksum on nonregular entries. Prior census
  verified regulars only; separately held-pinned public pass proves ten symlink
  fields hash literal ASCII target, not referent/empty body. Own/repair/retain.
- Actual24 selected entries/18checksums/private datasets equal prior independent
  raw/public data rows. Fourteen new/87 controls/native producer rehash/book pass,
  workers reaped, signatures/image/launch false; selected newc conversion next.
  Promoted: docs/decisions/2026-10-04_apk-selected-data-verifies-body-and-link-checksums.md.

## 2026-10-04 — Hash consumed members, not read-ahead (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.2.1`)

- Framer adds exact consumed prefix and completed half-open member ranges/hashes;
  bounded header/deflate/trailer processing counts known bytes once, poisoned
  later failures retain earlier provisional member proofs without completion.
- Actual three pinned APK declarations match compressed data members incl framing;
  public gzip decoder and separate held slices agree on offsets and both digests.
  Entry datasets/body/section facts remain identical to prior public census.
- Eight new/73 controls/native producer/private rehash/book pass; strict typed
  source-limit checks exposed stale synthetic fixture fields, corrected/retained.
  Three sampled workers consumed, signature/image/launch remain false.
  Promoted: docs/decisions/2026-10-04_apk-datahash-binds-the-complete-compressed-member.md.

## 2026-10-04 — Census signed packages before widening the codec (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.1`)

- Published APK v2 joins three gzip sections into one tar. Actual three ISO-derived
  pinned packages measure 34 logical/68 raw headers, POSIX/local PAX for every
  entry, zero atime/ctime and eight body SHA-1 fields matching streamed bodies.
- Raw/public private datasets agree bytewise and by SHA; source EOF/hash/stamps and
  section containment verify. No host extraction/hook execution/signature claim.
  Declared datahash binding and strict measured semantics remain owned next.
- Three monitored leaders reaped with final CPU, six new/27 affected controls,
  protected producer/dataset re-derivation and book pass. No image/launch promotion.
  Changelog72nd rotation:17 predecessor-verified records retired/115 kept;
  derived runway restored, rotation/check pass.
  Promoted: docs/decisions/2026-10-04_apk-sections-and-checksums-are-format-requirements.md.

## 2026-10-04 — Stream public reader bytes into reservations (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.1`)

- Ordinary monitor retains16KiB combined pipes; file sibling shares its control/
  owned cleanup and admits held pinned stdin plus empty private Writer. stdout
  streams64KiB to disk with a separate stderr ceiling, oversize witness and real
  partial OS writes. Source read total/peak/tree stay unknown, artifact/image false.
- Actual fixed ISO listing/six extents and private hashes pass; kernel/driver equal
  qualified legacy public outputs, nine monitored reader outcomes/version consumed.
  Overflow129observed/0stored and cancellation65536B retain incomplete files/reap.
- Also reproduce/repair observation-plus-uncertain cleanup lost handle (rc130)
  and interrupted TERM leading to reap without final KILL (real trace). Defer
  interruption through owned cleanup, return actual pending handle/cause, and
  attempt final KILL before wait even after interrupted grace. All controls pass.
- Thirteen new/157 controls and eight original native guard regressions pass; prior
  actual newc judge still green, book sync done, APK/initramfs/image semantics next.
  Promoted: docs/decisions/2026-10-04_public-readers-stream-into-private-reserved-files.md.

## 2026-10-04 — Bind output to two complete pinned passes (`PEER-COLLAB.4.3.2.2.2.1.3.2.2.3.2`)

- Held source compressed count/hash/stamps and full gzip/tar EOF verify before
  output; second metadata/body comparison withholds trailer on any mismatch.
  Reserve exact geometry, stream64KiB bodies, fsync private output and independently
  decode published newc fields/links/time/body hashes/EOF/stamps. No body materialisation.
- Native actual extents8727472/401686620B match independently derived public source
  datasets after explicit0/51time floors; seven public reader samples consumed,
  two monitored leaders reaped. Allowed1GiB ceiling differs from actual reservation;
  strict judge/recursive directory selector corrected, old failed evidence retained.
- Fifteen new/144 affected controls pass incl approved synthetic-loopback fixtures;
  book passes, no image/VM/provider/node promotion. Promoted: docs/decisions/2026-10-04_conversion-verifies-the-source-before-and-after-output.md.

## 2026-10-03 — Select representation before writing (`PEER-COLLAB.4.3.2.2.2.1.3.2.2.3.1`)

- Bounded newc metadata plan validates known inode groups/path topology/unsigned
  fields/encoded extent before private streaming; exact-seconds or explicit floor
  chosen upfront. Literal guest links preserved, partial failures poison/retain.
  Source identity/image/launch remain false; kernel time retention unqualified.
- Native620B synthetic fixture recognized by OS public bsdtar3.5.3/libarchive3.7.4:
  numeric mode/uid/gid/nlink, hardlink/guest-absolute symlink and21B body match.
  Four bounded commands consumed,9 new/101 controls/book pass. Wrong hard-coded
  trailer namesize10 measured11/NUL/aligned124 and derived; guessed library
  version corrected from public query, partial OS2B versus0full chunks explicit.
  Failed evidence retained, actual conversion next. Promoted: `docs/decisions/2026-10-03_newc-plans-select-link-groups-and-time-precision.md`.

## 2026-10-03 — Compare every entry independently (`PEER-COLLAB.4.3.2.2.2.1.3.2.2.2.2.2`)

- Independent published-byte tar reader admits measured older GNU/POSIX+local
  mtime subset, preserves exact metadata/literal guest links, bounds provisional
  bodies and source/entry/header/metadata counts; poisoned unknown/truncation/
  checksum/padding/topology/cancel state refuses. Header admission versus512B
  refusal witness explicit, no whole file/archive body or host extraction.
- Four native guarded workers produce bounded private per-entry datasets that
  exactly equal public reference rows:515/54 entries, file bodies8655157/401678403B,
  datasets111592/12625B. Rehash and separate byte comparison verify every field/
  body SHA, native producer equality re-derived;14 new/84 controls/book pass.
- Initial hand-written PAX length corrected after tool measured30B; failed logs
  retained. Current sampled CPU/memory not hard/tree/peak, no VM/provider or launch
  promotion, newc/images next. Promoted: `docs/decisions/2026-10-03_tar-entries-and-bodies-are-bounded-provisional-data.md`.

## 2026-10-03 — Guard the absolute spelling before trimming (`PEER-COLLAB.4.3.2.2.2.1.3.2.2.2.2.1`)

- While preparing strict tar parser, find census rstrip('/') runs before absolute
  check: slash becomes empty/dot, invalidating relative-entry boundary. Own direct
  pure before witness, no host extraction observed. Shared guest paths now check
  absolute spelling first; bounded ASCII/name/depth and normalized-link/root scope.
- Six new/47 controls pass, public USTAR slash-root refuses/relative ./ preserved,
  malformed primitives/surrogate/Git/traversal/depth/host-resolve trap covered.
  Actual two native archive fact snapshots identical to DOC-0272, children reaped,
  stderr0/private producer equality verified. Initial BytesIO fixture corrected
  to actual gzip receipt contract, failed log retained. Book/erratum sync, no
  parser/production promotion. Promoted: `docs/decisions/2026-10-03_absolute-entries-refuse-before-root-normalization.md`.

## 2026-10-03 — A guest link is not a host pathname (`PEER-COLLAB.4.3.2.2.2.1.3.2.2.2.1`)

- Public raw header versus streaming logical census over held pinned distributions:
  Alpine515olderGNU entries,335symlinks; Codex108raw/54logical POSIX headers with
  54local PAX mtime bodies≤28B. No binary numerics/specials/sparse/hardlinks observed.
- Alpine306absolute/26parent-containing links lexically stay within guest root;
  no entries beneath symlinks. Preserve validated literal targets in next parser,
  no host resolution/extraction. Codex401678403file-body bytes reconcile with
  401776640raw archive bytes including framing/padding, independent gzip agrees.
- Two monitored children exit0/reaped/stderr0, bounded metadata/census8new/41
  controls/book pass, private producer equality/reference count/SHA re-derived.
  Strict parser/image/launch false. Promoted: `docs/decisions/2026-10-03_tar-links-belong-to-the-guest-root.md`.

## 2026-10-03 — Verify framing before publishing chunks (`PEER-COLLAB.4.3.2.2.2.1.3.2.2.1`)

- Replace whole-body gzip premise with exact caller-verified extent, 64KiB source/
  output chunks, bounded optional headers/members/expanded bytes, CRC/ISIZE/EOF.
  Later failure permanently poisons reader; known IO/decode bytes count before
  after-call cancellation. Earlier emitted data stays provisional, no refund.
- Actual pinned raw streams8949760/401776640B match independent stdlib count/SHA
  under explicit monitored guards; largest bounded CPU0.728184333s/footprint
  15925752B, current samples only. Four children exit0/reaped/stderr0;13 new/33
  controls/book pass, private producer/report re-derived. Short reads corrected
  fixture assumptions; input extent is trusted, hard/tree/peak remain unknown.
- Tar/newc and assembly/guest regression next, no VM/provider/node promotion.
  Promoted: `docs/decisions/2026-10-03_gzip-chunks-remain-provisional-until-framing-validates.md`.

## 2026-10-03 — Reserve the output before writing it (`PEER-COLLAB.4.3.2.2.2.1.3.2.1`)

- Serial trusted prepared-output set admits finite file/logical-byte reservations
  before exclusive600 creation, private/native ACL checks before bytes/truncate,
  chunk/cursor/metadata checks, synced completion and retained partial failures.
  Sparse length versus successful writes/block allocation/unknown overhead explicit.
- Old private Directory checked Git marker only at opening; synthetic invalid
  late marker still allowed small-file write. Recheck through held descriptor
  on every check; actual project Git root allowed, late nested marker refuses.
  No other Git repository created/amended, point-in-time owner trust unchanged.
- Eight new output/one private-store control plus affected consumers pass51,
  zero skip on Darwin. Actual inherited ACL leaves empty600 file and native ls-le
  confirms ACL retained. Partial write keeps2B, original held parent only receives
  bytes, existing inode/content preserved, independent file/count/total refusals.
  Book builds; archive/image/launch remain due. Promoted:
  `docs/decisions/2026-10-03_prepared-files-reserve-logical-bytes-before-streaming.md`.


## 2026-10-03 — A monitored threshold is not a hard ceiling (`PEER-COLLAB.4.3.2.2.2.1.3.1.2.2.2`)

- Explicit monitored/direct-process admission only on measured Darwin27.0/arm64,
  preloaded API, finite args/CPU/footprint/deadline/interval/output and protected
  work binding. Hard/tree/unsupported/invalid/precancelled demands start no child.
- Native eight-case judge passes: CPU0.2 trips0.218550958; footprint48MiB observes
  92,521,024B, overshoot42,189,376B; TERM-ignore deadline/cancel escalate KILL.
  Missing sensor is deliberate injection, usage remains unknown. No hard claim.
- Retained versus observed output bytes separate, final CPU before reaping,
  peak/tree unknown, stopped total CPU unobserved; CleanupPending preserves
  handle if reaping unconfirmed, control recovers/reaps it. Twenty controls pass,
  independent native calibration/book pass; all nine native children consumed.
  Production remains false. Promoted:
  `docs/decisions/2026-10-03_monitored-guards-state-overshoot-and-refuse-hard-guarantees.md`.


## 2026-10-03 — Keep the group identifier owned until signalling ends (`PEER-COLLAB.4.3.2.2.2.1.3.1.2.2.1`)

- Original shared helper order TERM/wait/KILL/wait releases PID before final
  signal; query/guest/broker/metric consumers also reap early. Synthetic before
  witness owns latent reuse risk, no unrelated native signal observed. Shared
  WNOWAIT observer now signals first/reaps once; already-reaped state refuses.
- Native dead sole-leader group returns EPERM, also outside tool sandbox. Public
  libproc living/zombie count1 control qualifies bounded census; accept only
  exact held zombie plus empty slot, never blanket-ignore EPERM. Five new and
  48 affected controls pass/zero skip; actual five queries/metric calibration pass.
- Initial Popen factory mock invalidated dynamic type checks; retain public type
  separately. Unknown-cleanup fixture now performs real cleanup before injected
  uncertainty. Corrected exact finite-fixture census is empty (first matched
  invoking shell), all test jobs consumed. Book builds. Promoted:
  `docs/decisions/2026-10-03_group-signals-must-precede-leader-reaping.md`.


## 2026-10-03 — Calibrate the counter before guarding (`PEER-COLLAB.4.3.2.2.2.1.3.1.2.1`)

- Initial raw CPU-as-nanoseconds judge refuses; actual Mach125/3 conversion matches
  independent process/rusage clocks. First living marker samples avoid comparing
  late baseline and dead zero footprint. Native final calibration qualifies:
  CPU0.404435s vs0.404002s, held64MiB footprint increase67,174,448B,50samples.
- Six controls pass/zero skip, typed raw conversion/identity/monotone/refusal,
  finite native child reaped and book builds. One failed control incorrectly
  treated a delayed phase marker with later valid done samples as invalid;
  use an unknown marker for the intended malformed-phase falsification.
- Direct-process current counters only; no hard cap, process-tree charge or
  lifetime peak. Supervisor/hard-required refusal owns next. Promoted:
  `docs/decisions/2026-10-03_owned-process-metrics-need-unit-and-liveness-controls.md`.


## 2026-10-03 — A setter is not enforcement (`PEER-COLLAB.4.3.2.2.2.1.3.1.1`)

- Paired actual native controls: memory setup refuses in Python and C ABI/EINVAL22;
  declared CPU1 allows3.2 process seconds with >3.2 rusage, default/unblocked
  signal, no pending SIGXCPU. Native execution and independent bindings agree.
- Strict typed judge refuses actual report; six children consumed/reaped, three
  synthetic judge/setup controls pass/zero skip, book builds. First missing
  admission assumed success/existence and raised; unknown now retained with
  bounded private worker stderr, original startup cause remains unclassified.
- No kernel defect or universal limit claim. Parent CPU/footprint supervision
  owns replacement with honest strength/precision and prelaunch hard-required
  refusal; streaming images/regression follow, production false. Promoted:
  `docs/decisions/2026-10-03_native-limit-declarations-do-not-prove-enforcement.md`.

## 2026-10-03 — A public query needs its machine too (`PEER-COLLAB.4.3.2.2.2.1.2.2`)

- First actual ARM chardev help refuses without a machine; explicit virt fixes
  public query. Final five installed QEMU/curl queries pass, no VM/provider,
  readonly installation status unchanged. Exact versions/capabilities required.
- Combined bounded pipes, finite admission/deadline/cancel, clean supplied
  environment and group/direct-child cleanup; fifteen controls pass/zero skip,
  book builds. Failed fixture assumptions about OS-added keys, global platform
  mocking and Homebrew Git ancestry are diagnosed and corrected, logs retained.
- Held public executable metadata assumes trusted OS/toolchain administrators;
  OS process creation is not a hard realtime guarantee. Prepared image CPU/
  memory/storage and launcher remain due. Promoted evidence/limits:
  `docs/decisions/2026-10-03_public-runtime-queries-are-bounded-prerequisites.md`.

## 2026-10-03 — Hash the descriptor the consumer will use (`PEER-COLLAB.4.3.2.2.2.1.2.1`)

- Strict protected operator snapshot pins the local Darwin/arm64 guest candidate;
  unsafe configuration/paths/assets refuse before any workload. Streaming size/
  digest/metadata validation keeps held assets for the consumer, with directory
  binding/change rechecks. Shared publisher pins preserve the original probes.
- Actual retained public files pass; seven profile and thirteen affected guest
  controls pass/zero skip, including mutation, late-failure descriptor cleanup,
  replaced names and simulated same-volume relocation. Book builds.
- Receipt distinguishes asset qualification from unverified runtime dependencies
  and launch. No VM/provider or Rust/node path changes. Promoted scope/limits:
  `docs/decisions/2026-10-03_a-runtime-profile-pins-assets-without-authorizing-launch.md`.

## 2026-10-03 — A mode is not the private-store premise (`PEER-COLLAB.4.3.2.2.2.1.1`)

- Native before witness admits an inherited ACL under mode-only local-directory
  semantics, without writing secrets. New host consumer checks held descriptors,
  native ACL, owner/device/type/mode and file links before private bytes.
- Seven local controls pass; actual inherited ACL leaves zero-byte new file,
  replaced-parent write stays on original descriptor. Existing operator modes
  preserved, refused descriptors closed, bounded changed reads refuse.
- Expanded public-mode fixture initially retained the project umask's 0700;
  explicit intended 0755 repairs the control, not implementation. Both logs
  retained; book builds. Large-asset streaming, profile/preparation and consumers
  remain separate owners. Promoted evidence/limits:
  `docs/decisions/2026-10-03_private-harness-storage-holds-descriptors-before-bytes.md`.

## 2026-10-03 — The optional guest has a measured footprint (`PEER-COLLAB.4.3.2.2.1.4`)

- Read-only asset/attempt census binds the completed producer receipt, rehashes
  held public assets and refuses unsafe/off-volume paths; native block totals
  distinguish sparse logical disk size from allocated storage. Two controls pass.
- The captured shared assets/retained attempt account for about 873 MiB of file
  blocks; configured 2 GiB guest memory is not measured RSS. Select only the
  demonstrated local arm64/HVF candidate, with explicit prerequisites/owners for
  private storage, real credentials, host-authoritative spend, bounded lifecycle,
  adapter/action/node-budget/live qualification. Book builds; production false.
- Promoted assessment and exact dated rows:
  `docs/decisions/2026-10-03_the-guest-profile-is-a-conditional-operator-choice.md`.


## 2026-10-03 — A POST is not a completed turn (`PEER-COLLAB.4.3.2.2.1.3.3`)

- The actual guest bridge's accidental response+ pathname truncates a successful
  host fixture response; Codex fails decoding and the judge correctly refuses.
  Repair the output path, retain failure, and require one fresh attributed answer
  plus completed turn. Shared runtime checks no longer need fabricated markers.
- Actual final guest passes 28 observations, exactly one host-authenticated POST,
  absent credential/host canary in request, unchanged host file and living denied
  alternatives. Paired Linux user-config canary passes; its tool-policy refusal
  stays distinct from the separate valid second request's exhausted-call refusal.
- Four new and seven existing guest controls pass; book builds; all reaped.
  Synthetic usage is not live cost. Production boundaries remain due. Promoted:
  `docs/decisions/2026-10-03_guest-inference-needs-a-completed-attributed-turn.md`.


## 2026-10-03 — Charge the attempt, not the answer (`PEER-COLLAB.4.3.2.2.1.3.2`)

- Prototype function-name typing and every fixture-CA path prefix now refuse
  malformed tools/symlinks; host transport setup errors return a fixed refusal.
  Typed frames and fixed policy precede call admission; admitted attempts retain
  their charge through TLS/refusal/cancellation. No durable accounting claim.
- Actual curl 8.7.1 provides total deadline and unknown-length size bounds;
  ambient config/proxy/retries/redirects are disabled. Synthetic credential enters
  host stdin only. Eight controls pass with HTTP/TLS fixtures, argv/environment
  observation, wrong CA/name, output/reflection refusal and reaped cancellation.
- Book builds; actual guest turn and production integration remain due. Promoted
  evidence/limits: `docs/decisions/2026-10-03_the-host-broker-charges-the-attempt-not-the-answer.md`.


## 2026-10-03 — A named channel is not a device-number assumption (`PEER-COLLAB.4.3.2.2.1.3.1`)

- Publisher-pinned Linux Codex 0.160.0 version/help run in the no-NIC guest.
  Full distribution and read-only driver artifact use repository-local images;
  configured private disk/memory increase for this separate experimental profile.
- The first vport0p1 assumption fails while CLI commands pass; actual enumeration
  is vport2p1. Exact configured-name selection and character-device validation
  repair it, then a bounded fixed marker/reply crosses both private FIFOs.
- Three channel and four boot controls pass; original one-disk actual boot still
  qualifies. Final channel run passes all 23 required observations, no jobs left.
  No inference/credential-broker/action/production claim; promoted in
  `docs/decisions/2026-10-03_a-guest-channel-binds-by-name-not-enumeration.md`.

## 2026-10-03 — Guest boot is not harness qualification (`PEER-COLLAB.4.3.2.2.1.2`)

- Pinned Alpine 3.24.2 ISO/minirootfs match the live publisher's sizes/hashes.
  Binary members stay in memory on the host; complete guest root moves to its
  private repository-backed disk before input/state/network controls run.
- QEMU 11.1.1/HVF actually boots with only loopback and one private disk. Input,
  state and guest-loopback positives pass; direct/symlink host reads, environment,
  host loopback/default gateway fail with living host probes before and after.
  Earlier module/layout/library/http fixture failures are retained and refused.
- Four Python controls pass, including tampered assets and a TERM-ignoring child
  killed/reaped on timeout. Final cleanup handles an outliving process group.
  No actual harness, broker, malicious model or production proof; promoted in
  `docs/decisions/2026-10-03_guest-boot-is-not-harness-qualification.md`.

## 2026-10-03 — Exact inference needs a qualified transport (`PEER-COLLAB.4.3.2.2.1.1`)

- Installed public Codex schema generation succeeds, but domain permissions and
  proxy listener ports do not supply exact destination-port enforcement. The
  helper's mentioned state interface is not exposed; no undocumented state is
  invented. Apple treats third-party custom SBPL profiles as unsupported.
- QEMU 11.1.1 is installed; corrected ARM virt help supports pipe and hvf/tcg.
  Select a bounded no-NIC/no-host-share guest with repository-backed state and
  one typed inference broker retaining credentials on the host. No guest has
  run and no production confinement is claimed. Executable acceptance is split
  into boot, actual CLI/broker and assessment leaves. Book passes; promoted in
  `docs/decisions/2026-10-03_exact-inference-needs-a-qualified-transport.md`.

## 2026-10-03 — Actual startup is not production gateway isolation (`PEER-COLLAB.4.3.2.1`)

- Actual Codex startup succeeds inside the outer restricted profile with a local
  synthetic response. Inference first attempted direct networking despite the
  command-proxy environment, and the helper allocated a different listener port;
  public diagnostics identify both, explicit fixture routing completes.
- A valid separate user config makes the paired startup-MCP canary work. The
  initial invalid combined profile control refused startup and counted as no
  evidence. The final judge also requires the actual invocation's provider POST.
- The same localhost rule permits another service port, so production gateway
  isolation is unqualified. Three controls pass; rejected starts and exact local
  scope remain recorded. Gateway/credential containment is owned next; no node
  enablement. Promoted in
  `docs/decisions/2026-10-03_a-command-proxy-is-not-the-model-provider-route.md`.

## 2026-10-03 — read-only is not host-data confidentiality (`PEER-COLLAB.4.3.1`)

- A synthetic command probe on Codex 0.160.0 proves private reads and subprocess
  execution survive read-only mode. The adapter's `tool_support: false` declaration
  and existing action-boundary premises cannot establish runtime confidentiality.
- A restricted-read native profile admits only minimal/selected runtime inputs
  and the private workspace. Its first symlinked interpreter launch was denied;
  resolving the interpreter enables the allowed-input control, so private-read
  refusal is measured rather than inferred from a child that never started.
- The complete harness still needs separately qualified launch/config, credential
  and provider-network boundaries before node opt-in. No real secret or provider
  was accessed. The scoped result and next experiment are promoted in
  `docs/decisions/2026-10-03_read-only-harness-commands-still-read-host-data.md`.

## 2026-10-03 — previous readers need completed identity publication (`PEER-COLLAB.4.2.2.3`)

- The public offline CLI completes independently constructed ADR-037 pending
  states and validates exact coherent pairs before the retained previous reader
  reaches its handshake. Thirteen checks distinguish restart, rollback
  preparation, idempotence and preserved invalid state. Production-writer
  terminations remain the preceding leaf's separate evidence.
- The journal rehearsal's direct invocation depended on the caller's umask;
  `project_env.py` masked it with `077`. An unsafe identity refusal before journal
  opening was labelled as an unknown/journal failure. Private fixture creation
  and exact stage evidence repair both defects. A held non-listening macOS socket
  times out; the actual handshake route still proves identity/journal loading.
- Three Python controls catch false-success observations and permissive fixture
  modes, with 17 self-tests and two existing probe controls green. The pending
  broader node result was consumed after REPAIR-0680: 139 pass/3 documented skips.
  The durable procedure, evidence and limits are promoted in
  `docs/decisions/2026-10-03_previous-node-rollback-needs-offline-identity-preparation.md`.

## 2026-10-03 — recover the pair before reading either file (`PEER-COLLAB.4.2.2.2`)

- Atomic replacement of each file left a gap between the two publications.
  The shared writer now validates a bounded matching identity, durably publishes
  complete private redo intent, materializes both names, syncs their directory,
  then removes intent. A nonblocking directory lock serializes cooperating
  readers/writers. Recovery is idempotent and refuses unsafe or corrupt intent
  instead of falling back to old DER material.
- The reader uses held-descriptor private-file checks and bounded reads, then
  validates certificate/key matching. The offline CLI returns before worker,
  journal, budget or transport setup. Storage fixtures now use real synthetic
  certificates so permission/symlink controls cannot pass merely because invalid
  DER was refused first. A named stub handshake refusal proves successful load.
- Six controlled child terminations cover staging, durable intent, both final
  renames, final directory sync and intent retirement. The first library run
  and final full-run library leg each pass 49; final CLI passes 12 and strict
  lint passes. Broader node confirmation remains in flight at commit.
- The durable ordering, evidence and limits are promoted in
  `docs/decisions/2026-10-03_identity-recovery-is-an-ordered-redo-record.md`.

## 2026-10-03 — atomic files do not make an atomic identity (`PEER-COLLAB.4.2.2.1`)

- `scripts/probe_identity_pair.py` separates a constructed, killed two-rename
  publisher from the real binary reader. The positive controls each sign and
  verify; the mixed pair fails verification. The reader nevertheless reaches
  its handshake transport boundary. The root is separate publication/read
  and private-key parsing without certificate/key matching.
- ADR-037 selects a bounded private redo record for the next repair experiment,
  with exact interruption ordering, fail-closed parsing, cooperative locking
  and offline previous-binary preparation. It remains proposed; the journal
  rollback rehearsal is not identity-interruption evidence. The durable finding
  is promoted in
  `docs/decisions/2026-10-03_two-der-renames-need-a-recovery-record.md`.

## 2026-10-03 — private identity replacement (`PEER-COLLAB.4.2.1`)

- Enrollment's `fs::write` followed symlinks and inherited `umask 000` as mode
  `0666`; rotation used the same primitive and truncated shared inodes. The
  enrollment decoder additionally sliced UTF-8 by byte index and wrote the
  certificate before decoding the key. A loopback public-binary probe observed
  each enrollment defect with synthetic bytes; no credential was printed.
- The shared Unix writer anchors operations to a held directory, checks owner
  and write bits and both destinations, stages exclusive `0600` files, syncs
  them and renames instead of truncating. Enrollment and channel rotation share
  the byte-based hex decoder. Focused controls and strict lint are recorded in
  the owning leaf. The two publications remain separate; `.4.2.2` owns their
  crash consistency. A persistence error still leaves rotation live in memory,
  with a warning; no restart guarantee is made for that error path.
- A follow-up public probe exposed macOS inherited everyone-read ACLs on both
  `0600` files. Directory and staged-file ACL absence is now checked via the
  held descriptor before bytes; ACLs and unexpected native errors refuse.
  The two-call native boundary, its ownership/safety reasoning and platform
  limits live in
  `docs/decisions/2026-10-03_private-identity-storage-includes-acl-refusal.md`.

## 2026-10-01 — the events read is typed (`PHASE-8.6.3.3`)

`REASONBRAID-REPAIR-0638`.

- `get_events` builds `ThreadEventsPage`/`ServedEvent` (re-exported) instead of `json!`, so the published schema comes from the served type; live tests deserialize the response into it (`deny_unknown_fields`), which catches drift in either direction. Key order in the response is now the struct's.

## 2026-10-01 — command schemas and catalogue (`PHASE-8.6.3.2`)

`REASONBRAID-REPAIR-0637`.

- `threads::published_schemas` mirrors `.6.3.1`'s module and adds `catalogue.json` (version, envelope, each operation's endpoint and body schema). `the_catalogue_names_every_operation` reads the `pub const OP_` lines of `threads.rs` itself, so a new operation fails the test until it is published.

## 2026-10-01 — node-channel schemas (`PHASE-8.6.3.1`)

`REASONBRAID-REPAIR-0636`.

- `node_channel::published_schemas` lists each published message once, as (file name, `include_str!` of the golden, `schema_for!` of the type); the check and the ignored regenerator both read that one list. A new golden must exist before the module compiles: create it as `{}` and run the regenerator. Doc comments on these types are published descriptions now: write them for an outside reader.

## 2026-10-01 — node-channel examples tested as messages (`SIGNOFF-REPAIR.11.78`)

`REASONBRAID-REPAIR-0634`.

- `node_channel::book_examples` reads `docs/book/src/node-channel.md` with `include_str!` and parses every JSON example carrying `channel_version` as one of the nine versioned types that deserialize; `PollResponse` and `HeartbeatResponse` are write-only, so an example of either would fail by name until they derive `Deserialize`.

## 2026-10-01 — the cluster census reads the worktrees (`SIGNOFF-REPAIR.11.77`)

`REASONBRAID-REPAIR-0633`.

- Populations come from `git worktree list --porcelain`, kept when inside `target/`. Each worktree's `target/` is a stray-scan base; the main scan does NOT skip the worktree roots, because that is the only scan that reaches a cluster left at a worktree's root, and a surviving mutant proved the first design wrong on exactly that point.

## 2026-10-01 — `STRING-CONTINUATION` (`SIGNOFF-REPAIR.11.75`)

`REASONBRAID-REPAIR-0632`.

- `scripts/check_string_continuation.py` tokenizes every tracked `*.rs` file with one compiled pattern (line and nested block comments, raw strings, char literals, lifetimes, ordinary strings) behind a pre-filter that is sound because a run inside a literal is a run in the file. `--census` prints every run of 2+ spaces by length: at the repair, 2-space runs only, besides the 12 defects. The 8 sites were repaired by `target/s11_75/repair.py` from the check's own findings. `digest_note` was checked first: nothing digests a provider receipt, and replay identity is `(reference_id, raw_digest)`.

## 2026-10-01 — the CLI's workflow-profile names (`SIGNOFF-REPAIR.11.76`)

`REASONBRAID-REPAIR-0631`.

- The `--workflow-profile` doc comment (`crates/reasonbraid-cli/src/main.rs`) names the registry's eight built-ins and `quick_advice` as the default. `cli_end_to_end::every_workflow_profile_the_help_offers_starts_a_thread` parses the help the binary prints, so the two cannot drift apart again: every backticked name it offers must start a thread, the name marked *(the default)* must be what a bare create runs, and every `built_in` row must be offered. The help therefore must not backtick anything that is not a profile name.

## 2026-10-01 — `architecture_decision` version 2 (`SIGNOFF-REPAIR.11.74.3`)

`REASONBRAID-REPAIR-0630`.

- `migrations/0121` inserts version 2 only where no version above 1 exists, so an operator's own version is neither collided with (a primary-key failure would stop the server at its migration) nor overridden, and deletes the exact version-1 row, which no thread ever ran on. `command_api::every_built_in_workflow_profile_starts_a_thread` reads the built-ins from the registry and also holds every stored row to `validate_steps`; `migration_upgrade::architecture_decision_upgrade_repairs_the_built_in_and_keeps_an_operators_version` covers both kinds of site.

## 2026-09-30 — `recommendations_allowed` enforced (`SIGNOFF-REPAIR.11.74.2`)

`REASONBRAID-REPAIR-0629`.

- One check in `respond_to_call_core`; the profiles call test covers refused, allowed and the untouched join/decline.

## 2026-09-30 — four fired Phase-2 deferrals (`SIGNOFF-REPAIR.11.74.5`)

`REASONBRAID-REPAIR-0628`.

- Object inventory + signing-key recovery discharged; Git mirror → census; backup encryption → `PHASE-2.4.5` deferred.

## 2026-09-30 — export refuses confidential threads (`SIGNOFF-REPAIR.11.74.1`)

`REASONBRAID-REPAIR-0627`.

- `CollectError::Confidential` from `aggregate_state.state->>'classification'`, same snapshot; operator `confidential_unexportable`. Mutants 10/0/3; the SQL predicate hand-mutated.

## 2026-09-30 — five false statements corrected (`SIGNOFF-REPAIR.11.74.4`)

`REASONBRAID-REPAIR-0626`.

- Pages rewritten, dated records corrected underneath; each re-read in code or tree first.

## 2026-09-30 — the roadmap promise census (`SIGNOFF-REPAIR.11.72.3`)

`REASONBRAID-REPAIR-0625`.

- 5 read-only agent passes by chapter range → one evidence TSV (1,302 rows). 6/6 sampled unowned re-derived. Collective owner `.11.72.4` (deferred); false statements → `.11.74`.

## 2026-09-30 — TREE-CLOSURE rule 4 (`SIGNOFF-REPAIR.11.73.3`)

`REASONBRAID-REPAIR-0624`.

- Nearest done ancestor must name an open leaf. Sampled history: 190/217 commits breach, 147 leaves; 0 FP in 8 sampled; ranges don't name members.

## 2026-09-30 — parents name their deferred child (`SIGNOFF-REPAIR.11.73.2`)

`REASONBRAID-REPAIR-0623`.

- 13 parents (14 pairs), one appended clause each; measure → 0 unnamed.

## 2026-09-30 — leaf_reader reads "opened and closed" (`SIGNOFF-REPAIR.11.73.1`)

`REASONBRAID-REPAIR-0622`.

- 10 leaves were `status is None` to the shared reader and `done` to census_open_leaves. Now both say done; 0 unreadable.

## 2026-09-30 — deletion limit stated (`SIGNOFF-REPAIR.11.72.1`)

`REASONBRAID-REPAIR-0621`.

- Built: retention tombstones for evidence. Not built: deletion on request, tenant removal, crypto-erasure. `.11.72.2` deferred (trigger: a non-owner tenant, or the first request).

## 2026-09-30 — the exit runbook; `.11.72`, `.11.73` opened (`PHASE-8.5.4.5.2`)

`REASONBRAID-REPAIR-0620`.

- Runbook in the runbooks' shape. Found: an exit copies (no tenant removal; §16.8 deletion requests unowned) and 40 done leaves hold an open descendant.

The entries before those above were rotated into reachable Git history at the
**twenty-ninth rotation** (`SIGNOFF-REPAIR.11.4.1.6`, which owns this ledger’s rotation). The exact predecessor — this file as it
stood at the commit named below, which is the object every retired record was
checked against before this notice was written — is:

```bash
git show adfbfe466cc296c658ec54eda478be079911d6ac:DEV_NOTES.md
```

That snapshot is 73944 bytes and 1118 lines, and contains 105 dated
entries; its Git blob is `f81905f8ed18bf95427c8cb3b633acb3631a25a9` and its SHA-256 is
`e54240cd027e3f77efed9452bb240d153a6584f1fc6f1534ad637ba0e4f5ca72`. It carries the twenty-eighth rotation's
notice in turn, and each earlier notice names the one before it, so the chain
walks all the way back. `docs/decisions/2026-09-09_changelog-rotation.md` holds
the first transition's evidence.

⛔ **32 record(s) rotated out, 74 kept, lossless** — every retired heading was retrieved from the
predecessor named above before this notice was written, and every figure in it was re-derived from that object with
`git rev-parse`, `git cat-file` and SHA-256 rather than typed. ⭐ The cut is DERIVED, not chosen: it retires whole
records until the ledger has at least 10 commits of runway at the p90 entry size measured over the last
60 non-rotation commits — because two rotations that stopped at the threshold instead left 344 and 296 bytes and
the first forced another rotation on the very next commit (`SIGNOFF-REPAIR.11.4.1.6`).
