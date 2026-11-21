# Local mailbox policy

## In short

Mailbox automation requires an independent local opt-in as well as central
handling authority and budgets. The prepared `MailboxPolicy` library parses
bounded operator data: who may supply input, which profiles may be selected and
which finite restrictions apply. Parsing or matching this data starts nothing.
Protected optional file loading is implemented with focused macOS checks. The
actual Node/host admission path remains separate; automatic mailbox handling is
not enabled.

## Explicit local restrictions

Every field in this version1 example is required. The profile names are
repository-relative operator data; this example does not install or qualify a
runtime/provider profile:

```json
{
  "version": 1,
  "enabled": true,
  "disclose_full_input": true,
  "tenant_id": "ten_00000000-0000-7000-8000-000000000001",
  "recipient_role": "rol_00000000-0000-7000-8000-000000000001",
  "allowed_senders": ["rol_00000000-0000-7000-8000-000000000002"],
  "allowed_kinds": ["question", "bug_report", "feature_request", "reply", "other"],
  "runtime_profile": "target/mailbox-operator/runtime.json",
  "provider_profile": "target/mailbox-operator/provider.json",
  "max_input_bytes": 65536,
  "max_answer_bytes": 65536,
  "limits": {
    "per_attempt": {
      "calls": 1, "input_tokens": 2048, "output_tokens": 2048,
      "wall_clock_seconds": 30
    },
    "per_root": {
      "calls": 4, "input_tokens": 8192, "output_tokens": 8192,
      "wall_clock_seconds": 120
    },
    "max_reply_depth": 4,
    "max_concurrent": 1,
    "issued_at": "2026-11-01T00:00:00Z",
    "expires_at": "2026-11-02T00:00:00Z"
  }
}
```

The tenant/recipient are local restrictions to match against the actual
identity; they authenticate no role. Sender lists contain1–32 distinct roles.
Kind lists contain1–5 distinct values from the five ordinary kinds above.
Invitations and person senders cannot enter the initial role-only input shape.
An empty list or duplicate entry refuses the policy rather than creating a
wildcard. `enabled: false` or `disclose_full_input: false` makes input matching
false. A future missing policy disables new production without discarding
already-started fixed reports.

Input and answer caps are1–65536 **UTF-8 bytes**. The input comparison uses the
whole original body; it does not truncate or select an excerpt. A declared cap
is a restriction, not proof that a profile can carry that much. Actual profile
input/answer capacity, source provenance and original custody must still be
established by the later host path. The smaller contribution profile cannot be
substituted for a full mailbox profile.

Profile paths have the existing canonical preparation-name rules: bounded
repository-relative components, ASCII letters/digits/underscore/dot/hyphen,
no empty, dot, parent or `.git` component, no absolute path. They have at most16
components and1024 total bytes, with each component at most255 bytes. The parser
opens none of those paths, credentials, artifacts or journals.

## Finite limits are data

The policy reuses the core `MailboxLimits` contract. Every call/token/wall amount
is an explicit u64. Zero tokens is a hard ceiling, never unknown; calls and wall
time per attempt must be positive. The root must cover the attempt in every
dimension, slots must be nonzero, and expiry must follow issuance. Reply depth
zero permits no automatic reply. Local window instants belong to the local
policy's clock domain, separate from the server's command/reservation window.

