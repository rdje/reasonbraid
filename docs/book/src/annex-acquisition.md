# Annex B — How evidence is acquired

## In short

What happens when ReasonBraid fetches evidence: where each kind of acquisition
works and when its files are removed, what bounds it, what a rendered page may
fetch, what each acquisition pack advertises and enforces, where credentials go,
and how the extraction worker reports back. It is for an operator turning a pack
on and for a reviewer of its isolation; [evidence snapshots](evidence.md) is the
reader's view.

## Browser invocation storage and shutdown

Run an R3-enabled server or `reasonbraid-browse` from within the repository. The worker
finds the root from current-directory ancestors containing Cargo.toml and migrations.
It creates `.project-data/browser/run-<UUID>` exclusively, mode 0700, on the repository
volume. Profile, cache, scratch, configuration and data paths are private children;
Chrome receives explicit paths, including its log and crash-dump environment
overrides; ambient TLS/QUIC diagnostic output overrides are removed. Moving the
checkout changes those paths at runtime.
A missing root, linked storage parent, foreign volume or unsafe writable parent
refuses with `browser_storage_failed`; there is no OS/home temporary fallback.

For example, from the repository root with the installed browser configured:

```bash
python3 -B scripts/project_env.py target/debug/reasonbraid-browse <<'JSON'
{"url":"http://127.0.0.1:8080/page","steps":[{"action":"navigate","url":"http://127.0.0.1:8080/page"}],"limits":{"max_steps":4,"max_output_bytes":1048576,"time_budget_secs":5}}
JSON
```

The caller must first classify and authorize the destination; this example assumes
an owned local origin is running. Existing successful JSON keeps derived chunks,
network log, title and browser/worker versions. `click_failed`, `output_too_large`
and `time_budget_exceeded` remain named refusals. Rendering includes startup under
the requested budget, minimum one second; startup also has a twenty-second ceiling.
Every cooperative result then receives up to ten additional seconds for process
and task shutdown. Chrome is closed, its direct child reaped, its group observed
absent and the CDP/network/stderr tasks consumed. Bounded TERM/KILL requests may be
needed; a refused inspection or signal is never evidence of absence.

A render result cannot bypass failed cleanup, and a refusal carries **two**
facts rather than one. Every error object states `cleanup_confirmed`, and adds
`cleanup_error` when cleanup could not be confirmed. `kind` names the render's
own outcome — the budget you set, the selector you supplied — because that is
the fact the caller acts on; the cleanup fields are the fact an operator acts on.
Only a render that SUCCEEDED under unconfirmed cleanup is named for the cleanup
itself, as `browser_cleanup_unconfirmed`: it has no failure of its own to report
and must not read as complete while a browser may still be running. A refusal
raised before any browser was spawned reports `cleanup_confirmed: true` with no
`cleanup_error`, which means what it says — nothing was started, so nothing can
remain. The cleanup detail is also appended to the message, so a consumer that
reads only `kind` and `message` still receives it.

For example, a tripped 30-second budget on a host where a detached browser
helper outlived the cleanup budget answers:

```json
{"error":{"kind":"time_budget_exceeded",
  "message":"the render exceeded the 30-second budget; browser stderr completion unconfirmed",
  "cleanup_confirmed":false,
  "cleanup_error":"browser stderr completion unconfirmed"}}
```

### What an unconfirmed cleanup is usually waiting for

`cleanup_error: "browser stderr completion unconfirmed"` means the worker did
not see end-of-file on the browser's stderr inside its budget, and end-of-file
needs **every** write end of that pipe closed. The worker kills the browser's
process group; a process that has left that group and still holds the inherited
handle is therefore what the wait is waiting for, and that is the fact the
message is reporting.

⭐ **There is always at least one such process, and it is not a fault.** Chrome
double-forks two `chrome_crashpad_handler` processes — reparented to `init`,
each in a process group of its own — and both inherit the browser's stderr.
Measured by kernel pipe identity, a render's stderr pipe has twelve holders at
file descriptor 2: ten inside the group the worker owns, and those two outside
it. No launch flag suppresses them; seven were tried, including
`--disable-crash-reporter` and `--disable-crashpad`.

⚠️ **They are not normally what makes a cleanup unconfirmed.** They exit with
the browser, well inside the budget: measured over 22 renders at four different
time budgets, the drain completed in **0–1 ms** against a 10,000 ms allowance
and every cleanup was confirmed. So an unconfirmed cleanup is a signal worth
reading rather than background noise — something held the handle for more than
ten seconds.

⛔ **The wait is a detector and is deliberately not shortened.** A worker that
confirmed the cleanup without observing end-of-file would report a clean
shutdown while a browser-spawned process was still running, which is exactly
what `a_render_refusal_survives_an_unconfirmed_cleanup` exists to refuse.

To see which processes hold a given render's pipe, with a positive control in
the same run so an empty answer is reported as blindness rather than as an
absence:

```bash
R3_BROWSER_BIN=<the pinned browser> \
  python3 -B scripts/measure_browser_stderr_holder.py --render-secs 30
```

A consumed successful invocation removes only its verified original
directory. Verified means the path still names the directory the worker created:
the worker holds that directory open for the whole invocation, which pins its
inode, so a replacement at the same path cannot present the same identity and be
deleted in its place. Until 2026-09-29 the worker remembered the inode NUMBER
instead, and Linux hands a freed number to the next directory at once, so on
Linux a replacement could pass. A failed or unconfirmed invocation retains private `owner.json`,
`completion.json` and at most 64 KiB of `browser.stderr` when those files can be
written. Stderr also carries ownership/completion receipts with root-relative
workspace paths. Inspect these records before cleanup; an old numeric PID alone
must never authorize signalling a current process.

The shutdown budget covers asynchronous process/task operations, not a hard bound
on filesystem calls, stdin or response delivery. Storage assumes an operator-owned
repository. Aggregate retained-data quotas are still open. The current server-side
spawner can kill the worker at the render deadline, interrupting this shutdown;
`.7.3.1` owns that integration repair. Container enforcement for hard termination or
detached descendants remains `.7.3.2`. Broader network, sandbox, total-output and
evidence policies retain their existing qualification gaps. Linux/macOS process
support is explicit; the current real-browser evidence is native macOS evidence.

## Where an extraction input lives, and when it is deleted

An extraction request's acquired bytes reach the worker through a file. A name
built from a process id and a nanosecond field is a guess about uniqueness, and
a write that truncates whatever is already there turns that guess into another
request's loss — which is exactly what `.7.3.3.1` reproduced.

The server now creates one private file per request, mode 0600, under
`.project-data/extraction` below the repository root it discovers at runtime
from the current directory. Nothing persists an absolute path, so moving the
checkout moves the store; there is no temporary-directory or home fallback, and
an unusable location refuses rather than writing somewhere quieter. Every parent
is proved to be a directory this process owns, on the same volume, and not
writable by group or other. An occupied candidate name is skipped whole — never
opened, truncated or adopted.

Deleting that input needs two facts, and a successful response is neither: no
worker may still be able to read it (none was started, or the spawner observed
its exit), and the file must still be the exact one created — same device, same
inode, one link. A file failing either test is retained, with its
repository-relative path printed. For example, an unconfirmed worker leaves its
input in place and says so, and a file that something else replaced is never
deleted. The store removes one file it created, or nothing.

The owner also exposes the digest of the bytes it wrote, in the worker's own
`sha256:<hex>` form, and the R2 handler now binds every response to it. A
receipt whose `parent_digest` is not the digest of the bytes this request
supplied is refused with the kind `extraction_source_mismatch`, before any
snapshot, derivation or receipt is written — an acquisition is not accepted
merely because a response arrived. The handler's whole extraction leg is one
call, so the same controls that cover the boundary cover the handler's use of
it: a preserved `feed_unreadable` refusal, a worker failure keeping its own
classification, the mismatch refusal naming both digests, and eight concurrent
callers each receiving a receipt for their own document. Evidence:
`docs/tasks/artifacts/signoff_review/extraction-owned-input.md`.

That join is now driven live. A control serves one Atom document from a local
origin and resolves the SAME reference through three deployments that differ
only in the R0 fetcher their state was built with, so each production gate is
visible on its own: the shipped state refuses at the scheme, the origin's scheme
under the shipped destination policy refuses at the `loopback` class by name,
and the origin's scheme under a loopback-admitting policy acquires. The
persisted evidence is then read back and asserted against the bytes the origin
served — the snapshot's `raw_digest` and `byte_length`, and the `derivations`
rows' content and digests — rather than against a status code.

The seam this uses is `ApiState::with_acquisition`, which takes the R0 fetcher a
deployment's acquisition legs use. It relaxes nothing on its own: `new`,
`with_gate`, `api_router` and `api_router_gated` all still build
`Fetcher::new`, so the shipped https-only public-destination policy is what the
server binary runs. A deployment that wants another destination policy has to
write it in its own source and owns what it admitted.

Three deliberate injections, each reverted, establish that the control can go
red: serving one extra byte fails the digest assertions (its chunk digests were
unchanged, so the raw-byte leg is the one that caught it), discarding the
supplied fetcher fails at the destination gate, and persisting a derivation that
is not the worker's chunk fails at the derivation assertion and nowhere earlier.
Evidence: `docs/tasks/artifacts/signoff_review/r2-acquisition-join.md`.

The mismatch refusal has its own live control. A dishonest worker, injected
through the `R2_WORKER_BIN` override the spawner already reads, returns a
well-formed reply describing bytes the request never supplied; the handler
refuses it `extraction_source_mismatch` and the control asserts an ABSENCE —
zero snapshots for that reference, zero derivations joined to it, and the whole
store's snapshot and derivation counts unchanged across the request. Writing a
snapshot before reporting the same refusal leaves the refusal's own name intact
and still fails that control, which is why the counts are there and the error
kind alone is not enough.

One limit stays stated rather than implied. The R2 pack advertises
five media types its own acquisition leg refuses: the R0 sniff accepts a
declared content type only when it is `text/html`, `application/xhtml+xml` or
`text/*`, so the same feed that succeeds served as `text/xml` is refused
`media_type_refused` under its own `application/atom+xml` — measured by that
control, on the same bytes. What an untyped response of each format sniffs to
from its bytes is not yet measured. `SIGNOFF-REPAIR.7.3.3.5` owns the per-format
census and the decision it leads to; neither the registry row nor the sniff
changes before that census exists.