These parser checks do not reserve headroom or install a central root. The
[local journal ledger](node-journal.md#prepared-local-mailbox-budget-ledger)
now applies serialized original/current minima, checked sums, concurrency,
depth and fresh deadlines after write waits; its result remains ledger DATA. Unknown holds remain charged after
expiry. Changing a local file cannot widen an original admitted root or restart
a physical attempt that already became unknown or failed.

## Parser and data comparison

`MailboxPolicy::parse` checks the entire encoded JSON allowance of8192 bytes
before deserializing. Missing/unknown/duplicate fields, wrong scalar types,
nonfinite or overflowing numbers, invalid identity/path/list/bounds and invalid
nested core limits refuse with a fixed diagnostic that omits the bad value.
No serde source error or participant-controlled field name is returned.

```rust,ignore
let policy = reasonbraid_node::MailboxPolicy::parse(operator_json)?;
let matches = policy.matches_input_data(&original_input);
let digest = policy.digest();
```

`matches_input_data` compares only explicit enablement/disclosure,
tenant/recipient, sender/kind membership and the whole input's byte cap. True
establishes no current time, reply depth, root budget, credentials, lease,
profile capability or execution owner. For example, an input can match these
fields while reply depth zero or exhausted headroom independently prevents any
paid production. Actual before-producer admission must enforce every gate.

The digest is SHA256 of the exact complete input JSON bytes, including
whitespace. Equivalent policy data encoded differently can have a different
digest. This is correlation data, not remote attestation, budget authority or
permission. Debug omits profile paths. Cloning or reading these values creates
no continuing claim about a file and no original producer.

The selected pure control covers full65536-byte UTF-8 input, maximum finite
counts, explicit zero token limits, scope/list/disclosure/cap comparisons,
exact-byte digest, strict duplicate/missing/scalar/path rejection and the exact
encoded boundary. Actual before-producer file recheck, paid-boundary gating,
Node custody, automatic mailbox9 delivery, host integration and full feature
qualification remain separate tasks. Ordinary8 is unchanged in the current9/8 window; signed9 mailbox admission is separate.


## Protected optional file loading

`MailboxPolicy::load_optional` reads a named operator file relative to the
repository discovered at runtime. Moving the repository does not change the
stored name. Only a missing source returns None; a present disabled policy is
Some data whose input comparison is false. Invalid or untrusted sources return
an error rather than opt-in permission.

```rust,ignore
let policy = reasonbraid_node::MailboxPolicy::load_optional(
    "target/mailbox-operator/policy.json",
)?;
// None disables new mailbox production. Existing fixed reports remain durable.
```

On macOS/Linux, the reader opens each relative component without following
symlinks. Root, directories and final file must stay on the root volume, be
owned by the effective user, have no extended ACL and have no group/other write
permission. A nested `.git` marker refuses entry. The final source must be a
single-link regular file of1–8192 bytes; directory, FIFO, empty or oversized
sources refuse. Owned0644 is permitted. Other platforms return Unsupported;
the pure parser remains separate from filesystem protection.

The source extent is checked before allocation and reading. Held-descriptor
metadata is compared before/after the read; a new open of the named root/file
must still match. The check includes identity, owner, mode, link count, length,
modification/change stamps and protected source properties. Only the policy JSON
is opened: referenced runtime/provider profiles and credentials remain unopened.
Native IO errors retain their kinds/causes; structural source refusals use a
fixed operator-configuration diagnostic, and parser errors omit the invalid
value.

Every call performs a fresh open/read/parse. For example, after an operator
changes disclosure from true to false, another call observes the changed data
and digest. A clone of the earlier value still contains old data; it supplies
no current claim about the file. The actual later Node gate must re-read the
trusted operator-selected path before starting an original producer. A message
or remote work payload must never choose that path.

The descriptor algorithm is shared with task-worker configuration, with separate
caller byte bounds and parsers. The task loader retains its protection rules,
8192-byte bound and closed task parser; structural source diagnostics now use
the common operator-data wording. A focused task-loader control still passes
valid protected data and rejects an unknown nested field without opening its
referenced profiles.

The selected policy-file control covers missing/present/changed/deleted/reloaded
sources, uncreated profile paths, lexical/extent/parser/refusal cases, symlinks,
hard links, writable files/directories, a FIFO, an owned fake nested-repository
marker and native macOS ACL rejection. These focused macOS results do not qualify
Linux execution or every adversarial mutation race. Those checks and actual
Node/host/current-clock/budget gates remain in later owned qualification work.

## Separate current server authority

The prepared server pre-producer check independently requires the current
signed Role's own Handle and Send rights for the original command, after
original-history waits. A local policy match or budget transition supplies
neither right. Its body-free check metadata does not construct the private Node
or host owner. See [the current server check](messages.md#prepared-current-authority-before-a-producer)
for original-window and policy-version refusal examples. The private
`check_start` transport returns only that metadata. Actual client, Node and host
composition and public activation remain separate work.