That census is now run, and it changed the finding's shape. A declared content
type is accepted only when it is `text/html`, `application/xhtml+xml` or any
`text/*` — three arms, enumerated in both directions by a control in the
fetcher's own module. With NO declared type the verdict is a property of the
BYTES rather than of the format: an all-printable body is accepted whatever
format it belongs to, and the same body with one non-text byte is refused. ZIP
and tar cannot reach that branch at all, structurally — a ZIP local file header
is `PK\x03\x04` followed by nine little-endian integer fields, and a tar header
is a 512-byte block with a NUL-padded 100-byte name.

So "the five advertised formats are unacquirable" is true but the wrong shape:
the leg's rule is not about formats, and no subset of the advertisement
satisfies it. Narrowing the registry row is therefore rejected — it cannot
express the truth — and the accepted repair is that the acquisition leg admits
the RANKED resolver's own advertised media types, read at resolution time. The
destination policy, the scheme list, the byte ceiling, the ratio brake, the
redirect policy and the time ceiling are all outside that change, and an
R0-ranked acquisition keeps the text/HTML accept set exactly as shipped. The
decision, its rejected option and the risk it accepts are recorded in
`docs/decisions/2026-09-12_r2-acquisition-accept-set.md`.

That repair now ships. `Fetcher::fetch_admitting` takes the ranked pack's
advertised types, read from its registry row per resolution, and a declared type
in that set sniffs to the additive `SniffedKind::DeclaredType`. `fetch`,
`fetch_head` and `fetch_authenticated` pass an empty set, so R0's shipped accept
set is unchanged — and `fetch_admitting` has exactly one caller, the R2 arm. A
missing or malformed registry row yields an EMPTY set, because a bad
advertisement must never widen a gate. The live control now acquires the same
feed served as `application/atom+xml`, records `application/atom+xml` as the
snapshot's media type rather than a sniffed stand-in, and still refuses a type
the pack does not advertise — a bound proved by adding one such type to the
admitted set and watching the negative control fail.


## Where a Git acquisition works, and when it is removed

An R1 acquisition clones into a working directory before its objects are
measured and digested. That directory used to be named from the process id and
a nanosecond field inside the ambient temporary directory, and created with a
call that adopts an existing path instead of refusing it. Two concurrent
acquisitions in one server share the process id by construction, so they could
clone into one directory — and either one's error cleanup then deleted the
other's objects. A probe measured that naming at 501 distinct values in 2000
calls, with every collision falling between adjacent calls, and confirmed the
ambient temporary directory was on a different volume from the checkout.

Acquisitions now use the same owned storage the extraction inputs use, under
`.project-data/git` below the repository root discovered at runtime. The
directory is created exclusively — an occupied name is skipped, never adopted —
mode 0700, with every parent proved to be a directory this process owns on the
same volume. There is no temporary-directory or home fallback.

The acquisition OWNS that directory for its whole life. The superseded contract
said the caller owned the cleanup and no caller ever did, so every successful
acquisition left a bare repository behind; the directory now goes away when the
last holder of the acquisition drops it, after the receipt has taken its digest.
Removal first proves the path still names the directory that was created — the
open descriptor held on it pins the inode, so a replacement cannot present the
same identity and be deleted in its place. A directory that fails that test is
retained with its repository-relative path named. Unlike a file, a directory's
link count is not part of the proof: its links grow as subdirectories appear
inside it, and macOS was measured still reporting two links on a held descriptor
after the directory was removed.

## What bounds a Git acquisition, and when each bound trips

An acquisition carries six ceilings. Five of them are measured on the object
database the transfer has already written, and one bounds the transfer itself —
which is the distinction an operator sizing a deployment needs, because it says
what a hostile remote can spend before anything refuses it.

| ceiling | default | what it bounds | when it trips |
| --- | --- | --- | --- |
| time | 120 s | the whole acquisition, **including the transfer** | during the pack receive, and at each phase boundary |
| objects | 100,000 | the object count | after the transfer, counted from the written database |
| bytes | 256 MiB | the object-database size | after the transfer, measured from the object directory |
| files | 10,000 | the file count in the resolved tree | during the tree walk |
| path depth | 32 | the deepest path in the resolved tree | during the tree walk |
| shallow depth | 1 | how much history is requested | in the fetch request itself |
| per-object allocation | 256 MiB | the memory one pack object may ask for | inside the pack decode, before the allocation |

The time ceiling is enforced through the interrupt flag `gix` polls while it
receives and writes the pack, so it stops the transfer rather than only
releasing the caller. A refusal names it: `the acquisition exceeded the time
ceiling`.

⚠️ **The honest limit, stated rather than implied.** Because the object and byte
ceilings are measured after the transfer, a remote that sends more than
`max_bytes` has already written it when the refusal fires. What bounds that
spend is the **time** ceiling, not the byte ceiling: consumption before the
first allocation check is bounded in seconds, and only then in bytes. An
operator sizing disk for a worker should therefore budget for what the link can
deliver in `max_time`, not for `max_bytes`.

⚠️ A remote that stalls in the connection or the ref advertisement — before the
pack phase the interrupt flag reaches — is caught by the checkpoint after that
phase rather than inside it, so the effective ceiling is `max_time` plus however
long one un-polled phase blocks.

⭐ **The per-object allocation limit is set explicitly, and the reason is worth
knowing if you operate this.** `gix` already refuses to allocate for a pack
object larger than its allocation limit, and ships a 16 MiB default — but that
default applies only to a repository it considers *reduced trust*, and the
repository an acquisition clones into is created by the server, so it is fully
trusted and the brake never engaged. A remote-supplied pack entry could
therefore declare any size at all, and the only thing standing in the way was
the allocator refusing. The acquisition now sets the limit to the same
**256 MiB** it already allows the whole object database, so it refuses nothing
that ceiling would have allowed and caps what a single object can ask for.

## What a rendered page is allowed to fetch

The R3 browser pack advertises two deny-policies to every caller that reads the
resolver registry — `redirect_policy: "deny"` and `subresource_policy: "deny"` —
and it now enforces both.

The server's pre-flight classifies exactly **one** URL: the locator the caller
named. Everything after that is the page's own doing, and until this repair the
worker enforced nothing at all. It subscribed to Chrome's request events purely
to write the network log, so an image, a stylesheet, a script or a redirect went
wherever the page pointed it. A control drove a page whose `<img>` named
`0.0.0.0` — a reserved address the destination policy refuses, which the kernel
routes at the local host — and the origin recorded the request arriving.

The gate is Chrome's `Fetch` domain, which pauses every request before it leaves
the browser. A **document** request for a URL the worker was asked to navigate
to continues; everything else fails with `BlockedByClient`. That is exactly the
two advertised lines: a non-document request is a subresource, and a document
request for a URL nobody asked for is a redirect.

Each refusal is named on the render receipt, in `refused_requests`, with the URL,
the policy that refused it and Chrome's own resource type. The network log still
records the attempt, so the disclosure and the refusal are two separate facts and
a reader can see both. A denial nobody can see is indistinguishable from a page
that never asked.

**The consequence, stated rather than discovered.** A page that assembles its
visible text from an external stylesheet or script renders less text here than it
would in a desktop browser. That is what "deny" means, and it is the posture this
pack advertises for untrusted content: the rendered evidence is what the document
itself carries. Denying every request including the navigation is *not* the
policy — a control asserts that the requested page still loads, so a repair that
blacked the browser out would fail it.

## Asking for a pack: the two isolation classes run in opposite directions

`POST /v1/resources/{id}/resolve` takes two ADR-018 classes, and they are
filtered in opposite directions because they measure opposite things.

`required_sandbox` is a **floor**. The ladder is
`none < process < constrained_process < vm_container`, higher meaning more
isolated, so a pack offering less isolation than you require is ineligible.

`required_egress` is a **ceiling**. The ladder is
`none < loopback < listed < any`, higher meaning more reach, and a pack's
declared class is its *maximum* — `listed` is a promise not to dial beyond
listed hosts. So a pack that declares more reach than you permit is ineligible.

| `required_egress` | admits |
| --- | --- |
| `any` (the default) | every pack — no bound requested |
| `listed` | the packs that declare `listed`, `loopback` or `none`; **not** one declaring `any` |
| `loopback` | only packs declaring `loopback` or `none` |
| `none` | only packs declaring `none` |

Until `SIGNOFF-REPAIR.7.3.6.4` both classes used the floor test. For egress
that inverted the guarantee: a caller asking for at most `listed` was served
`rx-agent-mediated`, which declares `any`, and **no value meant "do not give me
a pack that can dial anywhere"** — which is the one thing ADR-018 says the class
is for. Measured over the whole four-by-six matrix, the filter refused exactly
one combination out of twenty-four, and it refused the wrong one.

The default is `any`, which places no bound. That is the same behaviour the old
default (`loopback`, under the floor test) produced — every pack was admitted
either way — so nothing a caller sees changed except that the word now means
what it says.

A requirement no pack can meet is the explicit `unresolvable_now`; the
reference stays submitted and is never silently downgraded to a wider pack. A
requirement outside the ADR-018 vocabulary is now refused by name with
`invalid_command`, rather than answered as an empty result — a typo used to be
indistinguishable from "no resolver available".

## What a render receipt's parent is

A render receipt carries a `parent_digest` and a list of chunks, and the
relationship between them is the point: `ROADMAP.md` §12.6 says *every
transformation is a `Derivation` edge*, and *a quote, summary, OCR result,
model-generated caption, or repository analysis is not the original source*.

Until `SIGNOFF-REPAIR.11.24.1.3.1.1` the receipt did not honour that. The
worker derives exactly one chunk — the page's rendered text — and
`parent_digest` was computed over the concatenation of the chunk texts. With
one chunk, that concatenation *is* the chunk, so the parent's digest equalled
the chunk's digest on every render: a parent/derivation pair whose two halves
were the same bytes. A page that rendered no text was worse, because the
concatenation was then empty and the receipt named a parent that was nothing at
all.

The parent is now **the page's own bytes** — the serialized document, read from
the browser before the response is shaped. `parent_digest` is the digest of
those bytes, the rendered text stays a derivation of them, and the document is
carried beside its digest rather than only digested: an evidence snapshot is
addressable by its raw-byte digest, and a digest with no bytes behind it is a
claim about an artefact nobody kept.

This is the shape the R2 extraction pipeline already had — there the handler
refuses a receipt whose `parent_digest` is not the digest of the bytes the
request supplied — and R3 now matches it.

⚠️ The worker's output ceiling is unchanged at 4 MiB and now bounds the
document and the text **together**, because the limit names the worker's
output and a second artefact on the wire is more output. A render whose
document and text exceed it together is refused with `output_too_large`, naming
both sizes.

⚠️ Storing that document as an evidence snapshot, and writing one derivation
edge per chunk, is a separate step and is not done yet — `SIGNOFF-REPAIR
.11.24.1.3.1` owns it. Until then the bytes reach the server and are not kept.

## How the advertisement and the enforcement are kept together

The R3 pack advertises two deny-policies and enforces them, and those are two
separate facts in two separate crates. Nothing derives one from the other, so
both are gated, in opposite directions:

| if this moves… | …this refuses |
| --- | --- |
| the advertised word in the resolver registry | `scripts/census_advertised_policies.py --check`, a doctrine gate — **every commit** |
| the worker's own decision | `refusing_policy`'s controls in `reasonbraid-browse` — **every commit** — and `browser_roundtrip`'s real-browser proof in CI |

Until `SIGNOFF-REPAIR.7.3.6.3` the second row was only the CI entry. The policy
decision lived inline in the interception task, so exercising it meant driving a
real Chrome — which runs at push, and pushes go out in batches of about three
hundred commits. One half of one claim was guarded hundreds of commits more
loosely than the other, and nothing said so, because both halves were green.

The decision is now `refusing_policy`, a pure function of what the browser
reports and what the caller asked for. It touches no network, no browser and no
filesystem, so ordinary `cargo test` covers it. The real-browser control stays:
a pure function cannot show that the decision is actually wired to Chrome's
`Fetch` domain, and that is what the end-to-end proof is for.

**The worker deliberately does not read the advertisement.** Plumbing the
advertised word down to it would make one value decide whether this pack
isolates anything at all — and `resolver_capabilities` has no tenant column, so
that value is writable by any tenant administrator. Two sources with a gate
between them is the safer shape than one source in a place an attacker can
reach.

## What a pack advertises, and what is actually behind each line

A resolver pack publishes six policy fields to every caller that reads the
§12.2 capability registry — `egress_class`, `sandbox_level`, `redirect_policy`,
`archive_policy`, `subresource_policy` and `javascript_policy`. A caller
choosing a pack reads all six. The section above describes two of them being
repaired; this one says what is behind the other thirty-four.

Six packs ship, so there are **36 advertised lines**. They come from two
different places and are counted separately, because a Rust literal can be
traced to a call graph and a database row cannot: the three gated packs
(R3/R5/RX) exist only as literals in `resolvers.rs::gated_advertises`, and the
three built-in packs (R0/R1/R2) only as rows installed by migrations `0025`,
`0026` and `0027`.

```bash
python3 -B scripts/census_advertised_policies.py            # the 36 lines
python3 -B scripts/census_advertised_policies.py --readers   # what consults them
python3 -B scripts/census_advertised_policies.py --check     # the gate
```

Every line carries a verdict, and the verdict for each one with its evidence is
in `.doctrine/advertised_policy_verdicts.tsv`:

| verdict | lines | what it means |
| --- | --- | --- |
| `enforced` | 6 | a mechanism refuses, and a control has been seen RED |
| `unverified` | 9 | a mechanism is present and covered, but no RED is on record |
| `vacuous` | 21 | the pack has no mechanism that could violate the line |

The first census of these lines returned **7 `undefined`** and **7
`misdescribed`** as well. Those fourteen were settled by defining the terms
below and correcting one advertisement; the table above is what is left.

**What the words mean.** Three of the six fields had no stated meaning
anywhere in this repository, so their lines were neither true nor false as
written. Each is now defined from what the code does:

- **`archive_policy`** — whether the pack expands an archive *nested inside*
  the container it acquired. The roadmap's own phrasing is `archive-depth`, and
  that is the reading: `deny` means depth one. This is why R2 advertises
  `archive_policy: "deny"` two fields above a `media_types` list containing
  `application/zip` and `application/x-tar` — it expands the archive it was
  given and refuses one inside it, by name (`nested_archive`). An entry is an
  archive by its CONTENT as well as its file name: the zip, gzip, tar, bzip2, xz
  and 7z signatures are recognised, so one renamed `notes.bin` is refused, not
  skipped as binary (`SIGNOFF-REPAIR.11.54`; until then only the name counted).
  Reported ZIP entry-name read errors become `archive_unreadable` refusals.
  Before decoding, the worker checks the public entry metadata's bit11: a
  filename marked UTF-8 must have valid UTF-8 raw bytes, otherwise the whole
  request receives `archive_unreadable`. Unflagged legacy filenames retain the
  library's UTF-8/CP437 decoding. For example, raw `ff a9 2e 74 78 74` with bit11
  set refuses; `c3 a9 2e 74 78 74` (é.txt) is valid UTF-8, and the original bytes
  with bit11 clear remain eligible for legacy decoding. This follows
  [PKWARE APPNOTE4.4.4 and Appendix D](https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT)
  using the pinned library's [public entry API](https://docs.rs/zip/9.3.0/zip/read/struct.ZipFile.html).
  Three focused Rust controls now pass, including the existing text/binary,
  traversal, nesting and decompression-ratio cases. Through the public worker,
  the original malformed input changes from accepted text on the retained
  earlier binary to `archive_unreadable` on the rebuilt current binary; both
  legacy and corrected UTF-8 variants still return the exact text. Complete
  checkpoint/remote qualification remains separate from these focused results.
  It does not independently validate consistency between local and central ZIP
  headers. ZIP entries are read through bounded buffers, and their names do not
  authorize filesystem extraction.
  The worker uses Quick XML for both Atom and RSS 2.0. The RSS route reads the
  channel's title and description, then each item's. Until `.11.54` every RSS
  feed went to the Atom parser and was refused `feed_unreadable`, although RSS
  was advertised.

  Atom emits the feed title and subtitle, then each entry's title, summary and
  inline content in feed order. A `content` element with only a `src` produces
  the entry's other fields. The stdio controls check exact HTML, XHTML and
  CDATA output, Latin-1 text decoding, and legacy dates such as `2016-02-12` and
  `Fri, 12 Feb 2016 14:08:24 +0000`. An unreadable date or unsupported Atom text
  type produces `feed_unreadable`. The worker validates these dates with Time.
- **`egress_class: "listed"`** — the list is the §12.4 destination **classes**,
  not a list of hosts. The pack classifies every dial (public only; loopback,
  private, link-local and reserved refused) rather than consulting an allowlist.
  For IPv6, **public** means global unicast (`2000::/3`) outside its
  special-purpose blocks: Teredo, 6to4, both documentation blocks and the IETF
  protocol assignments are refused, as is every address outside `2000::/3`. An
  IPv4 address written in the IPv4-mapped form is classified as the IPv4
  address it carries, and the other IPv6 forms that embed one are refused. A
  redirect hop is classified like the first dial, IPv6 literals included, and
  the git pack's hop keeps the scheme and port its request started on, so a
  redirect cannot leave `https` on 443. ⚠️ Until `SIGNOFF-REPAIR.11.50` the
  git pack read a hop's host as text, which keeps an IPv6 address in brackets,
  so a redirect to `[::1]` or `[::ffff:127.0.0.1]` was followed unclassified;
  that was measured live, then repaired.
  ⚠️ **For R3 this holds for the page's requests, not the browser's own.**
  Measured on 2026-09-25 (`SIGNOFF-REPAIR.7.3.7`): Chrome, left on a blank page
  under the worker's flags, connected to Google's time, accounts, component
  update and messaging services within 20 seconds. The worker's own retained
  runs show the messaging registration too. Those requests come from the
  browser process, so the page-level `Fetch` gate never sees them, the render
  receipt does not list them, and no destination class is applied. They reach
  only Google's public services. R3 is off unless `RB_ENABLE_R5R3RX=1`.
- **`javascript_policy: "allow-bounded"` (R3)** — inline script runs, under four
  bounds: external script subresources are refused at the browser's `Fetch`
  domain, a wall-clock budget and a step budget bound the interaction, the
  browser profile is private per render and discarded, and no credential of any
  kind reaches the browser.

**And one advertisement was corrected rather than implemented.** The R3 pack
declared `sandbox_level: "vm_container"`, the top of the ADR-018 ladder, while
its worker is an ordinary child process in an owned process group — rung one.
A caller requiring `vm_container` was served it: `{"resolvers":
["r3-browser-worker"], "unresolvable_now": false}`. That is the silent downgrade
ADR-018 exists to prevent, performed by the one pack that executes untrusted
JavaScript. The level now reads `process`, which is what the code provides, and
a caller requiring more gets the explicit `unresolvable_now`.

`security_evidence`'s `container_required: true` stays and is now consistent
with it: the level says what the **code** provides, that key says what the
**deployment** must add to reach the intended posture. The defect was one field
claiming the other's content. Nothing in this repository had ever *required*
`vm_container`, which is why a claim at the ladder's top went untested for so
long — a rung nobody stands on holds any weight you like.

**`vacuous` is not a synonym for safe, and that distinction is the point of
publishing this table.** R0 advertises `javascript_policy: "deny"` and runs no
script engine at all — true today, guarded by nothing, and false the moment R0
gains one. The two lines the section above describes were vacuous in exactly
that way right up until the pack they described started executing pages.

**Four of the six fields are read by nothing.** `redirect_policy`,
`archive_policy`, `subresource_policy` and `javascript_policy` occur 34 times
across the tracked Rust sources — on 32 lines, because one line names three of
them at once — and every one of those occurrences is a declaration, a write or a
comment. Only `egress_class` and `sandbox_level` are
consulted: once to validate them against the ADR-018 vocabulary, and once by the
resolution filter. So the R3 worker denies subresources because a person read
the advertisement and wrote the behaviour, not because anything compares the
two — and flipping the advertised word today would change what callers are told
without changing what the browser does.

**`archive_policy` has no definition anywhere in this repository**, and its
sharpest instance is a contradiction a reader can see without leaving the row:
the R2 extraction pack advertises `archive_policy: "deny"` two fields above a
`media_types` list containing `application/zip` and `application/x-tar`, both of
which its worker expands.

A new pack, or a changed word in an existing one, fails the commit until the
line is adjudicated — the census is registered as a doctrine gate and joins each
advertised line to its verdict **at its current value**, so a verdict cannot
outlive the word that earned it.

## Registering a resolver, and why the verb does not replace one

`POST /v1/resolvers` registers a resolver's advertise. It is a site act
(`resolver_register`, see [site authority](site-authority.md#the-resolver-registry-the-same-template-again)),
and its body is `{"advertise": {...}, "reason": "..."}`. It **refuses an
already-registered `resolver_id`**: `400` with an `audit_id`, whose audit record
names the resolver. Until `SIGNOFF-REPAIR.7.1.3.1` that refusal was `409
invalid_transition` naming the id in the message, answered before any authority
was checked.

It used to describe itself as *registers (or replaces)*, over an upsert that
wrote six of the eighteen columns it inserts. The other twelve — `media_types`,
all four advertised policies, the abilities, the authentication classes, the
locator patterns, the snapshot and derivation formats and the latency range —
silently kept their old values. So the documented use of the verb, narrowing a
pack's advertised formats, answered `200 {"registered": true}` and changed
nothing at all. **A silent no-op with a success response is the worst of the
available answers**, because the operator has no way to find out.

Completing the replace was the rejected option, and the reason is worth stating
because it is not about this verb. `resolver_capabilities` has no tenant column
and a single-column primary key, while the route then admitted on the caller's
own `tenant_admin` grant, so any tenant's administrator could address any row,
including the built-in packs'. Widening the upsert would have handed that unbound
principal eleven more columns on a site-global row, `media_types` and every
advertised policy among them. The table below is the decision as it was taken,
when the route still admitted tenant administrators:

| answer | fixes the silent no-op | site-global columns a tenant admin can rewrite |
| --- | --- | --- |
| leave it | no | 6 |
| complete the replace at the route | yes | **17** |
| **refuse at the route** | yes | **0 on an existing row** |

`SIGNOFF-REPAIR.7.1.3.1` then bound the authority itself: registering is the
`resolver_register` site act, so a tenant administrator can write no row at all,
new or existing.

To change a registered advertise, remove the row and register it again — a
deliberate two-step rather than an accidental one.

**The product's own path is the opposite, and completely replaces.** The gated
R3/R5/RX rows are written at every boot by the startup sync, where the
advertisement compiled into the binary is the truth: a row that has drifted is
restored, every column of it. `registered_at` is the single exception and keeps
the first registration's instant.

## Where a credential goes, and where it stops

The R5 pack acquires a resource with a credential the broker resolves for one
binding. That credential is bound to **the origin the caller named** — scheme,
host and port — and it is dropped on any redirect hop that leaves it.

The hop itself is still followed. It has already been re-hardened and
re-classified by the same destination policy as the first dial, so it is a
legitimate public address; what must not cross an origin boundary is the secret,
not the request. An acquisition that redirects to a signed URL on a CDN
therefore still succeeds, carrying no credential to the CDN — which is how
browsers and `curl --location` have behaved for years. A redirect that stays on
the caller's origin keeps the credential, so this is a rule rather than a
prohibition, and a control asserts each half.

Before this repair the credential was re-attached on **every** hop of the
fetcher's manual redirect loop, and the origin — not the caller and not the
server — chose where those hops went. A control drove an authenticated fetch
through a redirect from `fetch.test` to `second.test` and the origin recorded
receiving the `Authorization` header at both.

The acquisition receipt now says where the credential actually went. A fetched
document carries `credential_hosts`, the distinct hosts the header was attached
to, recorded at the moment of attachment; the snapshot's disclosure policy names
that list and the disclosure record names its first entry. It used to name the
**final** URL's host, so a credential sent to one host was disclosed against
whichever host the redirect chain happened to end on.

The disclosure's `at` is sampled after the fetch and serialized as checked
UTC, for example `2026-09-07T15:30:00.123456789Z`. The disclosure carries
the credential class, the recorded host and that time.

## What the operator's git configuration can reach during an acquisition

Nothing. An R1 acquisition fetches a **caller-supplied** URL, so the repository
it fetches into is opened with `gix::open::Options::isolated()` — in gix's own
words, permissions that "prevent accessing anything else than the repository
configuration file, prohibiting accessing the environment or spreading beyond
the git repository location".

The acquisition used to call `gix::init_bare`, which is
`ThreadSafeRepository::init(…, open::Options::default_for_level(Trust::Full))`
— `Permissions::all()`. A census of gix 0.87.1's own source names every source
that admitted, and what isolating it turns off:

| Source | `gix::init_bare` | The acquisition now |
| --- | --- | --- |
| The repository's own `config` | loaded | loaded — gix always loads it, and this process just created it |
| System config, `$(prefix)/etc/gitconfig` | loaded | refused |
| Application config, `$XDG_CONFIG_HOME/git/config`, else `$HOME/.config/git/config` | loaded | refused |
| User config, `~/.gitconfig` | loaded | refused |
| Environment config, `GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_n` | loaded | refused |
| `include` and `includeIf` directives | followed | not followed |
| System and application `gitattributes` | loaded | refused |
| `GIT_*` and `SSH_*` environment categories (`home`, `xdg_config_home`, `http_transport`, `identity`, `objects`, `git_prefix`, `ssh_prefix`) | all allowed | all denied |
| The `git` binary's own configuration | not loaded | not loaded — off in both |

This closes the last of ROADMAP §12.5's "default refusal of submodules, hooks,
filters, alternates, and external diff/clean drivers" that a directory boundary
could not reach: owning *where* gix writes says nothing about *what* gix reads.

A control proves it rather than asserting it, and it proves both halves in one
run. A child process is started with `GIT_CONFIG_COUNT=1`,
`GIT_CONFIG_KEY_0=init.defaultBranch`, `GIT_CONFIG_VALUE_0=smuggled`; it opens
one repository the superseded way and one the way the acquisition does, and
prints each repository's `HEAD`. The first says `ref: refs/heads/smuggled` — so
the setting really does arrive on this host — and the second says
`ref: refs/heads/main`. Before the repair, both said `smuggled`.

The same control covers the suite's own inputs. The acquisition fixtures had
kept the default open after production lost it, so the repositories the tests
build were themselves a function of whoever ran them; the probe now builds a
real fixture under the same setting and its `HEAD` must read
`ref: refs/heads/main` too. The probe's first open stays deliberately
un-isolated, and its source says so: a control whose every open refuses the
setting cannot tell a refusal from a setting that never arrived.

Source builds use Gitoxide 0.87.1 and the classified transport above. The
workspace supplies Faster Hex 0.10.1 from `vendor/faster-hex/`, with its
original Rust source and a manifest selecting Heapless 0.9.4. The local Git
acquisition and classified redirect controls exercise that dependency
selection through the normal evidence entry points.
[Published Faster Hex 0.10.1](https://crates.io/crates/faster-hex/0.10.1).

Gitoxide's `gix-date 0.16.0` uses the repository-local `vendor/gix-date/`
patch with Jiff 1.1.0. It preserves the date API used by the current Gitoxide
release. `vendor/gix-date/NOTICE` records the Apache-2.0 distribution option
and the original upstream notices.

## The Git LFS policy, and what a pointer file is

An acquisition **refuses** a Git LFS pointer, by name, and never treats it as
the file it stands for. A pointer is roughly 130 bytes of text naming an object
on a separate LFS endpoint: its bytes were never transferred by this clone, so
they were never classified by the destination policy and never counted against
the object, file or decompressed-size budgets. Accepting one would put a
stand-in into the snapshot manifest and report it as content. The policy is
therefore refusal rather than a declared passthrough, and this paragraph is
where ROADMAP §12.5's "explicit Git LFS policy" can be checked against the
code.

A pointer is identified by the specification's own grammar: the version line

```text
version https://git-lfs.github.com/spec/v1
```

is the pointer's **first** line, so the gate is a 42-byte prefix test at offset
0 that must end at the newline — or at the end of a blob carrying nothing else.
The `oid` and `size` lines are deliberately not required: a truncated pointer is
still not the content, and the refusal is the same either way.

The superseded gate searched a blob's first 64 bytes for the ten-byte run
`version ht` instead, so **any** file that merely quoted the spec URL near its
start was refused as if it were the content it describes — a repository whose
README explains LFS could not be acquired at all. That defect ran in the
over-refusing direction: it was an availability and correctness fault in the
acquisition, never a way to smuggle a pointer past the gate. `SIGNOFF-REPAIR.7.2.3`
repaired it, and the page you are reading quotes the version line itself, which
is exactly the shape the old gate rejected.

## The extraction worker's completion contract

The server spawns one direct worker process per extraction and owns exactly that
process. Every return now says which of three things is true about it: no child
was started (the worker binary was absent, or the spawn failed), this process
observed the child's exit and reaped it, or a bounded stop left that unresolved.
These are separate facts from the request's own outcome — a named refusal is
still a finished worker, and a tripped time budget says nothing by itself about
whether the stop was observed.

Every exit path passes through one bounded stop and reap. A worker whose stdin
is already closed gets 500 ms to finish on its own before the stop escalates to
a signal; a tripped time budget skips that grace, because the killing budget is
the quarantine's enforcement. The whole cleanup is capped at five seconds, so a
worker that ignores the signal cannot hold its caller open. A stop request that
fails is recorded in the evidence and the wait continues; it never becomes a
claimed termination.

For example, a request write that fails after the worker has closed its stdin
used to return while that worker was still running with nobody waiting for it.
A permanent control reproduces exactly that and asks the operating system
whether the recorded pid is still in the process table — a reaped child has no
entry, and a killed-but-unreaped child is still a zombie entry, so one
observation covers stop and reap together.

Callers read the completion through `run_extraction_reporting`; the established
`run_extraction` keeps its call shape and error classification and is what the
R2 API still uses. An input whose reader has not been confirmed finished must be
retained, so `.7.3.3.3` migrates that caller before it gates input cleanup on
this evidence. The error vocabulary is unchanged; only the timeout message
dropped a kill it had not confirmed.

This is evidence about one process. Descendants that worker may start, pipe
pressure, total deadlines and aggregate retained storage remain `.7.3.4`; the
spawner still drains stdout only after the child exits. Sixteen process and
evidence controls plus six spawner controls pass, four of them deliberately
synthetic injections — no cooperative worker reproduces an unkillable process on
demand. See
`docs/tasks/artifacts/signoff_review/extraction-worker-completion.md`.


The subsequent production-boundary diagnosis under .7.3.3.1 uses the exact
server input-name/write span and unchanged extraction module/worker. With 32
simultaneous input owners, six paths collide and eight worker responses describe
another owner's bytes. Two positive controls return their own bytes correctly.
This reproduces input interference before the worker; it does not execute the
HTTP handler or prove an incorrect database write. The API currently lacks a
source/response parent-digest equality check. Production remains unrepaired at
this diagnosis: .7.3.3.2 establishes confirmed direct-worker completion, then
.7.3.3.3 adds exclusive same-volume inputs, exact digest binding and checked
cleanup/retention. For example, two acquired documents must never share a worker
input, and a response for different bytes must be refused before persistence.
Unconfirmed reader completion must retain its input. Pipe/output bounds,
descendant containment and aggregate retained-storage limits remain .7.3.4.
See `docs/tasks/artifacts/signoff_review/extraction-input-boundary.md`.
