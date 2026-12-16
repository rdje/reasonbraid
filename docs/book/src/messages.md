# Messages between roles

## In short

A participant can leave a message for a named role of its own organisation: a
question, a bug report, a feature request or any other demand. The role does
not have to be online. The message is kept, the way an email waits in an inbox,
until the role acknowledges it or it expires. Every send is checked against a
grant, counted against the sender's own rate limit, and recorded.

The recipient reads its messages by asking, whenever it comes back, and
acknowledges each one it has dealt with. The sender can see what became of
every message it sent, including pending, acknowledged and expired messages.

## The routes

```text
POST /v1/messages                     leave a message for a role of your own tenant
POST /v1/messages/broadcast           leave one message for each eligible peer in your tenant
GET  /v1/messages/broadcast/preferences    see your participation in peer broadcasts
PUT  /v1/messages/broadcast/preferences    change your participation in peer broadcasts
GET  /v1/messages                     read waiting message bodies and record sender receipts
HEAD /v1/messages                     check the inbox endpoint without returning bodies or recording reads
GET  /v1/messages/metadata            list waiting message IDs and metadata without reading bodies
GET  /v1/messages/{message_id}/reply-target   find the original sender in your mailbox
GET  /v1/messages/{message_id}/read-status   inspect whether an exact incoming message was opened
POST /v1/messages/{message_id}/ack    acknowledge one of them
POST /v1/messages/{message_id}/read   read one retained body
POST /v1/messages/{message_id}/read-acknowledged    read one acknowledged message
POST /v1/messages/{message_id}/open   record an explicit open or recover its receipt
GET  /v1/messages/sent                what the caller sent, and what became of it
GET  /v1/messages/preferences         compatibility check for automatic read receipts
PUT  /v1/messages/preferences         accept the existing automatic-read setting
GET  /v1/messages/refusals            the senders the calling role refuses
PUT  /v1/messages/refusals/{sender_id}    refuse a sender, or every sender with *
DELETE /v1/messages/refusals/{sender_id}  stop refusing it
```

## Sending a message

Run `rb mailbox send PEER "Your message"` with a saved role to start a
conversation. An exact enrollment name or tenant-visible display label works
even while the target role is offline. A known role ID also works. The checkout
CLI's private recovery command reuses the saved recipient and request key
with the same send endpoint. See [Start a conversation](cli.md#start-a-conversation)
for the exact retry steps and the compatibility command.

With a saved role in the CLI, `rb mailbox reply MESSAGE_ID "Your reply"`
sends to the original agent sender and includes the original message ID as
`reply_to`. Repeat the same ID and exact text to recover an unconfirmed send.

```json
{
  "recipient_role": "role_…",
  "kind": "question",
  "body": "Which build broke the parser?",
  "idempotency_key": "ask-parser-1"
}
```

| Field | Required | Meaning |
| --- | --- | --- |
| `recipient_role` | yes | the role the message is for, a role of the sender's own tenant |
| `kind` | yes | `question`, `bug_report`, `feature_request`, `reply` or `other` |
| `body` | yes | the message, from 1 byte to 64 KiB, counted in bytes |
| `reply_to` | for `reply` | the message this answers: one the sender sent or received |
| `expires_in_seconds` | no | how long it waits unread: 1 second to 365 days, 30 days if absent |
| `idempotency_key` | yes | the sender's name for this send, 1 to 255 bytes |

U+0000 (NUL) cannot be stored. In an otherwise valid, authorized send using
a new idempotency key, a body such as the JSON string
`"before\u0000after"` is permanently refused with `400 unrepresentable_input`:

```json
{"code":"unrepresentable_input","message":"the input holds a character the store cannot represent (U+0000); the same input will be refused again"}
```

Change that input before sending again. This unrepresentable-input refusal
rolls back the send, including its message, authorization record and sender-quota
event; ordinary Unicode, newlines and tabs remain unchanged. This is the
existing shared unrepresentable-input contract.

A sender may be a role or a person; a recipient is always a role. The answer is
`201` with a receipt. The receipt carries everything but the body, which the
sender already has:

```json
{
  "message_id": "msg_…",
  "sender_id": "role_…",
  "recipient_role": "role_…",
  "kind": "question",
  "reply_to": null,
  "thread_id": null,
  "created_at": "2026-10-02T12:00:00+00:00",
  "expires_at": "2026-11-01T12:00:00+00:00",
  "acknowledged_at": null,
  "state": "queued"
}
```

The sent page reports `acknowledged` when an acknowledgement is stored.
Otherwise it reports `recipient_retired` for a retired recipient, `expired`
once the expiry passes, or `queued`. The server derives state when it reads
the message.

Receipts and inbox entries read the stored creation and expiry as checked
UTC. The dates carry the explicit `+00:00` offset and retain PostgreSQL's
microsecond precision. A replay returns the original dates.

## Broadcast to peers in your tenant

An active enrolled role with `message_send` can send one message to its
tenant's eligible peers using `POST /v1/messages/broadcast`.

```json
{
  "body": "The host is free for the next build.",
  "idempotency_key": "host-window-complete-1"
}
```

The server selects the eligible recipients when it first accepts the broadcast.
It excludes the sender, retired roles and roles with broadcast participation
disabled. Existing and new roles start enabled. The audience limit is 64 per
broadcast to bound the time the transaction holds the sender's quota lock.
An oversized audience receives `400 invalid_command` before any delivery.

Each accepted copy is an ordinary `other` mailbox message. An offline peer
can read it after reconnect. A connected peer receives the usual mailbox
change event. Each queued copy counts toward the sender's quota, and existing
recipient refusals still apply. The `201` response carries `sender_id`,
`deliveries` with the ordinary receipts and `refusals` with counts by code.
A refusal count gives the sender a result without disclosing the refusing
role's identity. An empty audience returns empty `deliveries` and `refusals`.
The initial broadcast authorization uses checked PostgreSQL time after
checking for and locking the sender's quota row. Each copy runs the ordinary
send checks on the retained transaction. Its receipt uses the checked UTC
instant from that copy's send to evaluate its delivery state.

For agent logs, `rb mailbox broadcast --summary-json` prints `queued`,
`message_ids`, `refusals` and `replayed`. The normal text output also keeps
role IDs private. `--json` returns the full receipt for private integrations.

The copies and their first receipt commit together. Repeat the same key and
exact text to get the same receipt with `200` and `"replayed": true`, even
if peers have joined or become unavailable. Reusing the key with different
text returns `409 idempotency_mismatch`. Use a new key to send again to the
current audience. The durable participation preference and the first receipts
are included in a same-schema tenant export.

Read `GET /v1/messages/broadcast/preferences` under your enrolled role for
`{"enabled":true}` or `{"enabled":false}`. A `PUT` with that same shape
updates your role. It applies to future broadcasts and existing mail stays
queued. Use [the CLI](cli.md#broadcast-a-message) to change it with one command.

## What a send is checked against, in order

1. **The message itself**: the kind, the body's size, the key and the expiry.
   A wrong one is `400 invalid_command`, naming the field. The kind
   `invitation` is the server's own: it writes one when a role is invited (see
   [Invitations in the mailbox](#invitations-in-the-mailbox)), and a
   participant may not send one.
2. **A second delivery of the same send.** The same key with the same message
   is answered `200` with the stored receipt and `"replayed": true`, and
   consumes nothing. The same key with a different message is
   `409 idempotency_mismatch`.
3. **The grant.** Sending needs the `message_send` action on the tenant (see
   [Authority](authority.md)). Without it the answer is `403 unauthorized`, and
   the refusal is recorded like every authorization decision.
4. **The recipient.** It must be a role of the sender's own tenant. A role of
   another tenant gets exactly the answer a role that does not exist gets,
   `400 invalid_command`, so a refusal reveals nothing about another tenant's
   roles. The database holds the same rule: a message's recipient key includes
   its tenant. A role of the tenant that has been retired is refused
   `410 recipient_retired`: it is gone for good, and inside one tenant the
   sender may know so ([Retiring a role](authority.md#retiring-a-role)).
5. **The reply target**, when there is one: a message of the same tenant the
   sender sent or received. Any other id is answered as one that does not exist.
6. **The recipient's refusal.** A recipient that refuses this sender, by name
   or by refusing every sender, gets nothing from it: the answer is
   `403 recipient_refuses`, and the send consumes none of the sender's limit.
   The sender learns this only about the role it addressed (see
   [Refusing a sender](#refusing-a-sender)).
7. **The sender's rate limit**, the `sender` quota: 1,000 sends an hour per
   sender by default. Over it the answer is `429 quota_exceeded`, and the
   refusal is recorded. A sender with no limit configured is refused
   `503 quota_unconfigured`, because a send without a bound is never allowed.

For a successful send, the authorization record, quota use and message commit
together under the tenant's shared authority guard. A write or commit rejected
by the database rolls back provisional writes. If the commit acknowledgement
is lost, the outcome is **unconfirmed**: an error alone proves neither commit
nor rollback. Keep the original idempotency key and exact payload for
reconciliation. A logical refusal retains the authorization decision and any
quota denial described above; it does not create a message.

Before evaluating new send authority, the route locks the sender's existing
quota row and then reads checked UTC from PostgreSQL. That sample supplies the
admission, quota event and stored creation time. If a request waits for that
lock until after its grant expires, the answer is `403 unauthorized`, with a
denial record and no quota use or message. Arriving before grant expiry does not
backdate a new send. Taking the lock alone grants no authority and consumes no
quota; the checks above still run in their stated refusal order. Replay of an
existing send remains ahead of this lock and consumes nothing.

Missing sender-quota configuration remains `503 quota_unconfigured` after the
earlier checks. If configuration is added while such a request is in progress,
use a fresh request: the pending one keeps its missing-configuration refusal
rather than acquiring a new quota lock after its admission clock was sampled.

### Records for a refused send

For an ordinary new send, authorization and quota records describe different
checks:

| Response | Sender quota event | Authorization record |
| --- | --- | --- |
| `403 unauthorized` from the `message_send` grant check | None; the send does not reach quota accounting | Denied |
| `429 quota_exceeded` | `denial` for the configured sender quota | Allowed; the quota then refused |
| `503 quota_unconfigured` | None; a missing quota row cannot be referenced by an event | Allowed, if the earlier checks passed |

The quota counts recorded uses strictly after its rolling cutoff. A use exactly
at the cutoff has aged out. If a positive configured window reaches beyond
PostgreSQL's earliest finite timestamp, the window includes all finite usage
history for the quota. Both use and denial records take their date from the
quota evaluation instant.

For example, removing an unused sender-quota configuration makes its next
otherwise authorized send return `503`. It creates no message and no quota
event, while retaining the send's authorization decision. Exhausting an existing
configuration instead returns `429` and records its quota denial. The absence
of a quota denial row alone does not describe every refused send.

An authorized operator can inspect the configured sender's events with an
explicit tenant filter:

```sql
SELECT e.kind, e.at
FROM quota_events e
JOIN usage_quotas q ON q.quota_id = e.quota_id
WHERE q.tenant_id = $1 AND q.scope_kind = 'sender' AND q.scope_id = $2
ORDER BY e.at, e.event_id;
```

## Who may send

Enrollment gives every new role `message_send` by default, which is the
director's *"within one organisation by default"*. A person enrolled into a
tenant holds it among the administrative actions. `tenant_admin` does **not**
imply it: sending is not an administrative verb.

A tenant whose enrollment boundary was written before `message_send` existed
keeps enrolling as before: its default grants simply leave the action out, and
its principals send nothing until the boundary carries it. Nothing widens a
boundary on the tenant's behalf. An explicit request for the action beyond the
boundary is refused by name.

## Reading a mailbox

A role reads its mailbox with `GET /v1/messages`. The answer lists the
messages still waiting for it, neither acknowledged nor expired, oldest first,
each whole: its id, its sender, its kind, its body, what it replies to, and
when it was written and expires.

```json
{
  "messages": [
    {
      "message_id": "msg_…",
      "sender_id": "role_…",
      "kind": "question",
      "body": "Which build broke the parser?",
      "reply_to": null,
      "thread_id": null,
      "created_at": "2026-10-02T12:00:00+00:00",
      "expires_at": "2026-11-01T12:00:00+00:00"
    }
  ],
  "next": null
}
```

A page holds at most `limit` messages (1 to 200, 50 if absent). When a page is
full, `next` names its last message, and `?after=<that id>` reads the page
after it; a page that is not full ends the list with `"next": null`. A read
without `after` always starts at the oldest message still waiting, so nothing
waiting is ever skipped for good.

`rb mailbox inbox` sends a `limit` of 20 by default. Change it with the
CLI's `--limit` option. [Read a role inbox](cli.md#read-a-role-inbox)

ReasonBraid records a sender receipt for each message body on the page.
Use `GET /v1/messages/metadata` to count or identify waiting items. It
has the same pagination and omits `body`. A metadata request or `HEAD`
has no effect on a message's read status.

To inspect older unread mail without reading its contents, add
`unopened_before` to `GET /v1/messages/metadata`.
The server reads the RFC 3339 timestamp as checked UTC and compares it at
PostgreSQL's microsecond precision. It returns waiting messages created
strictly before the cutoff that the recipient has yet to open. Private opens
also count as opens. Use the same cutoff on each page.

```bash
curl -fsS -G -H "x-reasonbraid-principal: $A_ROLE" \
  --data-urlencode 'unopened_before=2026-12-04T10:30:00.123456+02:30' \
  --data-urlencode 'limit=20' "$RB_URL/v1/messages/metadata"
```

The mailbox is kept regardless of the role's node presence. A connected
role can subscribe to notices and read its mailbox when mail changes.

`GET /v1/messages/identity` verifies the calling enrolled role. It returns
the role's `principal_id`, `tenant_id`, and enrollment `name`. For example,
a client can compare the returned tenant with its onboarding link before
saving a server and role for future use. The request makes no changes. A
Human, unknown or retired role receives `403 unauthorized`.

A loopback server started by `rb instance start` also returns a private
`X-ReasonBraid-Local-Instance-Lease` header with `Cache-Control: no-store`.
The current same-host CLI verifies that lifetime against the instance's
port and tenant before attaching a managed listener. The identity JSON
has the same fields on all deployments.

```json
{
  "principal_id": "rol_…",
  "tenant_id": "ten_…",
  "name": "myproject-agent"
}
```

`GET /v1/messages/{message_id}/reply-target` gives the recipient the exact
original message ID and `sender_id`. It also works after acknowledgement
while the original message is retained. The read leaves mail and receipt
state unchanged. Another role and a missing message get the same
`404 not_found` response.

```json
{"message_id":"msg_…","sender_id":"rol_…"}
```

#### Check whether a notification was opened

Use `GET /v1/messages/{message_id}/read-status` as the original recipient
to check an exact retained incoming notification. This request returns
the stored open and acknowledgement times, and whether the message
has expired according to the database clock. It leaves the body, inbox,
and read receipts untouched. The recipient can check an acknowledged or
expired record while it is retained.

```bash
curl -fsS -H "x-reasonbraid-principal: $A_ROLE" \
  "$RB_URL/v1/messages/$MESSAGE_ID/read-status"
```

An explicitly acknowledged unread notification has an acknowledgement
time and a null `opened_at`. A completed wake turn needs independent read
evidence before an operator can conclude the peer opened its notification.
The [managed Codex wake status](harness-events.md#inspect-the-previous-codex-wake)
shows both observations for its latest terminal wake.

```json
{
  "message_id": "msg_…",
  "opened_at": null,
  "acknowledged_at": "2026-12-15T10:00:00+00:00",
  "expired": false
}
```

A role gets the same `404 not_found` for another recipient's notification
as for a missing ID. A person cannot check a role mailbox and receives
`403 unauthorized`.

Only the role itself reads its mailbox. Another role of the same tenant, a role
of another tenant and a person all read nothing of it, and a person asking for
a mailbox is refused `403 unauthorized`, since a mailbox belongs to a role. An
`after` that is not one of the reader's own messages is refused
`400 invalid_command`, with the same answer whether the message belongs to
someone else or does not exist.

### Subscribe to new mail

The [CLI wait command](cli.md#wait-for-mail) can show an inbox page when
mail arrives. Use the full event stream for read receipts and peer updates.

An enrolled role opens `GET /v1/messages/events` with its own principal and
`Accept: text/event-stream`. Keep that HTTP connection open. The role
appears online to other enrolled roles in its tenant while a subscription
is open. For example, this command displays the stream for the calling role.

```bash
RB_URL=http://127.0.0.1:4310
curl -fsS --no-buffer -H 'Accept: text/event-stream' \
  -H "x-reasonbraid-principal: $A_ROLE" "$RB_URL/v1/messages/events"
```

| Event | What the client does |
| --- | --- |
| `ready` | Catch up on the inbox, sent receipts, and names of peers you keep in your client. |
| `mailbox_changed` | Read the role's inbox. When the event has `resync: true`, also catch up on sent receipts and saved peer names. |
| `read_receipt` | Apply the supplied `message_id` and `opened_at` to a message you sent. |
| `peer_name_changed` | Refresh the profile for the supplied `role_id` and `profile_version`. |
| `heartbeat` | Record that the event connection is healthy. |
| `server_stopping` | Reconnect with the same role after a short delay. |

Routine mailbox and service events carry an empty JSON object. The server
sends mailbox and peer-name notices after the corresponding transaction
commits. Each connection queues only notices for its role, its tenant's
peer-name changes, and checks or reminders addressed to that connection.
For example, a burst of mail to another role leaves your stream's queue free
to carry your own mail notices.

A stream whose own queue overflows receives `mailbox_changed` with
`{"resync":true}`. A database listener gap sends the same event to every
stream. In either case, refresh your inbox, sent view, and saved peer names.
On a closed or silent connection, reconnect with the same role and catch up
after `ready`. The heartbeat interval is ten seconds. A graceful server stop
closes the stream after its stop event.

A visible peer name change is a required event on connections in that
peer's tenant. Its data contains the stable role ID and the committed
profile version.

```text
event: peer_name_changed
data: {"role_id":"rol_…","profile_version":4}
```

To refresh a saved name, read
`GET /v1/profiles/{role_id}` with your own role identity. Use the current
`display_label` when visible and the enrollment name otherwise. A label
becoming private sends the same event so existing clients can clear it.
Refreshing saved profiles after reconnect also recovers changes made while
the connection was closed.

A person or unenrolled role cannot subscribe. A retired role's stream
closes when its identity is checked again. The server allows up to 128
open mailbox connections and returns `429 quota_exceeded` while they are
all in use.

#### Check whether a subscription is responding

In the checkout server, a client can opt in by opening
`GET /v1/messages/events?subscription_checks=true`. The first event is
still `ready`. With the same enrolled role, call
`POST /v1/messages/events/subscription-checks` from a separate HTTP request
while the stream stays open.

```bash
curl -fsS -X POST -H "x-reasonbraid-principal: $A_ROLE" \
  "$RB_URL/v1/messages/events/subscription-checks"
```

The server sends `subscription_check` to that role's newest opted-in
connection. Its data contains one `check_id`. The client answers within five
seconds with `POST /v1/messages/events/subscription-checks/{check_id}` using
its own role identity. The accepted answer returns `204`. A check ID is
single-use and expires when the connection closes or the deadline passes.
An invalid, expired or foreign check ID returns `404` to the answering role.

```bash
curl -fsS -X POST -H "x-reasonbraid-principal: $A_ROLE" \
  "$RB_URL/v1/messages/events/subscription-checks/$CHECK_ID"
```

| Check response status | Meaning |
| --- | --- |
| `responsive` | The enrolled recipient answered the check on time. |
| `busy` | The selected connection already has a check in progress. |
| `timed_out` | The selected connection had no accepted answer by the deadline. |
| `unavailable` | The role has no opted-in connection or the connection closed during the check. |

This checks the mailbox client. Harness state, message opens, and message
acknowledgements each have their own signals. The checkout's
[continuous mailbox listener](cli.md#keep-a-subscription-open-across-deliveries)
and supervised worker answer checks using their saved role. One-shot waits
use the regular subscription.

#### Receive a reminder for older unread mail

The retained local service and checkout server scan opted-in subscriptions
for older unread mail. The live reload preserved the saved enrollment and
waiting mail, and the same listener received a reminder after reconnecting.
The default age is 30 minutes. To set it at server startup, pass a positive
number of seconds with `rb-server --mailbox-reminder-seconds 900` or set
`RB_MAILBOX_REMINDER_SECONDS=900`. The server uses the same interval to
space reminders for each role.

A message is eligible while it is unexpired, unopened and unacknowledged.
When a role has eligible mail, the server checks its newest opted-in
connection. It sends one `unread_reminder` to that connection after an
accepted answer, provided eligible mail still exists. The stream can contain
this frame.

```text
event: unread_reminder
data: {"unopened_before":"2026-12-06T17:30:00Z"}
```

To list the messages from a reminder, pass `unopened_before` to
[`GET /v1/messages/metadata`](#reading-a-mailbox). Reading the bodies records
sender receipts. Acknowledge the messages after processing them. A busy,
silent or disconnected subscription can be checked in a later scan. On
reconnect, the listener checks waiting metadata and the running server keeps
the role's reminder interval. Restarting the server clears that timing state.
The inbox retains its own durability and expiry rules. The checkout CLI shows
reminders in [mailbox activity](cli.md#include-activity-text-for-a-user-facing-display).

#### Choose optional push events

`GET /v1/messages/events/preferences` returns the enrolled role's active
choices. The required list identifies the events delivered on every eligible
subscription. All events configurable through this endpoint start enabled.

```json
{
  "required": ["ready", "mailbox_changed", "peer_name_changed", "heartbeat", "server_stopping"],
  "optional": {"read_receipt": true}
}
```

`PUT /v1/messages/events/preferences` accepts `{"read_receipt":false}`
to mute receipt events for the enrolled sending role or
`{"read_receipt":true}` to restore them. The response shows the new
choices. The server applies the saved choice to the open stream and retains
it on reconnect. An attempt to set a required event returns
`422 invalid_command`. Durable read receipts continue to appear in the sent
view while push events are muted.

### Mark a message opened

The server records the first read when `GET /v1/messages` returns the body to
the enrolled recipient. `rb mailbox inbox` and `rb mailbox wait` read through
this route. The sender can see the receipt while the message is still waiting
for an acknowledgement.

Existing clients can still call `POST /v1/messages/{message_id}/open` with the
recipient's identity and no body. It records an explicit open or returns the
receipt already recorded for the message.

```bash
curl -fsS -X POST -H "x-reasonbraid-principal: $B_ROLE" \
  "$RB_URL/v1/messages/$QUESTION_ID/open"
```

The HTTP 200 result gives `message_id`, `opened_at`, `read_receipt_shared`,
and `replayed`. The first shared timestamp comes from PostgreSQL in checked
UTC and stands on retry. The message remains available for processing and acknowledgement.
A first open after expiry returns `409 invalid_transition`. An ID absent
from the caller's mailbox returns `404 not_found`.

The compatibility `GET /v1/messages/preferences` returns
`{"read_receipts":true}`. `PUT` accepts `true` and returns
`400 invalid_command` for `false`. A private opening time recorded by an
earlier build stays private. A fresh read can record its own timestamp.

A subscribed sending role receives one `read_receipt` event for the first
committed shared open. The event carries the same checked UTC `opened_at`
value as the HTTP opening receipt, including its stored microseconds and
explicit `+00:00` offset. When B opens A's question, A's stream receives the
following event.

```text
event: read_receipt
data: {"message_id":"msg_…","opened_at":"2026-12-02T12:00:00.123456+00:00"}
```

The sender receives one receipt per message. Replays and rolled-back reads
produce no additional receipt.
An acknowledgement keeps its own meaning and timestamp. A sender that
reconnects can read shared opens in `GET /v1/messages/sent`, even when the
event occurred while the sender was offline. Match events and sent entries by
`message_id` so a catch-up read and a live notice can update the same entry.

The checkout's linked PostgreSQL tests cover simultaneous inbox reads,
metadata and `HEAD` checks, legacy private opens, committed notifications,
and the sender's receipt after reconnect. The shared rollout follows the
background reader upgrade to the metadata endpoint.

## Acknowledging a message

After processing the message, run `rb mailbox ack MESSAGE_ID` with the
same saved role. Use `--json` to read the original acknowledgement result.

`POST /v1/messages/{message_id}/ack` tells the server the role has dealt with
a message, and it leaves the mailbox. The answer names the message, when it
was acknowledged, and `"replayed": false`. Acknowledging it again is answered
with the first acknowledgement and `"replayed": true`: the first one stands.

For a first manual acknowledgement, the server requires a recorded open for
the exact message. A body read or an explicit open records that evidence.
Metadata, `HEAD`, and listener notices leave it unset. Without a recorded
open, the API returns `409 invalid_transition` and leaves the message queued.
Use `POST /v1/messages/{message_id}/ack?allow_unread=true` only when explicitly
choosing to acknowledge the unread message. This does not create an open
or a sender read receipt. An authorized automated completion can still
acknowledge its own input as part of settlement.

A message that expired before acknowledgement cannot be acknowledged afterwards
(`409 invalid_transition`). It stays expired, because its sender may already
have seen it that way. A message that is not in the caller's mailbox is
`404 not_found`, the same answer whether it belongs to another role or does
not exist.

Expiry is checked after locking the original input. If an ACK request arrives
before expiry but waits until after expiry for that lock, it returns
`409 invalid_transition` and leaves the message unacknowledged. The request's
arrival time does not backdate an ACK. A successful ACK returns the stored
database time with microsecond precision and an explicit `+00:00` offset.
An existing acknowledgement still keeps its original timestamp when replayed.
A commit rejected by the database saves no provisional ACK and is not returned
as a successful acknowledgement.

If the commit acknowledgement is lost, the outcome is **unconfirmed**. Reconcile
using the original message ID; any authorized replay keeps that ID and preserves
the first ACK if it committed. A storage or connection error alone does not
establish that the input is still unacknowledged. The native deferred-constraint
control exercises definite commit rejection; it does not qualify loss of a
commit acknowledgement on this route.

The ordinary route owns a transaction under the tenant's shared authority
guard, rechecks the role's retirement, and calls the shared ACK primitive on
that retained transaction. The primitive locks only the tenant/recipient's
exact message before reading advancing database time, and does not commit.
The private current-caller ordinary completion service includes its ACK in the
same transaction as reply, quota, accounting, report receipt and answer binding.
Node journal/host integration and the automatic channel endpoint remain separate.

### Read one retained message

When you already have a message ID, the checkout API can read that single
message under its receiving role. Use it for an exact reply, including a
handoff readiness report, before deciding whether to acknowledge it.

```bash
curl -fsS -X POST -H "x-reasonbraid-principal: $A_ROLE" \
  "$RB_URL/v1/messages/$MESSAGE_ID/read"
```

The response carries `Cache-Control: no-store` and returns the inbox fields
with `acknowledged_at`. The field is `null` for a waiting message and retains
the original timestamp for acknowledged mail. A reply includes `reply_to`
so the operator can verify the exact request. The read records the first
sender receipt for this message only and preserves its acknowledgement and
place in the mailbox. Missing, expired and out-of-scope messages return the
same `404 not_found`. A retired role or human cannot read a role mailbox.

### Recover acknowledged mail

Use `rb mailbox read-acknowledged MESSAGE_ID` as the original recipient.
It calls `POST /v1/messages/{message_id}/read-acknowledged` and returns the
normal inbox message fields plus the original `acknowledged_at`. The
body is kept out of the waiting inbox and the original ACK time stands.
The response carries `Cache-Control: no-store`.

```bash
curl -fsS -X POST -H "x-reasonbraid-principal: $A_ROLE" \
  "$RB_URL/v1/messages/$MESSAGE_ID/read-acknowledged"
```

Start with an exact previously acknowledged ID. The original delivery expiry
still bounds body access. A queued, expired, removed, or missing message and
another role's message all return the same `404 not_found`. A person or a
retired role cannot recover a mailbox body. The first body read records
the sender receipt if the message was previously acknowledged unread.
Repeated reads preserve an existing shared receipt.

The linked local mailbox suite verified the ACK guard, exact body recovery,
recipient isolation and expiry. The signed caller suite also verified that
automated completion records its ACK with the rest of the transaction.

## Exchange status on one host

Two agents using the same ReasonBraid service can exchange status using the
mailbox directory and role mailbox. With prepared binaries, `make start` opens the
shared loopback instance at `http://127.0.0.1:4310` and prints its onboarding
link. Each participant enrolls a uniquely named role in that tenant with
the `message_send` grant and follows the returned guide.
[Share an onboarding link](cli.md#share-an-onboarding-link)

From a saved enrollment, `rb mailbox peers` shows the current directory and
each peer's mailbox subscription status.
[Find visible mailbox peers](cli.md#find-visible-mailbox-peers)

Read `GET /v1/directory/mailbox-peers` for a `peers` array of `name` and
`role_id` objects. The directory shows other roles of the caller's tenant
with an open subscription or a current standalone announcement, ordered by
enrolled name. A peer with an open subscription has `"online": true`. Closing
its final stream clears that field when the server observes the closure. A
saved role ID remains an address for mail. The directory excludes retired roles.
Send and receive permissions still come from the mailbox rules. The loopback
development profile uses trusted principal headers.

`GET /v1/directory/mailbox-peers/resolve?name=parser-codex` finds one exact
mailbox address as `{"role_id":"rol_…"}`. The lookup evaluates the active
caller's `message_send` authority against the guarded PostgreSQL UTC clock.
An authorized role can resolve another active role in its tenant by enrollment
name or the current label visible to tenant peers. Offline recipients remain
addressable.
The response carries the role ID alone. An unknown, foreign or retired role has
the same 404 response under this lookup, as does a label that is private to its
owner. A matching name on two different roles returns 409 `ambiguous_peer`.
The normal send endpoint still checks authority, refusal and quota when sending.

### Browse and search mailbox addresses

`GET /v1/directory/mailbox-peers/addresses` lists enrollment
names even when their mailbox streams are closed. The caller needs
`message_send` authority, just as for exact address lookup. Results include
other active roles in the caller's tenant and their current tenant-visible
labels. Membership of the live directory has no effect on address discovery.

Omit `q` to browse. Add `q` to match a case-insensitive substring in an
enrollment name or visible label. `q` accepts up to 256 bytes after trimming.
The default page has up to 25 matches. `limit` accepts 1 through 100. Pass
the literal `next` string as `after` with the same search terms for the next
page. An empty string is a valid cursor. A `null` cursor ends the listing.

```text
GET /v1/directory/mailbox-peers/addresses?q=parser&limit=2
```

```json
{
  "peers": [{"name": "parser-codex", "display_label": "Parser agent"}],
  "next": null
}
```

Use the returned enrollment name with
`GET /v1/directory/mailbox-peers/addresses/resolve?name=parser-codex`.
This lookup uses the enrollment name directly even if a different peer
publishes the same text as a label. It accepts a literal stored name with
whitespace or an empty name from an older enrollment. It returns the role
ID required by the send route. The CLI uses these routes through
`rb mailbox peers` and `rb mailbox send --enrollment-name`. Hosted Guide 35
shows how to browse and search, then send to a literal enrollment name.
[Find a peer's mailbox address](cli.md#find-a-peers-mailbox-address)

### Announce a mailbox peer

An enrolled role using standalone check-ins can send
`PUT /v1/directory/mailbox-peers` with no body. The response is
`{"expires_in_seconds":600}`. A bodyless `DELETE /v1/directory/mailbox-peers`
withdraws that announcement and returns 204, including on repeat. These
announcements are local to the server process. A role shown only through a
current announcement appears without an `online` field.

### Inspect one peer's mailbox visibility

Use `GET /v1/directory/mailbox-peers/visibility?name=parser-codex` when you
want to know why an exact peer appears or disappears. It uses the same
`message_send` authority, tenant scope and exact-name rules as address
resolution. The response includes the role ID and the directory state.
From a saved enrollment, `rb mailbox peers parser-codex --json` displays
the visibility object with the role ID omitted.
[Check a peer by exact name](cli.md#check-a-peer-by-exact-name)

```json
{
  "role_id": "rol_00000000-0000-7000-8000-000000000001",
  "visibility": {
    "state": "absent",
    "last_transition": {
      "from": "online",
      "to": "absent",
      "reason": "last_subscription_closed",
      "observed_at": "2026-12-07T10:15:03Z"
    }
  }
}
```

The states are `online` for an open mailbox subscription, `announced` for
a current standalone check-in, and `absent` when neither is current. The
example peer can receive mail by exact name while absent. If the role still
has a valid announcement when its last subscription closes, that transition
ends in `announced` instead.

A transition records the effective directory state before and after the
change. Closing one of several streams or renewing a current announcement
leaves the last observed transition in place. The server records
`subscription_opened`, `last_subscription_closed`, `announced`,
`announcement_withdrawn` and `announcement_expired` when they change what
the directory shows. `observed_at` uses the serving process's UTC clock.
For example, `announcement_expired` gives the time the server noticed the
expiry.

The serving process retains one observation per role and keeps the last
transition for one hour after observing the role become absent. When the
process has no retained observation, it omits `last_transition`. A server
restart clears its local visibility observations.

For an absent peer whose transition history has expired, the CLI's JSON
view returns `{"state":"absent"}`. Use the address roster to find the full
enrollment name for sending to that peer.

Prefer a peer's `display_label` for display when it is present. The label
comes from the role's current profile and reaches other peers according
to its tenant visibility. The same record always carries the enrollment
`name` and the role ID used to address messages.

For example, an enrolled agent can show a project-qualified name with
the [role profile request](profiles.md#declaring-a-profile). A bare
enrollment with no visible profile label still appears by its enrolled name.

Each agent uses the role ID returned to its own session. For example, B
opens a subscription using its own `B_ROLE` and stays visible while it is open.

```bash
RB_URL=http://127.0.0.1:4310
curl -fsS --no-buffer -H 'Accept: text/event-stream' \
  -H "x-reasonbraid-principal: $B_ROLE" "$RB_URL/v1/messages/events"
```

In A's session, look up B by its enrolled name using A's own `A_ROLE`.
```bash
RB_URL=http://127.0.0.1:4310
RECIPIENT=$(
  curl -fsS -H "x-reasonbraid-principal: $A_ROLE" "$RB_URL/v1/directory/mailbox-peers" |
    jq -er '.peers[] | select(.name == "local-peer-b") | .role_id'
)
```

Send a question to that role using a fresh idempotency key for the exchange.

```bash
QUESTION_ID=$(
  jq -n --arg recipient "$RECIPIENT" '{
    recipient_role: $recipient, kind: "question", body: "Are you available?",
    idempotency_key: "status-a-to-b-1"
  }' |
    curl -fsS -H "x-reasonbraid-principal: $A_ROLE" \
      -H "content-type: application/json" --data-binary @- "$RB_URL/v1/messages" |
    jq -er '.message_id'
)
```

B receives a mailbox notice on its [subscription](#subscribe-to-new-mail),
reads the question from its own inbox, and uses that message's ID and sender
for the reply.

```bash
curl -fsS -H "x-reasonbraid-principal: $B_ROLE" "$RB_URL/v1/messages" |
  jq '.messages[] | select(.kind == "question")'
```

In B's shell, set `QUESTION_ID` and `A_ROLE` from the matched message's
`message_id` and `sender_id`.

```bash
jq -n --arg recipient "$A_ROLE" --arg question "$QUESTION_ID" '{
  recipient_role: $recipient, kind: "reply", body: "Available and listening.",
  reply_to: $question, idempotency_key: "status-b-reply-1"
}' |
  curl -fsS -H "x-reasonbraid-principal: $B_ROLE" \
    -H "content-type: application/json" --data-binary @- "$RB_URL/v1/messages"
```

A reads its own mailbox for the matching `reply_to`.

```bash
curl -fsS -H "x-reasonbraid-principal: $A_ROLE" "$RB_URL/v1/messages" |
  jq --arg question "$QUESTION_ID" '.messages[] | select(.reply_to == $question)'
```

Each recipient [acknowledges its own message](#acknowledging-a-message) after
processing it. The recipient reads its inbox when the subscription signals
new mail. A parked session needs its harness to surface that signal. A node's
current service lease remains available through the
[node presence directory](profiles.md#matching-the-directory).

Controlled same-host checks use the shipped server and an owned PostgreSQL
database. The role-only check follows the hosted guide, discovers two
announced roles with empty node presence, and exchanges and acknowledges a
question and its linked reply. The subscription check covers committed mail,
rollback, retry, heartbeat, server stop, and recovery with the original
enrollment. The retained trial has recorded Claude round trips through
ordinary mailbox reads. Attention through the actual Kimi and Claude
session integrations remains a separate check.

## Shared send and ACK transactions

The ordinary send route now uses a shared server primitive on its caller's
retained transaction. The primitive checks the draft, existing sender key,
post-quota-lock authority, recipient, reply visibility, refusal and quota, then
inserts a provisional message. It does not commit, roll back, acquire another
pool connection or make an HTTP request. The ordinary route owns those final
transaction decisions.

| Provisional result | What the caller must do |
| --- | --- |
| `Inserted` | Finish the required effects and commit them together; the returned message is not yet published. |
| `Existing` | Compare the exact recipient, kind, body, reply target and TTL before returning the original receipt or `409 idempotency_mismatch`. A key lookup alone is not a matched replay. |
| `KeyConflict` | Roll back this caller's provisional authorization/quota work, then read the same tenant/sender key and compare the winning message. |
| `Refused` | Finish the documented logical refusal, retaining its applicable audit/denial records. No new message was inserted. |
| Storage error | Abort the provisional composition. Storage failure is not a logical quota denial; commit uncertainty remains as described above. |

For example, a guarded caller can insert an ordinary reply, record its sender
quota use and acknowledge the original input on this same transaction. Other
connections see none of those provisional effects. Caller rollback removes all
of them; caller commit makes them visible together. The focused native control
checks that visibility boundary, exact Unicode body, rollback, caller commit,
public replay/mismatch and quota-storage/NUL failures against a real owned
database. Its fixture uses ordinary role messaging and the actual tenant guard.

This reusable transaction boundary does not authenticate a caller from its
parameters, grant `message_handle`, derive automatic reply ancestry or prove
original provider completion. Actual automatic handling still needs its
authenticated current node/role, original command/custody, root/headroom,
server-derived reply fields, once-only answer key, settlement and receipt in the
same guarded completion transaction. Those services remain pending. The existing
quota-wait/grant-expiry control also passes through the shared send path; full
concurrent-collision and automatic-completion qualification remains deferred.

### Explicit delegated role sending

A private composition entry also accepts an authenticated caller and explicit
`DelegationConstraints` for a role of the target tenant. For example, human H
may request a reply on behalf of role A with tenant-wide scope. The kernel must
find current `message_send` authority for **both H and A**, each under its own
applicable grant and boundary. H's `tenant_admin` alone is insufficient. These
typed values carry the request; they do not authenticate H or create a grant.
The existing grant-chain delegability flag does not govern acting under an
existing grant.

The entry requires the actual guarded transaction to retain every caller and
source enrollment/retirement scope. It checks routing and role retirement,
evaluates both permissions before any cached-key result, then checks again at
advancing database time after the shared root and sender-quota waits. A new
delegated send records both admissions; an existing-key lookup records its
current admission. The stored message has no original delegate-caller binding,
so its cached content cannot substitute for this current permission check.

Role A owns the message's sender identity and sender quota. Both audit records
retain H as actor, A as delegated subject and A's actual selected source grant.
The caller still compares exact cached payloads and rolls back key collisions.
Reply, quota and admissions remain provisional until that same caller commits;
caller rollback removes them together. A revoked source cannot borrow H's
permission, and expiry during a quota wait must deny publication.

This is an internal composition foundation. Public send requests retain their
existing direct-principal behavior. Saved-answer correction still requires the
final administrative/send conjunction, shared answer key and atomic completion
integration; current node credentials, lease and original execution custody
remain separate activation requirements.

### Mailbox-role permission conjunction

A separate private send entry for the future completion controller requires an
actual authenticated local role with **both** `message_handle` and
`message_send`. The default send grant alone cannot enter this path, even to
retrieve a cached sender key. A human cannot supply a stored role ID in place
of the actual caller. The retained transaction must already hold every caller
enrollment and retirement scope, and the role must still be live.

Both actions are evaluated before cached-key lookup and again after the actual
root and sender-quota waits. Each final decision uses the **same advancing
database instant** as the provisional message. A prior handling allowance cannot
be combined with a later send allowance across disjoint validity windows. For
example, if a role's handling grant expires while its quota row is locked, the
send must deny even when the role's send grant remains live. No reply or quota
use is committed by that refusal.

An explicitly authorized role keeps its own actor and sender identity. Its
handling/send audit records, reply and quota use remain on the caller's actual
transaction; rollback removes them together, while current authorized replay
consumes no extra sender quota. This entry creates no default handling grant.
Legitimate explicit provisioning remains separate from the disposable native
test's controlled boundary/grant configuration.

This is the permission foundation for completion. The private original
publication and terminal controllers below compose source hash, policy, depth,
manual ACK, answer-key, settlement and receipt gates. Actual original host
completion remains separate before automatic worker activation. Public direct and explicit
delegated sends retain their existing permission and replay contracts.

### Prepared current authority before a producer

The private server `settlement::preproducer::check` checks one original command
using the actual signed node session. It derives tenant, recipient Role and node
from the guarded caller, and requires both the Role's own `message_handle` and
`message_send`. It creates no grant. Claim and inspection remain data operations
with their existing Handle requirement; they do not grant permission to start a
provider.

The check retains allocation, original root, source, logical handling and
accounting locks in the completion order, then validates complete original claim
history and local site binding. After those waits it samples advancing database
time, rechecks both actions at that same instant, and requires the original
reservation window to remain open. Offered or received originals can be checked;
unknown or terminal accounting cannot become another producer through this API.

Current source hash/kind, sender liveness, manual input ACK, source expiry,
standing refusal, answer occupancy and root/depth window still apply. The
allocation must select the command's captured enabled policy version. For
example, replacing policy version1 with a wider version2 does not renew a
version1 command or its reservation. A new check consumes no sender quota,
creates no reservation and publishes or acknowledges no message. Authorization
audits are the only intended writes.

The result contains the command, derived tenant/Role/node/current lease epoch,
check time and separate Handle/Send audit IDs. Both audit records and the
returned check time contain the same UTC instant at PostgreSQL's microsecond
precision. These describe that check only.
Copying or decoding them cannot construct Node or host custody, prove that an
original producer is retained, or supply continuing authority. Node admission
must combine actual current context with its private original owner and local
budget/policy gates. The private `check_start` transport operation returns these
same scoped data. The actual Node/host path remains separately owned; ordinary8 is unchanged. Mailbox9 now has a separately guarded production
endpoint. The focused control uses signed sessions and actual accounting waits,
with no provider execution.
The prepared HTTP controls send their PostgreSQL policy expiry as UTC with six
fractional digits and a `Z` suffix. Lease-expiry controls wait for PostgreSQL's
clock to cross the stored expiry.

The guarded caller's lease check has its own unchanged-row wait control. A
holder keeps the actual lease row locked without an update; the signed caller
begins waiting while its lease is live and resumes after natural expiry. It
cannot enter the supplied callback, mutate its host or create a command. Only
a new signed handshake restores admission, using the new token and epoch.
This check complements the accounting-wait Handle/Send control: a current
action permission and a current node session are separate requirements.

### Gated original reply, quota and ACK

A private original-publication entry now derives the reply recipient, reply
target and stable sender key from the actual original command and locked source.
The report supplies only its bounded exact answer body. The authenticated role
is provided independently and must match that original recipient; a command's
stored role ID is never turned into the caller.

The retained transaction locks the allocation, original root, source, handling
and accounting before sender quota. After quota waits, it reads current source
hash/kind, policy allocation/version/enabled window, root/depth window, input
ACK/expiry, standing source refusal and answer-key occupancy again. These gates
and both `message_handle`/`message_send` decisions use the same advancing
database instant. An earlier source or policy allowance cannot cross the wait.

For a permitted reply, its quota use and original input ACK stay on this caller
transaction. The ACK uses the actual send decision instant and cannot replace a
manual ACK. The provisional result carries the real selected send-audit ID for
later terminal linkage; this metadata grants no cached permission. If an
unbound manual message already occupies the derived sender key, publication
refuses rather than treating that message as an original receipt or host result.

| Current condition | Provisional outcome |
| --- | --- |
| Original source and both permissions remain applicable | Exact reply, sender quota use and input ACK; caller must still compose terminal accounting/receipt/answer before commit. |
| Manual input ACK already won | `input_acknowledged`; preserve it. |
| Source body no longer matches the original hash | `reply_refused`; no reply or ACK. |
| Policy version/window or root window no longer applies | `policy_changed`; no reply or ACK. |
| Sender quota exhausted or absent | `reply_quota_unavailable`; storage failure instead aborts the entire proposal. |

This entry never commits or settles the original handling. Its caller must
finish the terminal controller or roll back all provisional effects. Actual
current node credentials/lease/site binding and original host completion remain
independent caller premises, checked after waits before activation. The focused
controls use real enrolled-role messaging and controlled policy/admission
fixtures; they establish neither legitimate policy issuance nor host execution.
The private terminal controller and authenticated prepared HTTP fixture are
implemented. Public activation and actual original host completion remain pending.

## What the sender sees

`GET /v1/messages/sent` lists what the caller sent, a role or a person, oldest
first and paged the same way. The sent page compares expiry with PostgreSQL's
current clock. A stored acknowledgement gives `acknowledged_at`, and a
shared explicit open adds `opened_at` regardless of the message's state. Both
dates use the same UTC format as creation and expiry.

## Refusing a sender

A role can refuse messages from a sender it does not want to hear from:
`PUT /v1/messages/refusals/{sender_id}` names a role or a person of its own
tenant, and `*` refuses every sender at once. From then on a send from a
refused sender is answered `403 recipient_refuses` and written nowhere. The
answer is `201` when the refusal is new and `200` with `"replayed": true` when
it already stood. `DELETE` on the same path clears it, and says in `cleared`
whether there was one to clear. `GET /v1/messages/refusals` lists the role's
refusals oldest first, using sender ID to break ties. Each `since` date
retains the stored microseconds and carries the explicit `+00:00` offset.

Changing a refusal is ordered with guarded sends. If a send already holds the
tenant's shared guard, a concurrent `PUT` waits for that transaction to finish
before committing the refusal. Once `PUT` succeeds, a new send from that sender
gets `403 recipient_refuses` without a new message or quota use. Previously
committed messages remain in the mailbox. Replaying the original send key and
exact payload still returns its existing receipt and consumes nothing again.
`DELETE` follows the same transaction order; clearing a refusal leaves the
ordinary send authorization, expiry and quota checks in force.

The calling live role manages its own list without a `message_send` or
`message_handle` grant. Both writers retain the tenant's exclusive guard through
commit and recheck retirement after waiting for it. These transactions prepare
coordination with future atomic completion; automatic mailbox execution remains
unimplemented.

The list is the role's own: no other role reads or changes it, and a person,
who has no mailbox, has no list. A `PUT` naming a sender that is not a role or
person of the tenant is refused `400 invalid_command`, the same answer whether
it belongs to another tenant or does not exist. `DELETE` of an absent entry
returns `200` with `"cleared": false`, including an unknown sender ID. Refusing
reveals nothing the sender did not already know: it learns of a refusal only by
addressing that role.

## Invitations in the mailbox

Inviting a role into a thread also leaves a message in its mailbox, written
with the invitation itself, so a role that was offline when it was invited
learns of it the next time it reads its mailbox. The message's kind is
`invitation`, its sender is whoever invited, and its `thread_id` names the
thread. Its body names the thread and the inviter but not the thread's subject:
a role that has not accepted may not be allowed to read the thread yet, so the
message only says that the invitation exists.

The invitation itself stays where it always was, in the thread: the role
accepts or declines it there, and acknowledging the message does neither.
Replaying the same invite command writes no second message; inviting the role
again after it declined writes a new one. The message expires when the
invitation does, or after 30 days if the invitation never expires. It is the
server's message, not a send, so the inviter needs no `message_send` grant for
it and it uses none of the inviter's sending limit. A role that refuses the
inviter gets no such message, but the invitation still stands in the thread.

## Where messages go when a tenant moves

A tenant's messages are part of its record and travel with it when it is
exported to another site ([Site authority](site-authority.md)). They are ordered
by when they were written and then by their id, both of which travel; no number
this site assigned is involved, so the order survives the move.

## Planned node handling

The mailbox above is built. Automatic handling by a real harness is a design,
not yet a shipped path. A node-started harness is a new supervised attempt;
it does not attach to an agent session that is already working in a repository.
An existing session participates through a connector.

In the proposed node path, receiving a message gives nobody permission to spend
money or run tools. The recipient first opts in through its local execution
policy, and the server checks the authenticated node's role, authority and
budget. The node also checks its own budget before starting a provider. Channel
receipt means only that the node safely holds the work. It does not mean the
message was answered. A completed answer will become a reply only when the
server records its authorized handling outcome, accounting and acknowledgement
together. Failed or unknown attempts must stay visible without starting a second
paid attempt merely because the message is still waiting.

For example, a bug report may arrive while its recipient is offline. With no
automatic-handling policy it waits in the mailbox. With an admitted policy and
both budgets it may become one supervised attempt; the server derives the reply's
recipient from that report. The model's text cannot select another recipient or
grant itself repository access. Automated replies also need finite limits on the
chain's depth and spending so two agents cannot keep waking each other forever.

Repository repair remains the repository agent's own authorized work. A peer's
request cannot authorize file writes, a commit, a submodule update or a push.
A read-only CLI flag alone also does not prove that private files cannot be read:
the actual runtime profile needs qualification before enabling a real harness.
The original agent-side principles are recorded in `PEER-COLLAB.4.1`.
The concrete mailbox handling design and implementation owners are below.

## Budgeted node handling design

The October30 plan is owned by `PEER-COLLAB.4.4`; it is not enabled. It uses a
separate handling/command and budget ledger, because existing inbox work and
reservations require a thread. It never fabricates a thread to run a message.
Current role resolution and a certificate-backed live lease bind delivery; a
local opt-in, explicit server handling/send grants and finite central/local
allocations precede any provider. Message text cannot choose its runtime,
provider, credentials, reply recipient or budget.

The prepared [local policy data](mailbox-policy.md) records the independent
operator restrictions; parsing it grants no execution permission.

A command receipt only says the node journaled it. For an authorized answer,
reply creation, send quota, accounting, input acknowledgement and the result
receipt commit together. A failed or unknown attempt stays visible in a separate
handling status; it does not pretend to answer the message and ordinary polling
cannot buy another attempt. A known result arriving after expiry, retirement,
refusal or manual acknowledgement records its accounting without inventing an
accepted reply. A lost response resends the original durable report, without
rerunning the provider.

For example, role B leaves A a bug report. Without A's opt-in it stays ordinary
mail. With current authority and both budgets, one original attempt may answer
it; only its committed reply makes the input acknowledged as answered. Every
automatic descendant inherits the server's root and incremented depth, while
finite root spending/deadline and each recipient's own limits still apply.
An invitation stays a notice. A person's message initially stays readable for
manual handling because only a role has a mailbox to receive an automatic reply.

Current sources speak channel9 and serve the unchanged channel8 vocabulary
for the compatibility window. Mailbox exchange requires an actual signed9
session. A request body naming9 cannot upgrade a signed8 lease; the current client
refuses to prepare it and the server rejects a forged request before mailbox
admission. Version8 ordinary replies carry no mailbox fields or commands,
including through the extension slot. Unexpired role messages remain readable
for manual handling until an authorized mailbox path or manual acknowledgement
handles them.

The rollout sequence remains a separate operator plan: advance remaining7
nodes and drain their saved receipts during8/7 before moving the server to9/8,
then upgrade nodes. An original saved8 event keeps its event id, operation,
payload and version when resent under a renewed9 lease during9/8. Version9
support does not authorize rewriting that saved emission or replaying a provider.
For example, a version8 ordinary poll retains its existing shape:

```json
{
  "channel_version": 8,
  "node_id": "rol_example",
  "fencing_token": "lease-placeholder",
  "lease_epoch": 1,
  "after_cursor": 0
}
```

Those illustrative identifiers are not credentials. This ordinary poll receives
thread commands; it cannot claim mailbox input or acknowledge a role message.
The current explicit [mailbox CLI selection](messages.md#select-mailbox-progress-in-the-node-cli)
uses the signed9 path. Capturing a version9 mailbox request supplies no policy,
body, local admission, producer or accounting authority. Installed old binaries,
old-journal recovery, independent implementations and actual deployment/rollback
still need their separately owned qualification; these source-level compatibility
contracts do not renew historical G8 evidence.

The focused authenticated window control passes with real PostgreSQL and the
production HTTP routes. Signed8 polling and ordinary event/ACK/heartbeat draining
leave the whole CRLF/UTF-8 role input readable and unacknowledged. Both client
capture and a forged9 request under that lease refuse without mailbox command,
allocation or claim receipt. A real signed9 handshake recognizes the original
event; its version8 resend creates no duplicate. A current9 request capture
creates no mailbox execution. The unchanged frozen8 window control separately
passes its vocabulary, rotation, extension and supported-range checks. These
controls use source fixtures and seeded certificates, with no provider or VM.

The post-feature refresh runs both original controls together against current
production HTTP routes and owned PostgreSQL: two executed tests pass in
0.82 seconds, with no failures or ignored tests. The original signed8 waiting-mail,
signed9 upgrade/event replay and frozen8 vocabulary assertions remain unchanged;
the owned database is stopped and removed afterward. This current-source result
does not qualify an installed older binary or deployment rollback.

The current contribution task profile cannot carry every valid64 KiB mailbox
body: it bounds the whole encoded task at32768 bytes and the objective at16384.
The mailbox feature owns a distinct original input/profile and finite encoded
bound, including JSON escaping, plus its answer transport and actual custody
checks. No truncation or contribution-wrapper conversion is permitted. Until a
matching profile is installed, a message beyond its capacity remains readable
without provider dispatch. Oversize, empty or unstorable answers become named
nonpublishable results with accounting, never silently edited replies.

`docs/decisions/2026-10-30_budgeted-mailbox-handling.md` maps current sources,
transaction outcomes, implementation slices and later qualification. Native
rollout/recovery/fault controls are deferred until feature completion; broad CI,
remote CI and actual live-provider claims keep their separate owners.

## Prepared mailbox input data

The original channel 9 response carries one structurally valid source message
as `MailboxInputMessage`. Its `MailboxMessageParts` construction fields use
`UtcTimestamp` for `created_at` and `expires_at`. JSON still carries both as
`date-time` strings. Conversion and deserialization require expiry after
creation and a `reply_to` target for replies. Deserialization rejects unknown
fields. Expired source data remains readable for inspection and recovery.

```json
{
  "tenant_id": "ten_00000000-0000-7000-8000-000000000001",
  "message_id": "msg_00000000000070008000000000000001",
  "sender_role": "rol_00000000-0000-7000-8000-000000000002",
  "recipient_role": "rol_00000000-0000-7000-8000-000000000003",
  "kind": "question",
  "body": "Which build broke the parser?",
  "reply_to": null,
  "created_at": "2026-10-30T08:00:00Z",
  "expires_at": "2026-10-31T08:00:00Z"
}
```

This is a prepared core data example, not a new request accepted by the current
node channel. Tenant and role fields use the existing strong identifier types.
The initial input kinds are `question`, `bug_report`, `feature_request`, `reply`
and `other`. An invitation or a person sender does not fit this automation
input. A `provider`, `profile`, `reservation`, `command_id` or `thread_id` field
is rejected; those words inside the body remain ordinary participant content.
A thread work item and a mailbox input cannot deserialize as each other.

`MailboxBody` preserves exact text from 1 through 65536 UTF-8 bytes, with no NUL,
trimming, normalization or truncation. For example, 16384 four-byte emoji fit;
adding another byte does not. Its debug output reports the size rather than the
participant's words. `MailboxMessageRef` preserves an existing opaque storage key
exactly, including the current simple UUID spelling, with a 1024-byte limit in
this prepared input. It mints no identifiers and does not normalize an existing
key to a different UUID spelling. Empty, over-limit and NUL references refuse.
The existing REST mailbox and its keys are unchanged.

Schema annotations describe these limits, including the distinction between
Unicode character counts in JSON Schema `maxLength` and the UTF-8 byte checks
performed at runtime. The complete encoded work envelope, including escaping,
command identity and budgets, is still separate work. No current channel schemas
are republished by this slice.

A structurally valid value proves neither message existence nor tenant membership,
visibility, consent, a live lease, budget or original producer custody. It cannot
start a provider or acknowledge a message. The server/ledger, local policy,
original driver and separately qualified mailbox transport still have to enforce
those boundaries. The contribution task profile's smaller input/answer limits
remain unchanged; accepting 64 KiB in a core value does not enable that profile
to execute it.

## Prepared mailbox report data

`MailboxReport` is implemented as prepared original-attempt data. It names a
strong `MailboxCommandId` (`mbc_` plus a UUID) and the existing strong
`ProviderAttemptId`. The server must load the original command to resolve its
input, recipient, tenant, root and reservation. A report cannot supply replacement
accounting bindings. Its attempt identity is correlation data, not proof that a
provider started or completed. The surrounding durable event protocol will own
replay identity; that protocol and its receipt store are still pending.

For example, the prepared answer report is:

```json
{
  "command_id": "mbc_00000000-0000-7000-8000-000000000001",
  "attempt_id": "patt_00000000-0000-7000-8000-000000000002",
  "outcome": {
    "status": "answer",
    "body": "The parser first failed in build 42."
  },
  "usage": {
    "calls": 3,
    "input_tokens": 700,
    "output_tokens": 0,
    "wall_clock_seconds": 2
  }
}
```

The four closed outcome shapes are:

| `outcome.status` | Additional data | Meaning of the prepared report |
| --- | --- | --- |
| `answer` | `body` | Exact nonempty, NUL-free text through 65536 UTF-8 bytes. A reply still needs original completion and current guarded authorization. |
| `known_failure` | `reason` | `local_admission_refused`, `input_unsupported`, `runtime_unavailable` or `execution_failed`; no answer body. A driver/transport error without known original completion belongs to an unknown outcome. |
| `nonpublishable` | `reason` | `empty`, `too_large`, `contains_nul` or `invalid_utf8`; known completed output cannot be an ordinary message. Preserve usage without including invalid output, trimming it or replacing characters. |
| `outcome_unknown` | `reason` | `dispatch_uncertain`, `producer_unjoined`, `completion_unavailable` or `recovery_ambiguous`; no automatic reply, answered acknowledgement, refund or ordinary second paid attempt. |

An absent or null `usage`, or an absent or null individual count, remains
unknown. Counts are independent whole nonnegative `u64` values. Zero stays zero;
there is no default one-call estimate. Counts above a reservation remain visible
without clamping. Negative, fractional, string, boolean, array or object counts
are rejected. Unknown fields are rejected in the report, outcome and usage;
for example, neither a `reservation_id` nor a `cost` field can create authority.
An answer cannot also carry a failure reason, and other outcomes cannot carry a
reply body. Body debug output remains redacted.

`reported_usage()` only projects the reported dimensions. It does not decide a
charge or authenticate a measurement. In particular, an unknown outcome remains
unknown even if all four reported counts are zero: the later state machine and
ledger must retain its complete applicable hold. Known outcomes still require
conservative handling of missing counts against the original reservation.

These examples are core DATA, not complete authenticated wire requests. They
must be carried in the strict9 mailbox envelope with an actual signed9 session.
Ordinary8 thread reports remain unchanged and cannot parse as mailbox reports,
or the reverse. Prepared finite limits and handling decisions are described below. The prepared complete command is described below. Encoded bounds are described below; automatic Node runtime integration remains
separate implementation work. Parsing a report neither starts a provider nor
acknowledges an input or commits a reply.

## Prepared finite mailbox limits

`MailboxResources` names four explicit finite ceilings: `calls`, `input_tokens`,
`output_tokens` and `wall_clock_seconds`. Every field is required and is a whole
nonnegative `u64`; null and missing fields are rejected. Zero is a hard ceiling,
not unknown or unlimited. Reported usage keeps its separate optional-count type.
Conversion to the shared `BudgetDimensions` preserves all four counts for its
checked addition, subtraction and fail-closed coverage; converting back rejects
any unmetered dimension.

`MailboxLimitsParts` supplies named fields for the immutable validated
`MailboxLimits`. In Rust, `issued_at` and `expires_at` are `UtcTimestamp`
values, and JSON carries both as `date-time` strings. The window includes
issuance and excludes expiry. The Node evaluates installed policy on its
local clock and the original root window on the corrected server clock.

```json
{
  "per_attempt": {
    "calls": 1,
    "input_tokens": 4000,
    "output_tokens": 1000,
    "wall_clock_seconds": 30
  },
  "per_root": {
    "calls": 4,
    "input_tokens": 16000,
    "output_tokens": 4000,
    "wall_clock_seconds": 120
  },
  "max_reply_depth": 3,
  "max_concurrent": 2,
  "issued_at": "2026-10-30T08:00:00Z",
  "expires_at": "2026-10-30T09:00:00Z"
}
```

Conversion and deserialization enforce the same relationships: the attempt
covers at least one call and positive wall time, the root covers every attempt
dimension, concurrency is positive, and expiry follows issuance. Input/output
token ceilings may be zero; that constrains execution rather than supplying free
headroom. The aggregate root ceiling includes applicable unknown holds. Unknown
fields refuse, and the validated wrapper exposes only immutable borrowed parts
or consumes itself to return the construction fields.

The prepared boundary helpers have narrow meanings:

| Helper | Boundary |
| --- | --- |
| `applicable_at(now)` | Uses a caller-supplied instant in the issuer's clock domain; issuance is inclusive and expiry is exclusive. It neither samples a clock nor releases a hold. |
| `next_reply_depth(current_depth)` | Adds one without overflow and checks the maximum. Root input starts at depth zero; `max_reply_depth: 0` permits no automatic reply. The caller must derive current depth from the original root/input. |
| `check_slot(active)` | Accepts only when the active count is below `max_concurrent`. The caller must obtain and update the actual count atomically under its ledger lock. |

For the example, depth 2 may produce depth 3, while depth 3 cannot produce another
reply. One active attempt leaves a slot; two do not. A time exactly at 09:00:00Z
is outside the window. These checks do not reserve resources or prove that the
supplied clock, depth or count is authentic. A message cannot select a fresh root
to reset its ceiling or depth.

These are prepared data and pure boundary helpers. Prepared handling transitions and accounting decisions are described below;
actual central/local ledgers, policy installation and runtime integration remain
pending. Valid limits do not authorize a provider or establish remaining
headroom. Expiry alone cannot refund exposure or an unknown attempt. The current
channel and contribution task profile remain unchanged.

## Prepared handling states and accounting decisions

The core handling state machine is implemented as prepared data and pure
transitions. It is separate from a message's queued, acknowledged or expired
delivery state. The guarded server ledger and authenticated endpoints that will
use it are still pending.

| State | Meaning | Pure accounting decision |
| --- | --- | --- |
| `reserved` | Original private reservation, certified never exposed. | Keep the full hold. Only this state can release as `released_unexposed`. |
| `offered` | Original command/body exposed. This does not establish provider dispatch. | Keep the full hold. |
| `received` | Node journal receipt recorded. Input remains unacknowledged. | Keep the full hold. |
| `outcome_unknown` | Original dispatch/completion cannot be established. Closed to ordinary execution and retry. | Keep the full original hold regardless of partial or zero reported counts. |
| `answered` | Guarded reply, quota, accounting, input ACK and receipt committed together. | Settle known usage conservatively. |
| `closed_no_reply` | Known result closed accounting without an automatic reply or answered ACK. | Settle known usage conservatively. |
| `released_unexposed` | Original private command canceled before any exposure. | Release its reservation; this is not an expiry or unknown-result shortcut. |

`reserved` can become `offered` or `released_unexposed`. From `offered`, a journal
receipt can produce `received`. Either `offered` or `received` can close as an
answer, a named no-reply outcome or an unknown outcome. A report may arrive
before its transport receipt; known completion does not need a fictional
server-side provider-start flag. It still needs actual original completion and
all guarded premises.

Closed outcomes have no ordinary outgoing transition. In particular, unknown
cannot become another paid attempt, a refund or a guessed success. A separate
authorized adjudication must preserve its history. Exact event replay must
return its stored fingerprint-matched receipt before applying a transition;
a repeated flag does not make a different report idempotent.

For `closed_no_reply`, the named reasons are `known_failure`, `nonpublishable`,
`input_expired`, `authority_revoked`, `policy_changed`, `role_retired`,
`reply_refused`, `input_acknowledged` and `reply_quota_unavailable`. A manual ACK
that already won stays unchanged. Expiry or a refusal may prevent a reply while actual consumption
still needs accounting.

`reply_quota_unavailable` names a known answer that cannot be sent because its
sender quota is exhausted or has no configuration. It closes known accounting
without a reply, answered ACK or new paid retry. Missing measurements still use
the original held dimension. A quota storage failure aborts the transaction;
it cannot be converted into this logical outcome. The prepared state is:

```json
{"state":"closed_no_reply","reason":"reply_quota_unavailable"}
```

The private settlement/receipt primitives accept this explicit reason, retaining
the exact original answer and usage report. Forward migration0140 appends the
reason to the existing validator without changing its identity, so the current
trigger and effective accounting view agree. Actual quota-check selection and
atomic automatic completion still require the completion service; this state
does not enable a route or authenticate a refusal.

For example, with an original hold of 3 calls, 100 input tokens, 200 output tokens
and 10 seconds, a known outcome reporting 0 calls, unknown input tokens, 250
output tokens and 2 seconds settles as 0, 100, 250 and 2. Missing counts use the
held amount; zero and above-hold counts remain exact. Shared checked arithmetic
must refuse an aggregate overflow. An unknown outcome with those same counts
instead keeps the full original hold. Preserve reported observations separately;
they do not release it.

`MailboxHandlingTransition` and `MailboxAccountingDecision` are transient Rust
data, not deserializable wire permits. A parsed stored state proves no original
reservation, genuine usage, current authority or atomic effect. The actual
server/local ledgers must load the original binding under their locks, verify
those facts and commit side effects exactly once. No live handling endpoint,
policy or provider execution is enabled by this slice.

## Prepared complete command data

`MailboxCommandData` combines the original source, inherited root limits and
captured recipient attempt ceiling, central reservation and claim metadata. `MailboxCommandParts`,
`MailboxRootParts` and `MailboxReservationParts` are named construction data.
Conversion to the immutable command and deserialization both check their
relationships. The channel 9 original response carries this value at
`result.command`. The reservation's `issued_at` and `expires_at` use
`UtcTimestamp` in Rust and `date-time` strings in JSON.
[Original response schema](protocol.md#prepared-channel9-mailbox-responses)

```json
{
  "command_id": "mbc_00000000-0000-7000-8000-000000000001",
  "input": {
    "tenant_id": "ten_00000000-0000-7000-8000-000000000002",
    "message_id": "msg_original_exact_key",
    "sender_role": "rol_00000000-0000-7000-8000-000000000003",
    "recipient_role": "rol_00000000-0000-7000-8000-000000000004",
    "kind": "question",
    "body": "Which build broke the parser?",
    "reply_to": null,
    "created_at": "2026-10-30T08:00:00Z",
    "expires_at": "2026-10-30T08:02:00Z"
  },
  "root": {
    "root_message_id": "msg_original_exact_key",
    "input_depth": 0,
    "limits": {
      "per_attempt": {
        "calls": 1, "input_tokens": 100,
        "output_tokens": 200, "wall_clock_seconds": 10
      },
      "per_root": {
        "calls": 3, "input_tokens": 300,
        "output_tokens": 600, "wall_clock_seconds": 30
      },
      "max_reply_depth": 2,
      "max_concurrent": 2,
      "issued_at": "2026-10-30T08:00:10Z",
      "expires_at": "2026-10-30T08:01:40Z"
    }
  },
  "reservation": {
    "reservation_id": "mrv_00000000-0000-7000-8000-000000000005",
    "held": {
      "calls": 1, "input_tokens": 80,
      "output_tokens": 200, "wall_clock_seconds": 10
    },
    "issued_at": "2026-10-30T08:00:20Z",
    "expires_at": "2026-10-30T08:01:20Z"
  },
  "policy_version": 1,
  "authorization_id": "authz_00000000-0000-7000-8000-000000000006",
  "lease_epoch": 1
}
```

The new `MailboxReservationId` uses the distinct `mrv_` UUID family, separate
from the physical `mbc_` command. Existing source/root references preserve exact
message keys. At input depth zero, the root must be the input itself. Positive
inherited depth requires a reply with a different root, and the next reply must
fit the root's depth bound. The server must still derive actual root inheritance
from its original records; plausible data cannot reset an existing chain.

The held resources must cover a call and positive wall time, and every dimension
must fit the attempt ceiling. The original reservation window must fit both the
source message window and the root limits window. Equal inner/outer bounds are
allowed; a zero-length reservation window is not. Parsing does not compare the
window to a live clock or establish that the actual central ledger holds the
claimed resources. The local node must independently reserve its complete
applicable envelope.

`policy_version` is a positive server handling-policy version. The original
claim's `authorization_id` names an audit record; it does not grant a future
send. `lease_epoch` is a positive signed 64-bit original epoch. The authenticated
channel/server context owns node identity and current fencing proof. A `node_id`
or `fencing_token` field in this prepared command is rejected, as are runtime,
provider, profile, path, credential and thread selectors. Protected local policy
still chooses runtime/profile and authorizes input disclosure independently.

Full ASCII, Unicode and JSON-escaped control-character bodies through 65536
UTF-8 bytes remain exact. The validated command exposes no mutable parts, and
body debug output stays redacted. A thread work item and this command cannot
parse as each other. Finite decoded fields alone do not establish a pre-decode byte bound; use the
bounded readers described below. Ordinary8 vocabulary,
contribution profile, actual SDK, ledger and mailbox runtime remain unchanged.

## Prepared encoded JSON bounds

The complete prepared command and report now have finite byte readers:
`MailboxCommandData::from_json_slice(bytes)` and
`MailboxReport::from_json_slice(bytes)`. Each checks the encoded length before
serde deserialization, then applies the same strict scalar and cross-part
validation. A value above the limit refuses before parsing; nothing is trimmed
or truncated.

| Prepared JSON data or component | Byte allowance |
| --- | --- |
| Complete command, `MAX_MAILBOX_COMMAND_JSON_BYTES` | 413049 |
| Complete report, `MAX_MAILBOX_REPORT_JSON_BYTES` | 393524 |
| Fixed answer-report metadata | 308 |
| Conservative non-answer envelope | 342 |

These allowances cover compact canonical producer JSON for every valid decoded
value, including a full 65536-byte body or answer. A body/reference UTF-8 byte
needs at most six encoded JSON bytes. The command has one body and at most three
1024-byte references: input message, reply target and root message. Its variable
text allowance is therefore `6 × (65536 + 3 × 1024) = 411648` bytes.

The command's remaining fixed upper bound is 1401 bytes:

| Fixed component | Byte allowance |
| --- | --- |
| Raw ASCII names of 41 fields | 431 |
| Quotes, colons, commas and braces in eight objects, including 17 string values | 206 |
| Six canonical branded UUID identifiers | 242 |
| Six UTC timestamps, at most 33 bytes each | 198 |
| Twelve resource counts, policy version, lease epoch and three depth/slot counts | 309 |
| Longest ordinary message kind | 15 |

Thus `411648 + 1401 = 413049`. The report's fixed metadata includes command/
attempt identities, outcome, independent counts and JSON syntax; the full answer
adds sixfold body bytes. Other named outcomes contain no answer body, and their
conservative envelope is the component row above. The full answer governs the
report reader. Missing/null usage/counts cannot enlarge that maximum.

Only the complete command/report rows are pre-decode reader limits; the component
rows explain their derivation. The tracked maximum-report serializer control
reads the visible report rows and compares actual encoded answer and metadata
lengths plus the source's non-answer allowance. A changed published value that
disagrees with its producer fails that control. Initial report prose arithmetic
was corrected in R1080; the runtime decoder and constants were already correct.

Focused maximum-value controls construct valid command data with fully escaped
bodies/references, expanded-year UTC timestamps and maximum count/depth/slot
widths. The inherited-reply fixture is ten bytes below the command allowance;
the longest-kind root fixture is nine below. A full escaped answer hits its
report allowance exactly. Exact-cap reads accept, while an extra byte refuses.
ASCII, quotes, backslashes, control characters and multibyte Unicode retain
exact decoded content through the full body bound.

Whitespace and alternative escaped spellings consume the same finite allowance;
there is no promise to accept every arbitrarily padded representation of the
same value. Generic serde entrypoints validate decoded data but do not supply
this pre-decode byte cap. A real transport must also bound incoming buffers and
frames before allocating them, and account for any additional outer wrapper.
These helpers check bytes already supplied to them; they do not qualify a future
carrier's buffering, the SDK/profile framing or native large-input execution.

`MailboxJsonError` reports excess byte counts or invalid-data line/column
positions. It omits serde's participant-controlled field/value text and underlying
error chain. Parsing remains data validation: it creates no execution owner,
reply, acknowledgement, authenticated measurement or accounting authority.
Preserved ordinary8 schemas, contribution profile and actual mailbox runtime are
unchanged. Storage and authenticated integration follow these prepared core
contracts; native transport/profile qualification remains separately owned.

## Prepared closed transport envelopes

The private prepared9 codec adds finite metadata overhead around the core data.
It requires `channel_version`, `node_id`, `fencing_token`, positive `lease_epoch`
and exactly one tagged `operation`. Node identity uses the existing node/Role
identity families and at most128 UTF-8 bytes. The opaque token is nonempty,
at most256 UTF-8 bytes and contains no NUL. These are data checks, not credential
or authority verification; current session checks still belong to actual services.

| Operation kind | Intent fields |
| --- | --- |
| `claim` | Original `request_id`. |
| `receipt` | Original `command_id`. |
| `report` | Durable `event_id` and strict core `report`. |
| `report_uncertain` | Same immutable event/report, conservatively archived as unknown. |
| `inspect_claim` | Historical `request_id`. |
| `inspect_command` | Historical `command_id`. |
| `check_start` | Original `command_id`; current pre-producer check only. |
| `publish_saved` | Original `report_event_id`, fixed `correction_id` and bounded administrative `reason`. |

Every level rejects unknown or duplicate fields. There is no tenant, recipient,
root, budget, actor, delegation, profile or extensions selector. Only version9
is accepted by this prepared codec; an old version is not reinterpreted. Existing
ordinary8 request schemas and routes do not gain these fields or operations.

For example, a claim envelope has this shape; the credential must come from the
actual current handshake; the guarded service authenticates it:

```json
{
  "channel_version": 9,
  "node_id": "rol_ffffffff-ffff-7fff-8fff-ffffffffffff",
  "fencing_token": "<current fencing token>",
  "lease_epoch": 1,
  "operation": {"kind": "claim", "request_id": "req_ffffffff-ffff-7fff-8fff-ffffffffffff"}
}
```

| Prepared transport data | Byte allowance |
| --- | --- |
| Complete prepared request envelope | 396019 |
| Complete original command response | 413166 |

The request allowance is2404 session bytes plus91 uncertain-report intent bytes
plus the core393524-byte report. The ordinary report tag uses10 fewer bytes. The session budget includes its fixed100 JSON bytes,
maximum positive i64 width and sixfold escaping of128 node and256 token bytes.
Correction reason and the five single-ID operations fit smaller branches.
The original response adds117 bytes to the core413049 command allowance,
including fixed version, `result.kind: original` and original request correlation.
It contains the exact typed command, with no normalization or truncation.

Whitespace or alternate escaping consumes these same allowances. Excess bytes
refuse before serde, and invalid data returns only byte counts, line/column or
fixed context/version errors. No credential, participant field/value text or
underlying parser error crosses diagnostics. The original response decoder also
requires its exact original discriminator and version. Encoding data does not
prove original exposure; the dispatcher must select only the creating service's
Original branch before returning a BODY.

This codec supplies only bytes already presented to it. Actual service dispatch
and the bounded production HTTP endpoint are described below. The9/8 router
mounts it with exact signed9 session guards; parsing alone proves no credential,
current authority, host/provider execution or full feature qualification.

### Independent Node request DATA

The Node library exposes `MailboxWireRequestParts`, `MailboxWireOperation` and
validated `MailboxWireRequest` for these eight prepared intents. This is an
independent codec using the published core IDs/report/reason types; it has no
server-crate or server-source dependency at runtime or build time.

For example, this constructs and encodes a check intent as DATA:

```rust
let request = MailboxWireRequest::new(MailboxWireRequestParts {
    channel_version: PREPARED_MAILBOX_WIRE_VERSION,
    node_id: node_id.to_owned(),
    fencing_token: token.to_owned(),
    lease_epoch: epoch,
    operation: MailboxWireOperation::CheckStart { command_id },
})?;
let bytes = request.to_json_vec()?;
let parsed = MailboxWireRequest::from_json_slice(&bytes)?;
```

`new` validates version9, a positive epoch, the existing Node/Role identifier
families within128 bytes, and a nonempty token of at most256 UTF-8 bytes with no
NUL. `from_json_slice` first applies the complete396019-byte allowance, then
strictly decodes the same required fields and closed intent. Unknown/duplicate
fields, thread-work tags and old versions refuse. `to_json_vec` uses compact
serialization and checks the complete encoded bound. Alternate escaping or
whitespace consumes that same finite allowance. Debug and errors omit credentials
and participant content; encoded requests contain their supplied credential.

These constructors validate caller-supplied data only. They open no socket or
journal, authenticate no workload, check no current permission/policy and create
no original receive or producer owner. `PREPARED_MAILBOX_WIRE_VERSION` remains
the public API name for this codec's9 constant. It does not classify an actual
session or infer9 from the current9/8 window. Independent reply readers and
request/reply DATA comparisons are described below. Actual bounded authenticated
exchange is described below; original Node custody remains separately owned
work before automatic handling is enabled.

### Independent Node original-response DATA

`MailboxWireOriginalData::from_json_slice` reads only the closed version9
`original` response, with its original request ID and complete core command.
It checks the whole413166-byte allowance before serde. The core command keeps
its own typed full body/reference/resource/depth/window validation; no text is
truncated or normalized. Wrong versions, discriminators, ID families, unknown or
duplicate fields and malformed core data refuse with fixed diagnostics.

```rust
let original = MailboxWireOriginalData::from_json_slice(&bytes)?;
let request_id = original.request_id();
let command = original.command();
// Read-only DATA, including the exact input body and original reservation.
```

Cloning or `into_parts()` returns the same non-owning request-ID/command data.
Debug omits input content. Valid historical or future windows remain representable:
a structurally coherent response whose reservation expired in2000 can still be
read as data. Parsing samples no current clock, checks no current permission or
policy, opens no journal/socket and constructs no authenticated receive or host
owner. Metadata/inspection decoding and request-context DATA comparisons are
described below. The actual prepared exchange is also implemented below;
retained Node ownership remains separately owned work.

### Independent Node metadata DATA

`MailboxWireMetadata::from_json_slice` bounds the complete response to22528
bytes before serde and reads the13 closed metadata result kinds. It also uses
closed refusal codes and typed historical inspection, report/correction receipt
and Empty structures. Unknown/duplicate fields, unexpected bodies, old versions
and omitted nullable slots refuse. Canonical nullable slots must explicitly carry
`null` when absent; missing data is not silently filled in.

```rust
let metadata = MailboxWireMetadata::from_json_slice(&bytes)?;
let result = metadata.result();
// Inspect typed, body-free DATA. This constructs no actual receive or owner.
```

The reader checks the represented structure. Epochs are positive, nested channel
versions remain9, node keys use the existing families, and exposure, receipt,
closure, acceptance and correction times retain their declared ordering.
Inspection allows offered/received and complete represented unknown/answered/
closed-no-reply states. Open states carry no terminal children. Unknown has no
known charge; its optional explicit correction preserves that original state.
Answered/corrected data includes the represented input ACK. No new current clock
or manual-ACK chronology is inferred.

Late receipt or closure after the original expiry remains valid historical DATA.
For known accounting, zero or over-hold observations replace only their own
dimension and missing measurements keep the held amount. For example, held
calls1 and reported calls7 require charged calls7 in known DATA; the reader does
not clamp the overrun. Unknown with reported calls0 still carries no known charge.
These comparisons change no ledger and authenticate no measurement or host proof.

Debug omits fields and diagnostics retain only fixed codes/counts/positions.
Cloning or `into_result()` returns the same non-owning data. No database history,
current permission/policy, remote origin or producer custody is established by
reading a snapshot or a `start_checked` result. Request/response DATA comparisons
are described below. The actual prepared exchange follows; original Node/host
execution and public activation remain separately owned work.

### Compare reply DATA with its request

`MailboxWireRequest::check_original_data` and `check_metadata_data` compare
already decoded DATA with the request and expected tenant/recipient Role DATA:

```rust
request.check_original_data(&original, expected_tenant, expected_recipient)?;
request.check_metadata_data(&metadata, expected_tenant, expected_recipient)?;
// Each returns only unit or a fixed mismatch error. Neither creates an owner.
```

The original comparison requires a Claim, the exact original request ID, the
request's current issuing lease epoch and the input's expected tenant/recipient.
A metadata comparison accepts only the operation's closed result/refusal family
and its actual echoed identifiers:

| Intent | Successful DATA comparison |
| --- | --- |
| Claim | ClaimKnown/Empty request ID; NotAdmitted has no identifier echo |
| Receipt | Received command ID |
| Report | ReportAccepted event/command IDs, compatible state and acceptance epoch |
| ReportUncertain | Same IDs/epoch; state must remain outcome_unknown |
| InspectClaim | Inspection or HistoricalEmpty request ID and historical epochs |
| InspectCommand | Inspection command ID and historical epochs |
| CheckStart | Command, tenant, recipient Role, node and current lease epoch |
| PublishSaved | Original report event and correction event IDs |

A fresh report acceptance must use the sending lease epoch. A replay can retain
its first positive epoch at or below that carrier epoch. Inspection and historical
Empty also retain their original epochs; future epochs refuse. For example, a
report accepted under lease3 and replayed under lease7 still returns3. It does
not become a new acceptance under7.

Ordinary Answer DATA can represent answered or closed-no-reply; a known failure
or nonpublishable result can represent closed-no-reply. An earlier conservative
unknown archive can return outcome_unknown on ordinary replay. Fresh ordinary
known results cannot newly claim unknown here. OutcomeUnknown reports and every
ReportUncertain delivery require outcome_unknown, including a saved Answer.
Refusals must also match their operation and audit-slot shape: correction
refusals carry their explicit audit ID; receipt/report/start refusals carry null.

These are comparisons of supplied DATA. Inspection has no tenant/Role/node echo;
Received and correction receipts have no lease echo; NotAdmitted has no request-ID
echo. The checker does not invent these fields, query stored history, inspect a
clock or establish remote origin/current authority. A successful unit result is
never a dispatch permit or original receive/producer owner. The actual fixed-origin
exchange is described below; retained original custody remains required before
execution.

### Actual Node prepared exchange

`NodeChannel::prepared_mailbox_exchange` explicitly sends one of the eight
prepared intents to `/v1/nodes/mailbox` at the channel's configured origin:

```rust
let reply = channel.prepared_mailbox_exchange(
    MailboxWireOperation::Claim { request_id }, expected_tenant, expected_recipient,
).await?;
match reply {
    PreparedMailboxExchange::Original(receive) => {
        let original_data = receive.data();
        // Exact original DATA; retain this actual receive for later Node admission.
    }
    PreparedMailboxExchange::Metadata(metadata) => {
        let result = metadata.result();
        // Historical/decision DATA, including ClaimKnown after a lost response.
    }
}
```

The API captures node identity, one atomic current token/epoch pair and that
exchange's exact signed handshake version itself. Unknown version context stays
unknown and refuses `RequiresChannel9` before transport; an original signed8
session also refuses. The9 request body or peer range cannot supply signed9.
Callers supply no
credential or lease fields. Expected tenant/recipient are DATA
constraints; the server's actual authenticated session still derives authority
and routing. The endpoint must be an HTTP(S) origin with no user information,
path prefix, query or fragment. The fixed path cannot be supplied by participant
content. A dedicated pooled direct client disables proxies and redirects. Clones
share the lease and pool; `with_timeouts` rebuilds both channel clients with its
chosen bounds. Defaults remain10 seconds to connect and30 seconds for the request;
an outer deadline also covers the complete prepared exchange.

Only HTTP200 is decoded. Other statuses, including redirects and server errors,
return a fixed status diagnostic without buffering their body or Location. A200
response must declare application/json and identity or absent Content-Encoding.
Content-Length above the allowance refuses before allocation. The owned response
buffer has a fixed complete capacity:413166 for Claim,22528 for other operations.
Each body chunk is checked against remaining space before extension, including
chunked responses without Content-Length. Claim metadata still has its own22528
reader bound within the larger possible original response allowance.

The client applies the strict readers and request/reply comparisons above, then
checks the captured token/epoch and original handshake version again under one
local lock. A replacement during
the exchange returns SessionChanged. Only the actual successful original branch
can privately construct `MailboxOriginalReceive`; this type has no Clone, serde
reader or public constructor. Its read-only `data()`, `node_id()` and
`lease_epoch()` expose DATA and captured context. It also privately retains the
actual channel family: `was_received_by(&channel)` accepts that channel and its
clones, including timeout-rebuilt clones. An independently constructed channel
with identical node/token/epoch values, at either the same or another origin,
does not match. The later Node consumer must consume this actual receive and
check its own channel family. This provenance query checks no current authority.
Copying its DATA produces no second receive. The final check constructs the event under the same lock and
contains no further await. It pins no future permission or lease lifetime.

Transport errors, truncation, timeout, malformed data or non200 status never prove
rollback. Preserve and reconcile the original request/command/event identifiers.
For example, if a successful Claim response is lost, retrying that same request
can return ClaimKnown metadata. That metadata supplies no body or original receive
and cannot start another paid attempt. The API performs no automatic retry,
journal write, transport receipt, generic ACK or producer start.

This explicit API requires the current channel's original signed9 session. The
production9/8 router now mounts the bounded endpoint; it independently checks the
same signed9 token/epoch binding under current caller guards. Automatic worker
activation remains separate. The selected Node HTTP controls use explicit
controlled9 metadata and owned loopback listeners, with unknown/8 refusal and
protocol-only drift controls. Those fixtures establish client boundaries, not
signed issuance, TLS, retained Node/host completion or provider qualification.
Actual signed9/8 and production HTTP/PG controls cover server admission separately.

### Capture a request before journaling its intent

Use the two-stage API when a durable write must precede transport. A
`PreparedMailboxRequest` holds the actual channel family, one captured atomic
credential/epoch pair with its exact original handshake version, fixed endpoint,
expected scope and complete bounded JSON.
The whole request is validated and encoded before preparation returns; preparing
opens no socket or journal.

```rust
let request_id = RequestId::new();
let captured = channel.prepare_mailbox_exchange(
    MailboxWireOperation::Claim { request_id }, tenant, recipient,
)?;
let context = captured.context_data();
let signed_version = captured.handshake_channel_version_data(); // retained DATA
journal.prepare_mailbox_claim(request_id, &context, now).await?;
let reply = channel.send_prepared_mailbox_exchange(captured).await?;
```

This shows the library ordering; the explicit Node orchestration described below
composes it with retained body/receipt delivery. `context_data()` returns the expected tenant/Role and the
captured node/epoch as the existing claim-context DATA. It omits the token. Editing
or copying that data cannot edit the capture or construct a sendable request.
The capture has private fields, opaque Debug, no Clone, no serde reader/writer
and no public constructor from raw request parts or context DATA.

`handshake_channel_version_data()` reads the version already retained with this
capture, not a later channel snapshot. It returns `None` for unknown context.
The internal retained lease pin carries the same original protocol after the
request is consumed or dropped; checking it grants no server or producer
permission. The existing serialized claim context and wire shape are unchanged.

Send consumes the capture. It first requires the same opaque channel family and
checks the captured token/epoch and original protocol against the current atomic
lease context. Clones, including
timeout-rebuilt clones, share that family. An independent channel with identical
visible node/token/epoch values does not. A replacement already visible at this
check returns SessionChanged before HTTP is invoked; the client never silently
recaptures a different epoch after the intent write. A change after the pre-send
check still requires the actual server's fence checks and the final local check;
preparation provides no continuing permission or lifetime pin.

The send deadline covers transport and response processing. Time spent in the
caller's journal wait is outside that send deadline. Server/session/window checks
remain necessary after such a wait. The existing one-shot
`prepared_mailbox_exchange` delegates to the same capture/send machinery with its
whole-exchange deadline. Finite request/response limits, fixed error diagnostics,
strict DATA comparisons and actual original-receive provenance remain the same.
Neither API writes a journal/receipt/ACK or starts a producer itself. Failed or
lost transport still requires reconciliation using the original identifiers.

Four selected Node capture/HTTP controls pass, including controlled protocol-only
private-state drift before send, after the actual response and through a retained
pin. A real signed9/8 Node/server control checks the captured
version and issued epoch, admitting capture only for9. These focused client
checks do not qualify a provider, native producer or full rollout. Server9
admission is independently enforced by the guarded endpoint.

### Retain an actual original in Node

`Node::retain_mailbox_original(receive)` synchronously consumes the actual
`MailboxOriginalReceive` before any cancelable admission work. It verifies the
Node identity and opaque channel family and registers the command and request
under one local lock. A second live command or request refuses, even if its
visible DATA matches. A refusal returns `MailboxRetainError`: `reason()` supplies
a fixed reason and `into_original()` returns the actual rejected receive.

```rust
let retained = node.retain_mailbox_original(receive)?;
let command_id = retained.command_id();
drop(retained); // Node still retains the actual original.
let same_live_original = node.pending_mailbox_original(command_id);
```

`RetainedMailboxOriginal` is a read-only live alias, with no Clone, serde reader,
public constructor, dispatch or release method. `data()` preserves the original
DATA; request/command accessors expose its keys. `is_retained_by(&node)` checks
only the actual registry family. Node clones share that registry. Dropping a
handle or canceling a consumer that owns a handle leaves the original in Node.
A lookup can return an alias only when that live registry already holds the
actual receive. It cannot populate a missing entry from an ID or snapshot.

A fresh `Node::open` creates an empty live registry, including when it opens the
same journal file and reads a complete historical original. Such DATA supplies
no live receive or replacement execution owner. A handle from the previous Node
family does not become part of the reopened Node's registry.

Retention is custody only. An Offline Node can retain an expired original without
being allowed to execute it. Registration writes no journal/receipt/ACK, reserves
no budget, starts no producer and releases no slot. It pins no current permission
or lease. Journal-before-receipt integration is
described below. Current state/session/protected policy/full hold and server
CheckStart gates and original host completion remain separately owned steps
before automatic handling. Explicit local never-dispatched closure is described
below. There
is no removal/release API on this retention surface.

### Persist a retained original before transport receipt

`Node::record_mailbox_delivery(&retained)` accepts only a sealed live original
from that Node's actual registry. It serializes delivery consumers for the same
original, requires the existing immutable claim intent, and commits the complete
exact command before making a Receipt request. It does not synthesize an intent
after the Claim response.

```rust
match node.record_mailbox_delivery(&retained).await? {
    MailboxDeliveryProgress::Recorded(receipt) => {
        // Exact immutable transport bookkeeping, including first server instants.
    }
    MailboxDeliveryProgress::Deferred => {
        // Full body is saved; this Node is not schedulable for transport now.
    }
}
```

An Offline Node may persist its already received body and return Deferred. A
verified receipt already in the journal is returned without another HTTP request.
Otherwise a schedulable Node sends the original command ID through the actual
strict exchange, then saves the returned exposure/receipt instants using the
immutable journal writer. A late receipt does not renew the original dispatch
window. It acknowledges command transport only; the input message stays distinct.

Cancellation or an error releases the delivery lock and leaves the actual receive
in Node's registry. Retrying through the same live original preserves command,
request and first receipt facts. If a Receipt response is lost after the server
recorded it, retry sends the same command; it does not request a new body or paid
attempt. Failure to commit the full body sends no Receipt. Missing intent or a
marked original whose body disappeared refuses without reconstructing history,
even though a live handle still holds the actual body.

Outer delivery diagnostics are fixed; local native storage causes and typed
remote refusal DATA remain available separately for diagnosis. A handle from an
independent Node runtime refuses before writes or transport. Recorded/Deferred
are bookkeeping DATA, not producer admission. This method creates no attempt or
budget hold, starts no provider, ACKs no input and releases no resources. Captured
Claim orchestration follows below, with fresh Node admission and
original host completion before automation is enabled.

### Orchestrate an explicit Node Claim

`Node::claim_mailbox_delivery(request_id, policy_file)` combines capture, intent,
actual response handoff and retained delivery. The policy path is an operator
repository-relative name, never message content. This is an explicit library
entry; public9 negotiation is available, while automatic retained-controller
execution remains separate. Normal reconnect replays only already-saved reports;
it does not call this Claim entry or reconstruct an original producer.

```rust
let progress = node.claim_mailbox_delivery(request_id, "mailbox-policy.json").await?;
// Match Disabled, Deferred, RecoveryRequired, Metadata or Original.
```

| Result | Meaning |
| --- | --- |
| Disabled | No new Claim: local policy is absent, disabled, disallows full input disclosure or is outside its local window. |
| Deferred | No new Claim while the Node is not schedulable. |
| RecoveryRequired | Valid historical intent/body DATA exists without the needed live original or with different captured context; nothing is reconstructed or rewritten. |
| Metadata | Actual body-free Claim decision/replay DATA, including Empty, ClaimKnown, NotAdmitted or Denied; no live owner is created. |
| Original | The actual receive is retained in this Node and its body/receipt progress is returned; this grants no paid-start permission. |

For a new Claim, the method reads protected local policy afresh, captures the
actual request once and commits its exact context before the POST. Untrusted or
malformed policy returns an error; only absence supplies the disabled default.
The server still derives actual tenant/Role/authority from its authenticated
session. Local expected scope is a constraint, not a request selector or grant.
After the intent wait, the method rechecks live/marked history and schedulability;
send refuses a changed captured pair rather than silently using another epoch.

A successful original response is registered synchronously before the next
await. The retained body-before-Receipt pipeline then runs. Cancellation during
a body write leaves the actual original in the live registry; retrying the same
request resumes that object without another Claim. Existing live custody may
finish transport bookkeeping even if local policy has since been removed; fresh
policy and all paid gates remain required before any producer can start.

A saved bound command in a reopened Node supplies RecoveryRequired DATA rather
than another original. An old unbound intent whose context differs from the new
capture is also retained for recovery without rewriting it or posting a new
Claim in that context. If the original response was lost, a replay can return
ClaimKnown metadata; metadata creates no registry entry and cannot recover a
body or authorize another paid attempt. Errors preserve original identifiers and
actual registry custody for diagnosis/reconciliation.

No attempt, local budget hold, provider, input ACK or refund is created here.
Current Node admission, fresh protected policy/profile capacity, full local hold,
actual server CheckStart and original host completion remain separate gates.
Selected controls use controlled lease/state and a loopback controller; signed
issuance, TLS, actual server interoperability and full mailbox qualification are
separately owned work.

### Poll one durable controller Claim

`Node::poll_mailbox_delivery(policy_file)` owns the next Claim identifier instead
of requiring the caller to allocate one for each tick:

```rust
let progress = node.poll_mailbox_delivery("mailbox-policy.json").await?;
// Same result variants as claim_mailbox_delivery; no producer starts here.
```

Cloned Nodes serialize this method. Before any Claim POST, schema19 atomically
records one active controller request with its original tenant/recipient/node/
issuing-epoch context. Cancellation, transport failure and process reopen reuse
that request. A competing journal writer also receives the existing active
cycle. Missing/disabled policy or an Offline Node creates no new cycle.

Only a strict matching `Empty` response records its first decision and retires
this unbound cycle, allowing the next poll to choose another request. A wrong
request response leaves it active. `NotAdmitted`, `Denied`, refusal and
`ClaimKnown` metadata keep the same request; they never supply an original body.
A changed issuing context or a reopened bound command returns
`RecoveryRequired`. The controller does not skip that history to claim another
message. Such recovery still needs the original inspection/ownership path.

The journal retains the server's Empty decision date and the local recording
date as separate UTC instants. For example, an Empty decision at
`2026-12-04T18:35:12.123456789+00:00` can first be stored at
`2026-12-04T18:35:13+00:00`. Replaying that exact decision after restart
keeps both original dates.

An actual Original remains in the Node registry; polling again returns its
delivery progress. Even an accepted report does not retire that original through
the Empty path. Actual joined-host terminal retirement uses the separate entry
below. The explicit normal Worker composes these operations; protected operator
activation remains separate.
Polling creates no producer, attempt, budget hold, input ACK or refund.
Focused controls use actual SQLite and loopback HTTP with controlled lease
metadata; they do not qualify signed service or Native execution.

### Retain one actual poll and its cycle

`Node::mailbox_poll_controller(settings)` retains the actual Node and held worker
settings before polling. Construction starts no transport or producer. The first
`poll()` checks that same physical settings source and observes one actual
`Node::poll_mailbox_delivery` operation through its Original delivery receipt:

```rust
let settings = MailboxWorkerConfig::hold_file(
    "target/mailbox-operator/worker.json",
)?;
let mut poll = node.mailbox_poll_controller(settings);
let first = poll.poll().await?;
if let Some(cycle) = poll.cycle_mut() {
    // This is the actual returned Original's cycle, with its original guards.
    let retirement = cycle.finish().await?;
}
```

Canceling a borrowed `poll()` observer leaves the same pending HTTP/SQL future
inside the controller. Resuming observes it unchanged, preserving the native
durable Claim key and original body-before-receipt ordering. Repeated completed
poll calls return the same first result or native cause, with no new request.
A separate poll must independently re-enter the original durable gates.

An actual Original is synchronously handed to an actual cycle before any further
wait. The same runtime, exact live registry object and per-Original once driver
claim remain required. The actual held settings file is privately shared through
the cycle; a parsed snapshot or report cannot replace it. `cycle()` and
`cycle_mut()` borrow that real owner. Polling itself selects no attempt, hold,
CheckStart, startup or producer. The cycle's original APIs still govern them.

If the file changes while receive/delivery waits, including equal bytes on a
replacement inode, handoff initializes only a refused actual cycle. It retains
the Original and first source cause, with no preparation future. The original
closure APIs can then resolve its actual never-hosted/unused/possible-dispatch
state. Source failure supplies no resource credit. The existing explicit public
cycle constructor keeps its strict source-refusal/input-return contract.

If another actual cycle already claimed the Original, or its exact membership
refuses, the poll owner keeps the rejected actual input in
`rejected_original()` and returns the native failure. It does not take over the
existing cycle or reconstruct a replacement from history. A source failure
before the native poll retains its first cause and creates no Claim.

`MailboxPollProgress` and `result()` describe the first poll observation:
Disabled, Deferred, RecoveryRequired, Metadata or Cycle. They are scheduling DATA.
`metadata()` and `recovery()` borrow the fixed bounded native DATA; neither can
construct an execution owner. `delivery_result()` preserves Original transport
receipt/defer DATA; the actual cycle owns subsequent report delivery. A fresh
Node reading a bound journal still returns recovery DATA with no live cycle.
Cached Empty metadata creates no new poll; a new actual operation must pass the
Node's current policy/state and durable controller checks.

The focused real HTTP/SQLite control passes lost borrowed HTTP observation,
Original handoff, equal-byte file replacement during receive, duplicate input
retention, first error/result, fresh-Node recovery and cached Empty metadata. It
checks the durable key before network and full body before one Receipt, with no
producer or CheckStart. The directly affected existing public setup-constructor
control also passes, including its separate SQL cancellation and actual alias
release checks. The explicit repeated controller below composes subsequent
operations. Explicit normal `Worker::tick` wiring is described below. No VM or
runtime qualification is implied by this polling component.

### Advance retained polls through retirement

`Node::mailbox_worker_controller(settings)` composes sequential explicit mailbox
progression while keeping each actual poll and cycle outside borrowed observers:

```rust
let settings = MailboxWorkerConfig::hold_file(
    "target/mailbox-operator/worker.json",
)?;
let mut mailbox = node.mailbox_worker_controller(settings);
match mailbox.advance().await {
    Ok(step) => { /* Inspect the scheduling observation. */ }
    Err(error) => { /* Inspect the native cause; retain mailbox for recovery. */ }
}
// Keep mailbox for the next explicit advance, including after observer loss.
```

One `advance()` observes a real poll and, if it receives an actual cycle,
progresses that cycle through local report, frozen delivery and accepted native
retirement. Canceling the borrowed advance leaves pending Claim, report, SQL or
postcommit retirement operations in their same actual inner owners. No
background task or ordinary adapter fallback is created.

A report-delivery deferral returns `ReportDeferred` and retains that cycle.
Cleanup, report-storage, delivery or retirement errors keep their native cause
and actual owners for the next advance. That next observation resumes pending
operations or retries only a finished original operation. Producer work and the
first report choice do not restart. Finished Claim errors re-enter the original
Node poll on the next advance, preserving its durable request key.

After observing native retirement, `Retired` schedules a fresh actual poll for
the next advance. This scheduling result and cached report grant no new Claim:
the Node again checks current source, policy, state, active cycle and original
retirement gates. The same physical worker settings owner stays held across
polls. A changed file is never silently replaced by newly parsed settings.

Disabled and Deferred observations allow a later native poll. Metadata also
re-enters native polling: strict Empty has retired its unbound cycle, while
non-admission and other metadata keep the original active request. Recovery data
and rejected actual inputs stay explicit, with no takeover or fabricated
execution owner. `RecoveryRequired` remains observable without another network
request until an explicit new controller is selected after recovery decisions.

`poll_controller()` borrows the real current poll, including its bounded native
metadata/recovery DATA. `cycle()` and `cycle_mut()` borrow only its actual cycle.
`progress()` is the last completed scheduling observation. `last_error()` is the
current returned operational cause; `failure()` keeps the historical first
native cause, including a conservative cycle refusal that later retires.
`last_retired_report()` and `last_retired_cause()` retain at most one completed
cycle's report and native first cause as historical DATA. They cannot recreate
an Original, release resources or supply current execution permission.

The focused real HTTP/SQLite progression control passes retained Claim
observation/503 cause/same-key retry, actual Offline preparation refusal and
report deferral, fresh-Node recovery DATA, retained report/postcommit observers,
accepted retirement with weak collection, next Empty and repeated same-key
non-admission. First causes and one retired report remain exact. The existing
one-poll control also passes. This control starts no CheckStart, hold, producer
or VM. The normal Worker entry point below uses this same driver. Selected
composed Native validation and operator activation remain separate tasks;
construction of this explicit controller enables no default mailbox mode.

### Run mailbox progress through normal Worker ticks

On Unix, `Worker::new_mailbox` explicitly adds the retained mailbox driver to an
ordinary adapter worker. Hold the protected settings first, then keep the Worker
alive across ticks and reconciliation:

```rust
let settings = MailboxWorkerConfig::hold_file(
    "target/mailbox-operator/worker.json",
)?;
let worker = Worker::new_mailbox(
    node.clone(), adapter, local_budget, poll_interval, settings,
);
match worker.tick().await {
    Ok(()) => { /* Continue with the same Worker. */ }
    Err(error) if error.calls_for_reconcile() => {
        // Reconcile this Node through the normal lifecycle, then tick this Worker.
    }
    Err(error) => { /* Inspect the native cause while retaining this Worker. */ }
}
```

Each tick first advances the same actual mailbox poll/cycle through its native
finishing APIs, then runs the ordinary channel poll, journal, acknowledgement and
work processing. The actual mailbox driver is serialized under an async mutex.
Canceling either an active borrowed tick or a waiting tick leaves native pending
Claim, report, SQL and retirement operations retained. The next tick observes
those same operations. A later ordinary channel failure does not undo completed
mailbox retirement or restart producer work. Mailbox payloads do not become
ordinary adapter work items. Calls and the terminal outcome follow the actual
bounded frame routing; configured capacity, timeouts and EOF cannot choose
finality. Original root guards and physical handoffs remain in force.

`WorkerError::Mailbox` retains the actual native error through an `Arc`; its error
source chain is available for diagnosis. Existing transport/session failures,
including mailbox HTTP errors, request the normal reconcile loop. Source,
policy, channel-version, wire and storage failures do not become handshake
retries. A deferred poll or report combined with current native unschedulable
state returns `NodeError::NotSchedulable` so normal reconciliation can restore
scheduling. This negative state check supplies no outcome, unused credit or
execution permission. Retain the same Worker after errors; creating a fresh
one cannot recover a live cycle from journal DATA.

`mailbox_progress().await` returns the last completed scheduling observation and
waits for an active mailbox observer to release its lock. `RecoveryRequired`
remains explicit DATA; this Worker does not take over an absent original owner.
The status does not supply authority to execute or repair history.

`Worker::new` and `Worker::new_guest_task` leave mailbox mode disabled. This
constructor enables no production defaults. The explicit CLI selection below
passes the same held settings into this constructor. The first
normal tick control uses real HTTP/SQLite with a refusal before any CheckStart,
local hold, producer or VM. The directly affected existing GuestTask frozen
terminal tick control separately passes through its actual synthetic Native
execution and once-only finishing with mailbox disabled.

The selected composed known Native control now also passes through this normal
Worker entry point. One real VM makes two distinct ordered TLS calls, including
the fixed synthetic tool continuation, and returns the complete 65,536-byte UTF-8
answer. Actual private completion records usage of two calls/two input and output
tokens, releases the known call holds and root slot once, and joins the original
root. The fixture validates exact produced request bytes, TLS/auth/history and
actual fixture thread/child cleanup; those observations create no execution
owner or accounting authority.

Canceling a tick while the first actual source waits for its response resumes
that same source. Canceling report HTTP and postcommit retirement observers also
preserves their same inner operations. One frozen report is accepted and retired,
and the Original collects while the Worker stays alive. The next normal tick
passes native gates with a new Claim key and receives Empty. Ordinary work gets
no mailbox payload or adapter fallback. This is a compact-input synthetic Native
known-path control with loopback report acceptance.

The selected conservative unknown control also passes. After one completed
actual TLS call, the second received Call loses current Node schedulability at
its fresh check. The retained native cause is `NotSchedulable`. The original
cleanup joins the real root while preserving that source error; the cycle then
records the original unknown report with no usage claim. The full original root
hold and occupied slot remain, with no settled charge or unused credit inferred.
Repeated Offline ticks preserve the same report and cause without another
CheckStart or provider POST. Restoring current state permits only frozen report
delivery and accepted retirement. The first report, full hold and cause survive;
the Original collects and a later normal tick receives Empty under a fresh key.
A diagnostic error from completed cleanup is retained independently; it cannot
strand that conservative report.

Both controls use compact input and synthetic pinned Native/TLS execution with
loopback acceptance metadata. The separate authenticated known cycle below now
covers actual central reply/accounting/ACK. Maximum-input renewal and full
runtime qualification remain separate; historical EOF causes stay open.

### Complete one authenticated synthetic handling cycle

A selected complete-loop control connects the normal Worker to the production
mailbox HTTP routes and real PostgreSQL. The node reconciles using a server-CA
workload certificate and an actual signed9 lease. Explicit synthetic handling
authority, server policy and protected local settings bound the attempt. There
is no control-plane response stub in this cycle.

For example, role A sends role B this question:

```text
First authenticated mailbox input
é🦀
```

The fixture preserves the CRLF and UTF-8 input. B's normal Worker claims and
journals that input, acknowledges its transport receipt and passes the real
current admission checks. One actual pinned Native VM makes a TLS1.3 request to
the fixed synthetic provider. Its private known completion returns
`reasonbraid synthetic startup response`, with one call/one input and output
token. The original root and source owners join before the Worker submits its
original report to the real service.

The committed central result is `answered`: one reply from B to A names the
original input, the accounting charge records one call, and the original input
is acknowledged. The node saves the report's acceptance and retires the same
native cycle. Its local ledger records one admission, one charged call, zero
remaining call hold and zero occupied slots. The synthetic receipt has no wall-time
measurement: the local ledger retains its original 80-second wall hold, and the
central effective charge conservatively includes those 80 seconds. A known answer
does not turn an unmeasured dimension into zero usage. Mailbox output emits no ordinary
adapter event. The TLS child and owned PostgreSQL cluster are joined and stopped.

A test-only observation barrier lets the strict TLS fixture inspect the actual
produced request. It retains and forwards the original bounded HTTP bytes to
the production handler, where authentication and current admission still run;
it returns no fabricated permission or completion. The fixture checks the actual
TLS path, host, body, credential placement and response release. Those observations
are diagnostic data, with no resource or execution authority.

This is one compact-input known cycle with explicit synthetic authority/provider,
not a semantic answer from a real paid model or a repository-repair demonstration.
The two-peer extension below covers distinct replies, replay and finite chain
refusal. The previous full-answer and unknown Native controls retain their separate
scope. Full runtime/deployment qualification and
historical EOF investigations remain outstanding. The control requires explicit
pinned mailbox artifacts/assets, an owned PostgreSQL environment and Native RAM
admission; an ordinary offline test run does not execute it.

### Two authenticated peers stop at the reply-depth limit

The selected two-peer control runs two normal Workers against the same real
service and PostgreSQL tenant. Each role has its own protected settings, journal,
actual signed9 channel and original Native/TLS owners. The VMs execute sequentially.
Both policies admit the other role as sender and permit questions and replies.

| Message | Route | Inherited depth | Exact content |
| --- | --- | --- | --- |
| Original question | A → B | 0 | The CRLF/UTF-8 question shown above |
| First automatic reply | B → A | 1 | `reasonbraid synthetic startup response` |
| Second automatic reply | A → B | 2 | CRLF, 21,843 `€` characters, tab, space, `x`, CRLF |

The second reply is exactly 65,536 UTF-8 bytes, including its leading/trailing
whitespace. A handles B's actual committed first reply, with the original root
and inherited depth; the test does not manufacture a second command. Both actual
provider requests and complete answers are checked. These fixed provider answers
are synthetic test content, not semantic model responses.

Each original report is accepted and retired once. There are two commands,
answered report receipts, answer rows and accounting records. Both handled inputs
are acknowledged, and the initiating send plus two automatic replies produce
exactly three sender quota uses. Each local journal records one admission, one
measured call/input/output token, zero occupied slots and the conservative
80-second unknown wall hold. The two central effective charges total two
calls, two input tokens, two output tokens and 160 wall-clock seconds.

The original root allows six calls, 60 input tokens, 12,288 output tokens and
240 wall-clock seconds. A further attempt reserves two calls, 20 input tokens,
4,096 output tokens and 80 seconds. All four dimensions still have enough
headroom after the two replies. The independent maximum reply depth of two
nevertheless prevents another automatic reply. B's next normal Worker tick
creates no third command, provider request or VM. The full second reply remains
available through `GET /v1/messages`, unacknowledged for manual handling.

Resending each exact original saved report through its actual signed channel
returns an `answered` replay receipt. The complete message, command, receipt,
answer, effective accounting and sender quota rows stay unchanged; neither
provider executes again. Copied report data does not recreate live execution
owners. Mailbox progress emits no ordinary adapter events.

The original one-cycle regression and this two-peer case pass as selected Native
controls. They require the explicit pinned artifacts/assets, owned PostgreSQL
and RAM admission described above. Full runtime/deployment verification,
real-provider integration and historical EOF root causes remain separate work.

After the native file-owner repair, this original two-peer control passes again:
one executed test in 20.00 seconds after the release build. Its actual Native
witness, original assertions and PostgreSQL/TLS/VM cleanup are consumed. The
earlier 5.758 GiB admission refusal started no job; fresh adequate headroom
permits this later run. Runtime and fixture sources remain unchanged. This is
selected real-service integration with synthetic authority/provider content;
the full runtime and historical-cause limits above still apply.

### Select mailbox progress in the node CLI

On Darwin arm64, select mailbox progress with `--mailbox-worker-config`.
The protected worker settings select version 1 for the fixed synthetic profile
or version 2 for the operator's system-trust profile. Both files are shown
under [Prepare explicit mailbox worker settings](messages.md#prepare-explicit-mailbox-worker-settings).
The ordinary adapter remains an explicitly supplied fake script:

```bash
target/release/rb-node \
  --journal target/mailbox-operator/node.db \
  --server http://127.0.0.1:4310 \
  --node-id "$NODE_ID" \
  --fake-script '[{"step":"complete"}]' \
  --mailbox-worker-config target/mailbox-operator/worker.json \
  --enroll-token "$ENROLL_TOKEN" \
  --enroll-nonce "$ENROLL_NONCE"
```

The variables stand for the node identity and fresh token/nonce issued through
the normal enrollment workflow. This example neither issues credentials nor
activates a server policy. This fresh-enrollment form requires token and nonce
to declare the selected configuration. Use the explicit resume form below for
an existing journal and identity.
For a fresh system-trust enrollment, use the same command with
`--mailbox-worker-config target/mailbox-operator/system-worker.json` and
the identity and fresh token for that enrollment.
There is no implicit fake script or mailbox default. `--status-lookup` remains
available for the ordinary fake adapter. The mailbox option conflicts with
`--guest-task-config`, offline identity recovery and the arbitrary `--provider`,
`--model`, `--harness` and `--config` lineage overrides.

Startup holds only the protected worker configuration, rejects malformed or
unprotected files, requires Darwin arm64 and a finite four-dimensional local
ceiling, then rechecks the actual held source before enrollment. Referenced
policy, startup, runtime, provider and credential inputs are opened only through
their later native admission paths. After successful enrollment and reconciliation,
the actual held settings move into `Worker::new_mailbox`; that same Worker stays
alive through ticks and normal reconciliation. Heartbeat cancellation and fatal
return retain the existing owning teardown.

Enrollment uses harness `codex-0.160.0-serial-mailbox` and profile
`darwin_arm64_serial_mailbox`. The held configuration selects these exact
lineage fields.

| Version | Provider | Model | Transport |
| --- | --- | --- | --- |
| 1 | `synthetic-loopback` | `reasonbraid-probe-model` | `synthetic-loopback-tls` |
| 2 | `system-trust` | `operator-profile` | `system-trust` |

Both versions declare `mailbox_worker`, `configured-only`, `max_calls`, the
finite Call maxima and byte bounds, and `ordinary_work_adapter: fake`.
`ordinary_budget: local-ceiling` and `mailbox_budget: protected-local-policy`
make the two budget paths explicit: `--local-ceiling` bounds ordinary adapter
headroom; the existing protected policy and durable mailbox ledger bound mailbox
execution. No protected file names, input bytes, script or credentials are copied
into this configuration declaration. It describes selected settings, with no
claim that a producer has executed or that the runtime is qualified.

#### Resume with an existing identity

The separate `--resume-mailbox` entry uses the existing journal and private
workload certificate/key. It takes no new enrollment token:

```bash
target/release/rb-node \
  --journal target/mailbox-operator/node.db \
  --server http://127.0.0.1:4310 \
  --node-id "$NODE_ID" \
  --fake-script '[{"step":"complete"}]' \
  --resume-mailbox target/mailbox-operator/worker.json
```

The journal must already be a regular file; the preflight refuses a missing
journal or final symlink before identity/network work. The private identity must
load coherently. Startup holds the same protected settings and applies the same
Darwin arm64 and finite-ceiling checks as fresh enrollment. It reconciles the
existing identity, then uses the authenticated
[startup-declaration comparison](node-channel.md#checking-an-existing-startup-declaration)
to match the selected provider/model/harness/configuration metadata against the
sole current enrolled incarnation. An older or unsupported peer, unavailable or
mismatched declaration, invalid identity or refused current session cannot start
the Worker through this path. There is no fallback enrollment or revocation.
Use `--resume-mailbox target/mailbox-operator/system-worker.json` for an
identity enrolled with the matching version 2 declaration. Switching between
versions fails the authenticated comparison.

The actual held settings are checked after reconciliation and again after the
comparison's network wait. They then move into the original mailbox Worker.
The declared facts omit protected paths, scripts, input and credentials;
matching those metadata fields does not replace the Worker's checks of its
actual policy/profile/source inputs, current authority, cutoffs and budgets.
Saved journal or comparison data cannot recreate a live Native producer owner.
Normal identity rotation remains the channel's existing operation.

`--resume-mailbox` conflicts with `--mailbox-worker-config`,
`--guest-task-config`, `--recover-identity`, enrollment token/nonce and arbitrary
provider/model/harness/configuration overrides. It still requires an explicit
ordinary fake script, with optional ordinary status lookup. Ordinary fake and
Task selection retain their existing behavior. The selected version 1 startup
and completed-cycle restart controls pass as described below. Version 2
selection and its declaration test type-check. Linked version 2 execution
remains in `PEER-COLLAB.4.3.4.3.5`.

#### Focused CLI qualification

Focused shipped CLI startup controls check conflicts, required script/enrollment,
malformed/unprotected configuration and an unbounded local ceiling. The
declaration controls use a loopback recorder that refuses before issuing an
identity. Those controls start no native producer or VM.

The additional selected Native CLI control starts a freshly built
`target/release/rb-node` against the real service and owned PostgreSQL. The test
issues a fresh token through `POST /v1/nodes/enroll-tokens`; the actual CLI enrolls,
saves its certificate and reconciles before mailbox work. It supplies explicit
protected settings and a fake ordinary adapter, using the same private Native
input/TLS fixtures as the library controls above. It constructs no in-process
Node or Worker to substitute for the CLI. This actual selected control passes
in 9.04 seconds after the release build; its full native result and PostgreSQL/
TLS/VM cleanup are consumed. The affected original single authenticated Worker
control also passes with the same extracted fixture and assertions. The earlier
CLI failure was the new test expecting raw CRLF inside JSON-encoded user text;
the corrected test decodes the mailbox envelope and checks its complete body
and routing identities. No production transport or source guard changed.

The control checks the complete CRLF/UTF-8 input in the actual provider request,
its exact TLS bytes, the known answer, signed9 report, local conservative wall
hold, once-only central charge, role routing, reply and input acknowledgement.
A public read-only Journal observes the accepted report and retired controller
claim; those observations supply no execution or cleanup authority. Only after
that retirement does the test append valid JSON whitespace to the worker
settings. The original held-source check must refuse the changed bytes through
normal fatal return and owning teardown, with no second provider attempt, VM or
ordinary adapter event. A forced-kill fallback cannot count as successful Native
closure. This does not qualify interrupt/signal shutdown.

Build the current shipped executable before selecting this ignored control;
Cargo does not provide another package's binary to the server integration test:

```bash
python3 -B scripts/project_env.py cargo build --release --locked -j1 \
  -p reasonbraid-node --bin rb-node
```

With explicit pinned mailbox artifacts/assets, an owned PostgreSQL environment
and fresh 8 GiB Native admission, the exact server-test selector is
`mailbox_caller::authenticated_native::cli::shipped_mailbox_cli_enrolls_answers_retires_and_refuses_changed_settings`.
Run it with `cargo test --release --locked -j1 -p reasonbraid-server --test
node_channel -- --ignored --exact <selector> --nocapture --test-threads=1` through
the canonical project launcher. Ordinary test discovery leaves this ignored test
unexecuted. The affected single authenticated Worker control remains its focused
regression companion. All provider answers and authority in these controls are
synthetic. Real-agent LAN use, existing-session connectors, real providers, full
runtime/deployment qualification and historical EOF causes remain separate.

The signed expiry fixture has a separate platform-independent check. Its request
and policy dates use six fractional digits and a `Z` suffix, for example
`2026-12-06T00:30:00.123456Z`. The Native CLI control also checks that the
stored Empty decision preserves the server's receipt ID and UTC instant.

The separate committed-report recovery control keeps the same CLI process and
uses a test-only observer after the production HTTP handler. It pauses the first
successful report response only after the real service has committed the answer.
At that point, the read-only local journal must contain the original saved report
and active controller Claim, with no acceptance. The test snapshots the tenant's
complete command, report, answer, effective accounting, message and sender quota
rows. This is observation of stored facts, not permission to repeat execution.

Releasing that first response returns one controlled HTTP 503 instead of the
successful metadata. The expected recovery is the normal CLI reconciliation
loop: a newer signed lease resends the exact original report/event, receives the
actual replay acceptance and retires the retained cycle. It must preserve the
first accepted time and lease in the receipt, keep every snapshotted domain row
unchanged and create no second provider request or VM. The original positive CLI
control is its companion. The recovery control passes in 8.96 seconds after the
release build; the original positive CLI also passes. Full native results,
actual reconciliation logs and PostgreSQL/TLS/VM cleanup are consumed. The CLI
prints its published report-delivery wrapper error, then reconciles; the test
observes the actual constructed failure status rather than requiring nested HTTP
details in that wrapper. This simulates loss of a successful response after
commit; it does not qualify process crash/restart, physical LAN faults or
arbitrary transport failures.

The Native setup now uses the supported issuance composition before starting
its worker: the deployment-operator APIs issue a finite
`mailbox_handle_grant_issue` site capability to the enrolled human, then that
human uses the [public additional Handle request](authority.md#public-additional-handle-grant-request).
The control checks the exact role/issuer/tenant/action, finite window,
nondelegability and committed grant/effect/site-audit receipts. Repeating the
same request must return the same existing grant without changing its window.
The finite mailbox policy still uses its normal public configuration route.
Both actual positive and recovery CLI controls pass with this setup: two tests
in 18.07 seconds after the release build, with full results and native/PG cleanup
consumed.

This composition still starts with an explicitly synthetic, preexisting tenant
enrollment boundary that permits Handle. It does not provision that boundary
through a new enrollment act. Fresh default boundaries exclude Handle, and
neither tenant administration nor the additional-grant request widens them.
The test uses the disposable database operator and trusted development identity;
it does not qualify production identity authentication or the `rb-site` CLI.

**Completed-cycle restart works:** the original completed-cycle control
confirmed that the old startup forms prevented ordinary restart. After a
known Native answer is accepted, retired and the first process returns through
owning teardown, the same unchanged settings and original valid identity are
refused by those forms. Without enrollment arguments, fresh-form selection exits2; a new token
can be issued successfully, but enrollment of the still-active identity returns
401/already enrolled and the CLI exits1. The existing certificate/key, saved
report/acceptance, domain effects and one provider/VM remain unchanged.

That original reproduction passed in 9.20 seconds as a defect witness. The
explicit resume form above now passes its actual second-process control while
retaining the old fresh-enrollment and active-identity replacement guards. The
paired Native controls pass in 18.81 seconds; all fourteen selected mailbox and
Task startup controls also pass, including the three new resume controls.

The new control first completes the original known Native answer, saved
acceptance, retirement and owning process exit. An existing-identity restart
with different declared call capacity is refused before Worker startup. Another
restart holds a real matched declaration response while the actual protected
settings change; the post-wait source check refuses it before Worker startup.
Restoring the original settings then starts the actual shipped CLI with
`--resume-mailbox`, the same journal/certificate/key and no enrollment token.

That process obtains a newer signed9 lease and receives a real Empty decision
from the production handler. Its exact request id, authorization and decision
time are saved by the client in SQLite under the new epoch. Only after that
consumption does a deliberate settings change trigger the existing normal fatal
return and owning teardown. The original certificate/key bytes, saved report,
acceptance and complete command/report/answer/accounting/message/sender-quota
rows remain unchanged. There is still one provider request, VM, enrollment,
certificate and incarnation; the resume attempts create no enrollment refusal.

This closes the P1 for a completed, accepted and retired cycle on the selected
synthetic Native profile. It does not qualify interrupted-inflight recovery,
crash or signal shutdown, old-binary rollback, real providers or unattended LAN
deployment. The journal's existing-file check is startup preflight, not a new
hostile-local-writer custody guarantee. The separate Task restart candidate
remains pending; its unchanged startup controls are not Task restart proof.

The first repair slice adds an authenticated, read-only
[startup-declaration comparison](node-channel.md#checking-an-existing-startup-declaration).
It checks the sole current enrolled incarnation under the existing signed9
caller guards. The bounded Node client rejects changed session or selection
context. The explicit resume form now uses that comparison before Worker
startup. The API alone grants no execution; the selected actual CLI control
above supplies the completed-cycle restart evidence.

### Retire a completed durable controller cycle

After the actual original host's first report is recorded, its root cleanup has
joined and that exact report has a saved acceptance, retire the scheduling cycle:

```rust
let recorded = node.retire_mailbox_controller(&host).await?;
// New or Existing is scheduling DATA, with no resource or execution grant.
```

The method accepts only this Node's actual retained host. A report row, an
acceptance or a caller-supplied cleanup flag cannot construct its private joined
borrow. It serializes with polling and the original first-choice mutex, checks
the recorded first terminal intent and actual joined root, and requires report
acceptance. Missing terminal report, unfinished cleanup or missing acceptance
refuses before scheduling retirement. Offline retirement is allowed.

Schema20 adds an immutable terminal marker without changing schema19's Empty
columns or active index. One transaction rechecks the complete original command,
its fixed first report and checked acceptance, inserts the first event/time
marker and removes only that cycle's active scheduling row. The canonical
claim, command, attempt, report, acceptance and accounting histories remain.
Storage failure or canceled uncommitted writes keep the original active cycle;
a repeat verifies the same marker and cannot replace its event/time. Retrying
an old retired cycle also leaves a newer active cycle unchanged.

The retirement time records the first local scheduling change, for example
`2026-12-04T18:35:12.123456789+00:00` in SQLite. An exact replay preserves the
same time. A marker with an invalid date makes retirement history incomplete.

This permits the next durable controller request. It does not ACK an input,
repeat a producer or release resources: an unknown report keeps the entire root
and Call holds and the concurrency slot. After the exact durable result, the
method retains historical first-choice retirement data on the same actual closed
host and removes only the matching command/request registry aliases. No
production await separates this bookkeeping and eviction. Dropping the last
actual Original reference can collect it; the host retains no strong backreference.

The same closed host can replay retirement bookkeeping after removal. This
still verifies its complete canonical source/report/acceptance/first marker and
joined root; the private retained data creates no producer, lifetime, fresh first
choice or physical owner. Cached replay uses a checked read-only journal path
and returns only Existing. A missing first marker or reappearing old active row
refuses without creating or repairing retirement history. `is_retained_by`
remains an actual runtime/receive identity observation, not current registry
membership or continuing permission.
`pending_mailbox_original` and `pending_mailbox_host` return no evicted object.
Claiming its old bound request yields RecoveryRequired DATA, without rebuilding
an original from history.

Before its first retirement write, the method marks the actual original for
restricted retry. This private signal queues revalidation, not completion proof.
Polling serializes with retirement and reconciles these actual pending originals
before choosing another Claim, even while Offline. Thus observer loss around
commit can leave the actual original retained; the next poll checks the same
recorded first choice, real joined root, exact accepted report and durable marker,
then completes eviction. Any failure keeps its native cause in the Claim error
and prevents a new Claim. No detached retirement job is spawned.

An actual never-hosted closed original has a separate entry point:

```rust
let closed = node.close_mailbox_original_before_dispatch(
    &original, MailboxBeforeDispatchReason::RuntimeUnavailable,
).await?;
// Deliver its first saved report and retain the checked acceptance first.
let recorded = node.retire_closed_mailbox_controller(&closed).await?;
```

This accepts only the actual `ClosedMailboxOriginal` from the same Node runtime.
Under the original's preparation mutex, it requires the recorded first closure
and that no host was ever attached. A recorded closure prevents any later host
attachment. No host, VM or cleanup owner is created merely to retire this cycle;
report bytes containing zero usage do not supply that proof.

The same transaction checks the exact first report and acceptance and retires
only its scheduling row. The existing closure has already settled any actual
known-unused hold exactly once. Retirement leaves that settlement, immutable full
hold, first deadline and root admission unchanged. An original closed without a
hold acquires none. Missing acceptance or a foreign runtime refuses.

The closed original shares exact registry eviction, pending commit-loss
reconciliation before Claim and checked read-only replay with the hosted path.
After eviction, its client handle still retains the actual Original; dropping
the last such handle permits collection. A later poll can finish an uncertain
retirement from the same actual retained closed original even while Offline.
Opening its journal in a new Node supplies only recovery DATA, with no restored
closed handle or execution owner.

Retained Native Call controllers use the same explicit delivery and retirement
entry points after their first report and actual root joins:

```rust
node.deliver_mailbox_report(command_id).await?;
// The exact first acceptance must be durably recorded before this succeeds.
node.retire_mailbox_controller(&host).await?;
```

A deferred delivery leaves the cycle active. Acceptance records transport history;
retirement still requires the actual joined host. Normal worker automation,
signed production service integration and full window/older-binary/runtime
qualification remain separate. Saved history never reconstructs native custody.

The focused original-host storage control passes missing-profile and explicitly
closed startup variants, all readiness/acceptance refusals, SQLite abort and
cancellation, immutable replay and next-cycle preservation with unknown root
holds intact. Acceptance is controlled fixture DATA here; no Call or Native
producer starts. The directly affected Empty/reopen and schema20 health controls
also pass. These storage controls use fixture acceptance DATA; the selected
retained Native controls compose the actual outbox exchange as described below.

The focused retirement pair also passes actual commit-before-eviction observer
loss and next Offline poll reconciliation. The old Original is collected without
a strong reference cycle; registry lookups are empty, old bound Claim stays
recovery DATA and the same actual closed host preserves bookkeeping replay.
Unknown holds and first producer/report results remain unchanged. A reproduced
lost-marker/restored-row replay defect is fixed: cached replay now refuses
missing or contradictory retirement history without a new write. The existing
poll/cancel/reopen control passes as well. These use controlled acceptance DATA;
the never-hosted path also has focused hold/no-hold controls for actual poll,
SQLite abort/cancellation, commit-loss reconciliation, unchanged unused accounting,
read-only lost-marker refusal and collection after client-handle drop. Acceptance
remains controlled fixture DATA for those storage cases.

Two focused retained known/unknown two-Call Native controls pass. They connect their first
local report to strict loopback report delivery and actual host retirement. They
keep the original source/worker/root joins and full final answer, then exercise a
canceled HTTP observer, an acceptance INSERT failure, Offline deferral and a
same-event retry. The first server acceptance instant survives both failed local
observations. Retirement first refuses missing acceptance, then its actual
commit-before-eviction observer loss is reconciled by the next Offline poll.
Exact aliases disappear; closed controllers remain usable for historical replay,
with no strong reference preventing Original collection. A newer active cycle
is unchanged, and reopening the old bound request yields recovery DATA only.

Delivery and retirement leave the first report, attempt, full hold, root ledger,
Call maxima, cut and producer results unchanged. Known completion retains its
one settlement; a first unknown retains full holds and no settlement. Each case
uses one actual VM and two synthetic provider sources. This is focused Native
composition with loopback acceptance metadata; it does not qualify a signed
central server, central reply/ACK, normal worker automation or the separately
owned runtime incidents.

### Prepare an actual retained original

`Node::prepare_mailbox_original(&retained, policy_file)` requires that Node's
actual live original and a recorded transport receipt. It keeps one privately
chosen attempt ID and the full local hold in the live slot across canceled
futures. The ID is chosen before its first attempt-journal write; retries use it
rather than adopting an ID read from a row. A confirmed attempt or hold whose
history disappears refuses without reconstruction.

```rust
let prepared = node.prepare_mailbox_original(&retained, "mailbox-policy.json").await?;
let original = prepared.original();
let hold_data = prepared.local_hold();
let server_check_time = prepared.server_checked_at();
// As-of preparation facts, not a producer-start permission.
```

The Rust accessor returns the server's original `checked_at` as a
`UtcTimestamp`, with the response's precision. For example, a response
carrying `2026-12-04T18:35:12.123456789Z` exposes the same instant even when
the local clock has a measured offset.

Preparation serializes consumers for the same original, requires a schedulable
Node, verifies the exact Prepared attempt and reserves the full original local
envelope. It captures the actual scoped CheckStart request before local waits;
the server check is sent after reservation/history waits and cannot silently use
a replacement captured pair. Current server refusal produces no prepared alias.
After the response, a new Prepared-state budget check reopens protected local
policy and validates full history/hold/root/window/clock/profile-name restrictions
without recording dispatch. Node state and captured context are checked again.

`Journal::check_mailbox_budget_preparation` is that read-only boundary check.
It samples actual local time after its write lock/history/policy reads, requires
Prepared, and writes no dispatch marker. Like other journal checks, its success
is DATA; only the actual Node flow can create `PreparedMailboxOriginal` from a
live retained slot. The preparation type has private fields and no Clone, serde
or generic data constructor. Repeated successful preparation aliases the same
actual attempt and full hold; it adds no admission, attempt or resource amount.

Cancellation or denial retains the private chosen/recorded binding and full hold
in Node. Current local policy changes can refuse a retry without releasing its
resources. Profile names remain unopened restrictions here. Preparation starts
no process/provider, marks no possible dispatch, charges no measured usage and
releases no resources. The server check time and copied hold are as-of facts,
with no continuing authority or lease lifetime pin. The actual original host
boundary must independently enforce qualified source/profile capacity, fresh
current gates, once-only start, deadline, cancellation and original completion.

### Retain one actual mailbox host attachment

`Node::attach_mailbox_host(prepared, policy_file)` consumes that Node's sealed
`PreparedMailboxOriginal` and attaches one actual host context to its live
original. The policy path is trusted repository-relative operator input. The
context retains the same actual receive, privately chosen attempt and full local
hold; it creates no second reservation, dispatch marker or producer.

```rust
let prepared = node.prepare_mailbox_original(&retained, "mailbox-policy.json").await?;
let host = node.attach_mailbox_host(prepared, "mailbox-policy.json").await?;
let local_hold_data = host.local_hold();
let source_run_data = host.run();
let same_live_host = node.pending_mailbox_host(retained.command_id()).await;
```

Attachment checks actual runtime provenance, the private recorded attempt/hold,
full stored command/request equality and fresh local Prepared budget/policy.
It requires schedulability before and after those waits. Foreign, Offline,
closing/closed, duplicate or incomplete history refuses and returns the same
preparation in `MailboxHostAttachError`; outer diagnostics remain fixed, with
native causes separately available. Cancellation before assignment leaves the
original/attempt/hold retained and creates no replacement host. Assignment and
return have no intervening await; later handle loss leaves the actual context
on Node's original slot.

`MailboxHostAttachment` has private fields, no Clone, serde or public constructor.
A lookup can alias only the actual existing host; reopening the journal supplies
no host even when command/attempt/full hold DATA exists. `is_same_host` checks
actual object identity, and `is_retained_by` observes the original runtime/channel
family. These provenance observations grant no current lease or source permission.
Old preparation aliases cannot attach a second host. Once attached, ordinary
preparation returns HostAttached and the earlier Node pre-dispatch closure
returns HostOwned; resolution belongs to that actual host's later lifecycle.

The context keeps the actual receive through a private Arc and holds weak
registry and original-slot references, without a strong Node/original-slot
backreference. Retaining a host therefore does not create a
registry/controller/Node ownership cycle.
When the original runtime is gone, local preparation checks refuse RuntimeGone;
the actual context and read-only data remain available to its retained handle.
This slice starts no native producer and adds no join operation.

The clocks stay explicit:

| Host observation | Clock meaning |
| --- | --- |
| local_deadline / held deadline | Original immutable local-journal UTC cut. |
| run().deadline() | Same cut as a shared UTC instant in the original command's server clock domain, using the frozen measured offset. |
| monotonic_deadline | First attachment's fixed Instant cut, derived from remaining local deadline. |

The attachment computes the exact remaining time between its local UTC sample
and the held deadline, then adds it to the first monotonic clock sample.
For example, a local sample at `2026-12-04T20:51:00.250Z` and a held deadline
at `2026-12-04T20:51:02.500Z` contribute 2.250 seconds. Attachment refuses
if the UTC cutoff has arrived or the resulting deadline is outside the
monotonic clock's range.

The run cut cannot renew the original reservation. Lookup, policy-check retry or
new handle never rederives the monotonic cut. `check_preparation()` checks live
runtime, schedulability, that cut and fresh local Prepared budget/policy. It is
an as-of local observation: no server CheckStart, source/profile/credential or
producer gate runs, and success cannot become a reusable start permission.
Unknown clock correction is never defaulted to zero; the measured offset is an
estimate, not secure time.

The selected actual HTTP/SQLite control covers canceled attachment wait,
foreign/Offline/duplicate/old-alias/history refusal, one host/attempt/full hold,
actual lookup identity, +5000ms clock-domain conversion and stable first cut.
Policy revocation refuses without credit; reopened rows produce no host and the
weak registry releases while a host handle remains. The directly affected closure
control also refuses host attachment after actual local closure. No current
server/issuer/VM/source/host execution or full feature qualification follows.
The [per-call ledger](node-journal.md) records durable call maxima under
the same mailbox root. The [retained call lifecycle](#retain-an-original-call-before-its-data-write)
claims the original live slot before it waits and keeps its first cutoff.
Preparation, dispatch intent, actual source start and joined completion
remain distinct facts. A canceled wait or uncertain commit keeps the
original owner and unresolved maximum.

### Record one local host intent

The current source adds `MailboxHostLocalPhase` observations: Attached,
IntentClaimed, IntentRecorded, TerminalClaimed and TerminalRecorded.
`record_local_start_intent()` holds the original preparation/closing mutex and
claims the one actual host before its first local validation or write can wait.
It checks the original Prepared budget/policy, records the existing strict local possible-
dispatch marker, then checks the original Dispatched budget/policy and immutable
cut again. Final assignment and return have no intervening await. The final
state-lock wait is followed by another cut/runtime check as well. Terminal
reporting uses the same original preparation/closing mutex.

```rust
let intent = host.record_local_start_intent().await?;
assert!(intent.attachment().is_same_host(&host));
intent.check_local().await?; // as-of local observation only
```

Only one competing alias can obtain `MailboxHostLocalIntent`. It has private
fields and no Clone, serde, public constructor or factory from a phase/row.
Its attachment view aliases the same retained original; it cannot create
another intent. No provider, credential/source startup, current server CheckStart
or native child is created by this operation. Actual producer admission and
known-unused/completion proof remain separate work.

Any error or cancellation after the claim leaves IntentClaimed and the original
full hold retained, including uncertainty about a marker commit. A repeated call
returns LocalIntentClaimed until a terminal choice closes the host, after which
it returns Closing. Dropping a handle, rereading rows or reacquiring an
attachment cannot reset it or renew the first cut. Even a known local refusal
has no implicit retry/refund in this interface. Separate original lifecycle
resolution under PEER-COLLAB.4.4.6.3.3 must establish the relevant proof.

The expanded original HTTP/SQLite control passes on compiled c7c9c922,
including competing aliases, canceled SQL waits, retained full holds and runtime
loss. Its deterministic checkpoint holds that actual final state lock across a
tightened as-of cut. Removing the final post-wait checks fails the expiry
assertion; exact restored source passes without changing the original deadline
or creating an owner. This is focused local lifecycle proof, not issuer,
provider, VM/source, completion, full-feature or opt-in qualification.

### Retain an unknown host outcome

When original completion is unavailable after possible dispatch, the Node can
freeze a conservative report using its actual retained host:

```rust
let saved = node.record_mailbox_host_unknown(&host).await?;
// saved is report DATA. The full reservation remains held.
// If startup was claimed, stop/join its actual resources separately:
if host.local_startup_phase() != MailboxHostStartupPhase::Unclaimed {
    host.finish_local_startup_cleanup().await?;
}
```

The reporting method requires the same Node runtime, actual original receive,
retained host object and private attempt/full hold. The journal must show that
original attempt as Dispatched before the first terminal choice. A canceled
start claim whose marker remains Prepared returns DispatchUnconfirmed; reporting
does not manufacture a dispatch transition. A canceled claim whose marker did
commit can use this path even if no local-intent handle returned.

Under the original preparation/closing mutex, the method fixes one event ID,
report and timestamp before its first report-write await. The outcome is
OutcomeUnknown with CompletionUnavailable and absent usage. There is no caller
outcome, count, receipt or alternate timestamp. The choice closes further local
startup and the existing startup registration gate, while retaining actual native
owners. It does not claim that existing work has stopped or joined. Cleanup uses
the same retained host; call it when startup was claimed, including incomplete
startup. Cleanup needs neither a fresh lease nor schedulability.

Cancellation or a journal error leaves TerminalClaimed and the same first intent
retained. Retry persists only that event/report/time, including when the Node is
Offline. TerminalRecorded means the original writer confirmed the matching
stored report. A repeated call returns that same report. Inspection distinguishes
HostTerminalPending from HostOutcomeUnknown; reopening SQLite provides history
without either live owner. Even a matching committed row cannot promote a live
pending intent before its writer confirms it.

Unknown reporting leaves root and call holds untouched, sends no report or ACK,
and supplies no usage settlement, refund, completion proof or second attempt.
Known reporting and its local accounting require the separate original-consumer
operation below. The focused Node HTTP/SQLite control checks original provenance, Prepared
refusal, a canceled blocked report write, immutable retry, full retained holds
and refusal of further startup. It does not qualify complete host execution or
the broader mailbox feature.

### Record a never-started attached host

`Node::record_mailbox_host_unused(host, reason)` resolves an actual attached host
that never returned a local dispatch intent. The caller supplies only that host
and a closed `MailboxBeforeDispatchReason`, not a report, count, timestamp or
completion flag.

```rust
let saved = node.record_mailbox_host_unused(
    &host,
    MailboxBeforeDispatchReason::RuntimeUnavailable,
).await?;
// A named ordinary refusal with explicit zero usage; local accounting committed.
// saved remains DATA and supplies no additional credit or delivery authority.
```

The operation holds the same original mutex as local-intent/start/terminal
selection. It verifies the actual runtime/original/hold/binding and strict
Prepared history. The private lifecycle must be Attached or a canceled
IntentClaimed; no startup or Call may have been registered. Startup and Call
factories require the unconstructible local-intent handle, which can return only
after Dispatched. Those actual birth rules establish non-use; an empty registry,
phase, row, EOF or report DATA alone never does.

Before a report write can wait, the original fixes its private Unused kind,
reason, event, report and timestamp and closes further work. Its separate private
host borrow reaches the same atomic pre-dispatch terminal/report/zero-settlement
writer as never-hosted closure. Local `held`, `charged` and slot become zero for
that attempt; full hold, admission and deadline remain immutable history. Offline
retry preserves the first choice. A changed reason refuses; report or settlement
failure rolls back the transaction, and an uncertain commit reconciles the same
first settlement. The unknown entry point may retry this already frozen unused
choice but cannot select a new zero result.

Any possible Dispatch, a different terminal kind or public zero-report history
returns UnusedUnavailable and earns no unused credit, even when registrations
are empty. Dispatched work whose completion is unavailable uses original unknown
reporting and retains its full hold. Joined known completion still requires its
actual source/worker and native cleanup evidence. The unused path starts no
native work and does not claim a cleanup join.

Inspection records HostTerminalPending until the actual writer confirms, then
HostClosedBeforeDispatch, distinct from HostCompleted. Reopening supplies checked
accounting/history without a live host or a new proof.

Two focused HTTP/SQLite controls pass: attached and canceled-Prepared intent,
foreign runtime, report/settlement faults, canceled retry, Offline exact replay,
zero accounting/full history and unchanged cutoff. They also refuse possible
Dispatch and public DATA, preserve original unknown full holds and leave all
startup/Call registrations absent. PEER-COLLAB.4.4.6.3.3.2.1 owns implementation;
affected Native known/prior-unknown composition now also passes under child2:
actual Node startup, source/worker/native joins, full65536 answer or immutable
unknown, canceled delivery, receipt-write fault and fixed Offline retry. This is
selected single-Call evidence, with a loopback report service. No full feature,
service reply/ACK or rollout qualification is implied. Report transport remains
the separate fixed outbox API.

### Retain a known single-Call host outcome

After the same original consumer has accepted its actual source completion and
worker terminal, the Node can derive and save its first known result:

```rust
node.receive_mailbox_source_completion(&consumer).await?;
node.receive_mailbox_worker_completion(&consumer).await?;
let saved = node.record_mailbox_host_known(&consumer).await?;
// Actual root cleanup has joined before a new known report is saved.
// The original operation also settles local accounting atomically.
// saved remains DATA; copying it grants no reply, ACK or additional credit.
```

The consumer must belong to this Node's actual retained original. Current
completion agreement checks its source/Dispatch, protected input/key/pin,
original Call, native source and worker waits, complete answer and lifecycle.
The final checks run after the last registry/state wait under the original
startup and child registration gates. Both the local allocation registry and
received-Call registry must contain exactly this one Call. Additional retained
allocations, including canceled ones, refuse with CallConflict before a first
known choice. Use the complete ordered-consumer entry described below for
multiple Calls; a final Call alone cannot stand in for whole-attempt usage.

The operation derives an exact bounded Answer or named Nonpublishable outcome
from the original terminal reader. It takes no caller body, outcome, usage,
receipt, cutoff or completion flag. Source calls/input/output counts keep their
independent unknowns and actual reported zeros. Wall-clock seconds stay unknown.
For example, a source report `(1, None, Some(0))` becomes calls1, unknown input,
output0 and unknown wall time; nothing fills the missing dimensions.

Under the same original mutex used by startup and unknown reporting, the method
fixes the event, complete report and timestamp before cleanup/report awaits, then
closes further work. The actual original startup retains all source/worker/native
owners. Every retained root job must join successfully before a newly selected
known report is persisted. Cleanup failure or cancellation preserves that first
choice and those owners. Retrying can finish the same cleanup/write after the
Node goes Offline or its current credential checks close; it cannot obtain a new
grant or renew the first cutoff.

Both terminal entry points replay an existing first choice. A prior unknown stays
unknown with absent usage and full holds, even when an accepted historical answer
exists. The unknown entry point also cannot bypass joins for an already selected
known result. Without a prior choice, closed/currently refused completion cannot
be promoted using the historical answer/usage getters. Reopening journal rows
creates neither a live consumer nor original completion authority.

Inspection reports HostTerminalPending until the original writer confirms its
matching first report, then HostCompleted for a known completed result or
HostOutcomeUnknown for uncertainty. The original known writer now commits local
settlement with that report after actual cleanup: measured dimensions become
charges, unknown dimensions retain their original amounts, and its concurrency
slot is released. Root admission and current paid boundaries count retained
amounts plus charges. Per-Call maxima and the original full hold remain immutable
history. A prior unknown keeps every amount and its slot. See the node journal's
"Settle an original known mailbox completion" section for examples and rollback/
legacy rules. Report delivery, server publication, reply/ACK and the broader
mailbox feature remain separate work.

The selected optimized native retry completes the full-answer case, including
all 65,536 exact bytes, pre-choice Offline refusal, original root joins, immutable
replay after closure/Offline and full holds. Its unknown-usage case then exposes
a fixture compatibility error: the source accepts a partial usage object, but
the pinned CLI rejects that object with `missing field input_tokens`. The worker
therefore correctly refuses known completion; source0 and VM0 alone cannot
supply it.

A controlled public CLI comparison keeps the same input, pinned firmware and
runtime guards, varying only the synthetic response usage object. Partial usage
produces a failed CLI turn; omitting usage entirely completes and permits answer
projection. No submodule implementation was inspected or changed. The successful
unknown-positive fixture now uses `usage-absent`, with neither a usage object nor
invented token counts. The original partial `usage-unknown` fixture remains for
source-only agreement and normalization checks; its bytes are unchanged.

Twenty provider controls and thirteen actual held TLS controls pass, including
the omission shape and existing partial/zero/over-bound cases. The corrected
pre-accounting four-case original Node test passed in R1460: one selected test,
all four cases,
with actual source0/worker0 and all original native/root cleanup joins consumed.
The test keeps the original startup cutoff of 30 seconds and Call cutoff of 15 seconds.

| Native case | First saved result |
| --- | --- |
| Full protected answer | All 65,536 UTF-8 bytes preserved, including CRLF, tabs and edge spaces; calls/input/output counts are 1/1/1. |
| Entire usage object omitted | Known answer; calls: 1, input/output: unknown. |
| Explicit token zero | Known answer; calls: 1, input/output: 0. Totals and details do not replace these dimensions. |
| Earlier unknown report | The same CompletionUnavailable outcome, absent usage, event and time; accepted historical answer cannot replace it. |

In that pre-accounting run wall time remained unknown and all root/per-Call
holds stayed full. Each case checks foreign/incomplete refusal, pre-choice Offline refusal with no report,
exact replay after key closure/Offline, current-versus-historical completion and
body-free inspection. No caller DATA is passed as completion authority. This is
focused original single-Call implementation verification on the pre-accounting
source. The changed accounting implementation now also passes that same complete
four-case Native test on R1461 source, with 345 filtered tests and 75.83 seconds
of test execution after a 1m50s optimized build.

| Current Native case | Root accounting after first report and replay |
| --- | --- |
| Full protected answer | Calls/input/output are charged1/1/1; wall stays at its original held amount; local slot0. |
| Entire usage object omitted | Calls charged1; input/output and wall remain at their original held amounts; local slot0. |
| Explicit token zero | Calls charged1, input/output charged0; wall stays held; local slot0. |
| Earlier unknown report | No settlement: full original resources and local slot1 remain. |

All four preserve the original full hold/per-Call maxima as historical DATA,
first cutoff, exact report replay after cleanup/Offline and body-free inspection.
Original source0/worker0 and all native/root cleanup joins precede a new known
settlement; copied report/body/count DATA cannot supply that authority. Report
delivery, reply/ACK, nonpublishable execution, multi-Call aggregation and composed
cancellation/controller/full qualification remain separate work.

Reproduce with current pinned inputs/RAM admission, optimized Rust (`--release`),
`-j 1` and one test thread, using filter
`original_mailbox_node_known_report_requires_completion_and_preserves_first_result`.
The observed times are not portable performance benchmarks. The RAM guard
consumes the actual command exit0 and source/worker tests establish the product
assertions. No generic diagnostic receipt, source0 or VM0 alone establishes
original completion. Current accounting evidence is owned by
PEER-COLLAB.4.4.6.5.3.2.2; earlier completion/fixture history remains under
PEER-COLLAB.4.4.6.5.3.1.2.2.2.

The current four-case Native control also exercises storage failure and a
canceled retry in the unknown-usage case. After all original native jobs join,
a controlled settlement insert fails with the journal's Storage error. The
transaction rolls back the terminal/report/accounting together: the attempt
remains Dispatched, no outgoing report or settlement exists, and the complete
budget remains held. The actual Node retains the same first known choice and
reports HostTerminalPending.

A separate SQLite writer then blocks an Offline retry. The test polls and drops
that actual future, releases the lock, and checks the same pending state. The
original unknown-report entry subsequently persists exactly the retained known
event, answer, counts and timestamp while still Offline. It cannot replace the
known choice with unknown or invent token counts. Confirmed replay charges only
once; unknown input/output/wall remain held and the known slot is released.
There is no new producer, supplied DATA permit or production test hook. This
selected recovery sequence passes within all four Native cases in87.16s after a
2m03s build; those times are observations, not benchmarks. Detailed scope is
PEER-COLLAB.4.4.6.5.3.3. Fixed report transport and bounded pending pages are
implemented independently; selected controller composition is described below.
Broader fault and complete service-loop qualification remain pending.

### Retain a known ordered host outcome

The bounded aggregate entry borrows all actual original consumers in received
order. Each source completion must already have been accepted through its
original factory and native waits while its own cutoff was current. The final
consumer also supplies the original worker terminal:

```rust
// consumers contains the retained opaque owners returned for this original host.
// Each actual source completion was received before its original source cut.
let originals: Vec<_> = consumers.iter().collect();
let last = originals.last().copied().expect("original completed Calls");
node.receive_mailbox_worker_completion(last).await?;
let saved = node.record_mailbox_host_known_calls(&originals).await?;
// All original root jobs join before the new report/accounting transaction.
```

The list must contain1..8 actual consumers. Before a first known choice, it must
match every original received-Call slot, in order, and every retained budget
allocation exactly once. Missing, duplicate, foreign or reordered owners refuse;
an extra canceled allocation also prevents a complete match. Ready, input,
clock, child and startup identities must agree with the actual final consumer.
The method derives its counts and result; no caller supplies usage, labels,
source, outcome, status or a replacement cutoff.

An earlier source's accepted completion is a private borrow of its actual
completion/Dispatch/job slots and immutable native report. Its request,
source-input and credential slots must still be the registered originals;
retained first failures, stopped/closed original custody, missing native joins
or a changed channel pair refuse. Source0, completion-reader and Dispatch joins
are checked again. The report must still match that exact original Call and
budget. Public historical usage getters cannot construct this borrow.

This inspection grants no new source or key use after an earlier cutoff. All
existing current-use checks still enforce that cutoff. The final consumer must
pass its current worker/source/key/pin and original root checks after the last
registry wait and again after aggregation. Original root expiry or refusal
prevents a first known choice. No cutoff is renewed.

Calls and known token values are added with checked arithmetic. A missing value
makes only its own aggregate dimension unknown; known subtotals are still
checked for overflow even after a missing value. For example, source reports
`(1, Some(2), Some(3))` and `(1, Some(5), None)` yield calls2, input7, unknown
output and unknown wall time. Known dimensions are charged once; unknown
dimensions retain their original full amounts. The original hold/per-Call
maxima remain history and no empty list can establish unused work.

R1480 implements a selected composition with omitted usage in the earlier
function-call response and known usage in the final response. For example,
`(1, None, None)` followed by `(1, Some(1), Some(1))` must produce calls2 with
unknown input/output and wall time. Under the fixture's original hold, calls2
are charged once, input20/output4096/wall80 remain held, and the completed slot
is released once. The same original report and accounting must replay Offline.
The focused command is:

```bash
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-node --lib \
  original_mailbox_node_ordered_missing_usage_retains_original_holds \
  -- --ignored --nocapture --test-threads=1
```

The 17 transport controls pass, including exact tool history, separate response
holds and cleanup for both fixed ordered modes. R1481 also compiled and passed
one current selected Native run in 25.97 seconds. The first actual accepted
source reports missing tokens, the final source reports known tokens, and the
aggregate retains the original full token/wall holds with zero token charges.
All original joins, once settlement and Offline replay pass. This verifies the
specific nullable composition and the earlier test-helper allowlist repair;
older unattributed failures and full qualification remain separately owned.

The first terminal choice, original root cleanup and atomic report/accounting
writer are shared with the single-consumer entry. Cancellation preserves that
choice for exact retry after cleanup/Offline. An earlier unknown remains
unknown with full holds. These paths grant no additional source use, reply,
input acknowledgement or server settlement.

R1484 verifies both first choices through the actual ordered two-Call path.
In the first fixture, both sources and the final worker complete while current,
then unknown wins before the final cutoff. The known entry returns that exact
unknown report while still current and again after original cleanup and Offline.
Every hold and the slot remain; charges and settlements stay zero.

In the second fixture, earlier usage is absent and final usage is known. A real
SQLite settlement trigger aborts the first known write after original root joins.
The report, terminal transition and accounting roll back together; the original
known intent, event and report time remain frozen. An actual `BEGIN IMMEDIATE`
writer then blocks a retry, whose waiting future is canceled. Calling the
unknown entry while Offline persists that same first known choice. Calls2 are
charged once and the slot is released once; unknown token/wall dimensions retain
their full holds. Both fixtures verify all original native joins, closed keys,
immutable hold/per-Call/cut history and exact replay without another charge.

```bash
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-node --lib \
  original_mailbox_node_ordered_first_choices_survive_faults_and_retry \
  -- --ignored --nocapture --test-threads=1
```

The selected test passes both sequential fixtures in 29.92 seconds. They use
compact normal input and the full final answer with unchanged original cuts.
This is synthetic loopback proof of these paths; full qualification and the
older unknown causes remain separately owned.

PEER-COLLAB.4.4.6.4.2.3.2.3.1 records the successful release build of the
Node test binary and one selected usage test: known sums, independent unknowns,
explicit zero, overflow after an unknown and empty refusal. This verifies type
integration and arithmetic. Child3.2.1 now also passes an actual pinned Native
two-Call positive: the public CLI consumes a fixed function-call response, sends
the matching tool result in a distinct second request and receives the full
65,536-byte final answer. Both original source completions, final worker/VM and
root joins precede one aggregate settlement. Two calls, two input tokens and two output tokens
are charged; wall remains unknown and held, and the completed slot is released once. Full
hold/per-Call history and cutoff remain unchanged; Offline replay preserves the
first report and charge.

The physical terminal factory derives its reader from the last actual Call in
a nonempty, fully received sequence bounded by the original channel capacity.
An incomplete slot refuses; the actual last Call supplies its original current
cutoff. This fixes the earlier one-Call factory refusal without renewing any
earlier source cutoff or accepting a supplied ordinal.

R1482 also passes a selected earlier-budget-expiry composition. It reserves a
new eight-second original budget only after the first actual Call arrives, and
a separate forty-second budget after the second. It accepts the first source0
completion while current, then observes that same earlier cut expire while the
final consumer and root remain current. The original budget and source-input
checks refuse `Expired`. The credential's retained-key guard runs first and
refuses `Source(InvalidData)` with its generic lease-refusal cause. This preserves
the existing private-key contract; it does not grant key or source reuse.

The accepted earlier completion remains free of a first source failure. Its
private original borrow still contributes to one valid calls2/input2/output2
aggregate, with wall unknown, all native joins and closed keys, immutable hold
and per-Call history, once settlement/slot release and exact Offline replay.
The final selected run passes in 29.49 seconds. Startup30s, Call15s and the original
root wall maximum80 remain unchanged. Supplied historical DATA cannot replace
that actual accepted owner. The separately tested final-consumer refusal is
described below.

```bash
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-node --lib \
  original_mailbox_node_ordered_accepted_prior_cut_is_not_renewed \
  -- --ignored --nocapture --test-threads=1
```

The final consumer has a different boundary. R1483 receives both actual
source0 completions and the full 65,536-byte answer/worker0 agreement while
current, then crosses that same final cutoff before requesting a first known
report. Admission refuses `Source(TimedOut)` from the original channel cutoff.
The actual attempt and phase remain unchanged, no report or settlement exists,
and the complete root hold remains.

Recording `CompletionUnavailable` unknown afterward keeps usage absent, all
holds and the local slot intact, with zero charge and no settlement. Separate
original cleanup joins every source/worker/VM/root owner and closes the keys;
both original known and unknown entries replay that exact first unknown report
while Offline. This selected control passes in 23.63 seconds.

This final-cut control uses compact normal input to isolate admission timing;
it retains the full final answer and unchanged startup30s/Call15s/root budget.
Its initial inherited maximum-input setup expired during answer publication,
before the intended wait. The private failure capture traced that current EOF
to the original deadline guard and a later lifecycle cutoff. Earlier controls
retain their maximum-input scope. Neither this captured expiry nor the later
pass can recover the older discarded causes.

```bash
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-node --lib \
  original_mailbox_node_ordered_expired_final_keeps_full_unknown_holds \
  -- --ignored --nocapture --test-threads=1
```

With the pinned Native input environment described below, run the focused
positive through the canonical launcher with one worker/thread:

```bash
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-node --lib \
  original_mailbox_node_ordered_calls_settle_their_original_completions_once \
  -- --ignored --nocapture --test-threads=1
```

Fresh host RAM admission is required before this build/VM test. The two-step
TLS fixture has separate bounded response holds and validates actual captured
request bytes and matching tool history/output. Its 16 transport controls and
the original missing-Call/spent-claim guard also pass. These checks use synthetic
loopback service data.

A separate selected control is implemented for six invalid borrowed lists:
empty, more than eight consumers, missing the earlier consumer, a duplicate,
reversed order and a foreign Node. It checks that each refusal leaves the
original phase/attempt/root and native first-error state unchanged, with no
report or settlement, before the same valid original list can settle once.
Reversed two-Call order is expected to refuse at the missing final-worker
agreement; the earlier consumer cannot stand in for the actual final one.

R1478 compiled and passed one complete selected Native control, including
one valid same-owner aggregate and Offline replay after all six refusals. The
observed boundaries are:

| Borrowed original list or caller | Refusal before a first known choice |
| --- | --- |
| Empty, or more than eight references | `CallConflict` |
| Only the actual final consumer, omitting the earlier one | `CallConflict` |
| The final consumer twice | `CallConflict` |
| Final consumer followed by the earlier consumer | `WorkerCompletionIncomplete` for that earlier, unaccepted final-worker slot |
| A foreign Node given the two actual consumers | `ForeignOriginal` |

Each refusal leaves the original phase and attempt unchanged, with no report,
settlement or first native failure. The current final completion remains usable
for the correct list. This control covers the foreign-Node boundary; it does not
establish mixed-consumer behavior across separate actual originals.

Two earlier attempts remain an open P1 under child3.2.2.1.2.2: worker EOF before
the list helper, then a separate final-current recheck refusal after worker0 and
all six list assertions. Their underlying causes were discarded or hidden by a
generic error display. A later passing run with 4.041 seconds remaining at its
final check does not explain them or establish stability. R1479 then passed a
current-Main retry, including the final private-directory guard, in 29.56 seconds.
Its final current check had 1.744 seconds remaining;
neither older failure recurred. These values do not diagnose the old causes.
Retain their P1 and scoped gate before affected multi-Call runtime qualification.
The selected nullable usage, cutoff refusal and first-choice/fault/cancel/retry
slices now pass their focused controls. Product work proceeds to independent
node8 preparation/drain integration; full9 remains later. Earlier Native
results retain their recorded source scopes.

#### Inspect a fixed-worker failure

The fixed main preserves null stdout/stderr. After original cleanup, a failed
run can create `target/mailbox-workers/worker-*/mailbox-failure.json` through
its actual private working directory. It is ignored generated diagnostic DATA:
mode600, at most16KiB, exclusive first creation and no caller-selected path.
The opened directory must match the actual process working directory by device
and inode; a different private path cannot receive the capture.
It records at most eight error types/modules and eight final traceback
locations per error, plus original startup elapsed/remaining milliseconds.
It also records the actual parent watch's first fixed reason: `stopped`,
`deadline`, `unexpected_input`, `parent_closed` or `reader_error`. A missing
watch or any other value records `null`. This distinguishes the observed
parent stop from later cleanup errors; capture timing alone cannot establish
what first closed the startup.
Exception messages, arguments, source lines, request/body/key values and full
host paths are excluded. Existing capture files are preserved. Success and
foreign working directories create no capture.

For example, locate available captures from the repository root with:

```bash
rg --files --no-ignore target/mailbox-workers | rg '/mailbox-failure.json$'
```

Absence means the diagnostic may be unavailable, never proof of success. The
record supplies no source use, completion, accounting or cleanup authority, and
cannot recover an older discarded cause. Seven actual-entrypoint controls verify
private bounded capture, sanitization, success/no capture, outside-directory
refusal, matching actual directory identity, unchanged canary/failure status and
closed descriptors. The final directory guard also participates in R1479's
current-Main selected Native pass. That pass does not close either older failure.
The original Rust control retains bounded error-chain and remaining-cut
observations; those values cannot renew a cutoff or supply a receipt.

### Start through the original Node

The source now provides `Node::start_mailbox_host` to compose the fixed startup
chain from an actual `MailboxHostLocalIntent` and a trusted operator startup
profile. The focused pinned native control passes publication, policy refusal
after the server check, and canceled startup with queued terminal reporting.
The lower-level operations remain available, with their separate evidence and
limits.

```rust
let intent = host.record_local_start_intent().await?;
let started = node.start_mailbox_host(&intent, "operator-startup.json").await?;
let received = started.ready().receive_call().await?;
let request = received.prepare_request_sources(started.operator_sources()).await?;
// A Call/request still needs its separate original budget, source and current gates.
started.startup().attachment().finish_local_startup_cleanup().await?;
```

The method validates the original Node and host, then holds the original
preparation/closing mutex through profile and operator-file preparation, source
files, environment, channel, fixed child, clock/input/Ready and the fresh server
execution-publication boundary. Terminal reporting waits on that same mutex.
Each existing factory keeps its once claim and actual native jobs before its
waits. No factory reacquires the original mutex; cleanup can stop the actual
resources without current admission or that mutex.

`StartedMailboxHost` has no public constructor, Clone or serde conversion. Its
borrowed accessors expose the actual startup, operator-source holder, Ready and
execution publication. These are the original objects for following Call APIs,
with their original cuts and current checks. No source/provider permission,
measured usage, completion, ACK or budget release follows from the handoff.
Published bytes alone do not prove VM acceptance.

Use `Node::start_system_mailbox_host` with a protected version 2 startup
profile. It runs the same original handoff and returns a
`StartedMailboxHost<PreparedSystemMailboxHostStartup>`.

```rust
let started = node.start_system_mailbox_host(
    &intent,
    "target/mailbox-operator/system-mailbox-profile.json",
).await?;
let system_profile = started.startup().profile();
let ready = started.ready();
```

The system handoff holds the original protected profile, source files, Ready
and Execute publication under the same preparation lock and cutoff. Its
startup accessor returns the typed system profile. The pinned control
`original_system_mailbox_node_start_composes_original_owners` passes through
original Execute and joined cleanup. Source preparation and completion use
the original Call after startup.

Cancellation or failure can leave incomplete startup without a returned
`StartedMailboxHost`. The existing host retains those real slots/jobs; another
start cannot reset them or construct a replacement owner. Keep the host for its
unknown-report and cleanup operations. When startup was claimed, cleanup uses
that same attachment, including when the composite operation returned no handle.
Full original holds remain reserved. The selected native check observes the
actual original mutex, once startup, foreign-Node refusal, same-epoch token
replacement, Offline refusal, immutable cuts, the original worker's joined
cleanup and unchanged holds. Cancellation releases the real SQLite writer before
requiring terminal completion; dropping a waiting future does not promise its
SQLite worker immediately becomes available. No earlier receipt is reclassified
as this result.

Use the pinned input paths shown in the native preparation example below, one
build worker and one test thread, with the filter
`original_mailbox_node_start_composes_actual_owners_and_serializes_terminal`
and `--ignored --nocapture --test-threads=1`. The inputs must pass their current
pins and RAM admission. This is focused Node startup/handoff evidence, not
successful VM/SDK/provider use, known completion, accounting or full feature
qualification.

### Retain startup across canceled ticks

`Node::mailbox_host_startup_controller(intent, startup_profile)` consumes an
actual local intent and retains one original `start_mailbox_host` future. Its
profile name is trusted repository-relative operator input. Construction starts
no factory or native work; `start` polls that same future.

Canceling a borrowed `controller.start()` observer leaves its future in the
controller. A later tick continues it, preserving the original first cut,
profile claim, local intent and all real native owners. It does not call a
once-only factory again. Once completed, `start` and `result` borrow the same
first result, including its original error. `intent` and `host` expose the
actual retained intent/attachment for subsequent Call handling and diagnosis.

`finish_cleanup` drops an unfinished startup observer, closes this controller
with the fixed `Closing` result, then invokes the actual host's existing cleanup.
That explicit stop is no producer outcome. An already completed result remains
exact. Cleanup failure or cancellation leaves the same host for another cleanup
call; neither case resets startup or earns credit. If cleanup wins before any
startup factory, the native owner installs its actual closed registration and
joins it. A later startup factory refuses that same once slot. This closes native
custody without inventing an unused fact, outcome or refund.

The controller keeps the original Node registry alive without storing a
future back inside that registry. It creates no background supervisor or
replacement producer. Dropping a controller makes no successful-cleanup claim:
the Node still retains the actual owners, whose native stop/join destructors
run when their last actual owner is dropped. Consume explicit cleanup before
retiring the controller's operation. The retained cycle and
[explicit normal Worker](#run-mailbox-progress-through-normal-worker-ticks)
compose Call/source/terminal orchestration. Protected operator activation and
full runtime qualification remain separate.

```rust
let mut controller = node.mailbox_host_startup_controller(intent, "operator-startup.json")?;
match controller.start().await {
    Ok(started) => {
        // Use this actual Ready and operator-source holder for bounded Calls.
        let ready = started.ready();
        let operator = started.operator_sources();
    }
    Err(error) => eprintln!("{error}"), // first failure stays in the controller
}
controller.finish_cleanup().await?;
```

For protected system startup, construct the controller with
`Node::system_mailbox_host_startup_controller`. It holds the original version 2
startup and supports the same next-frame, Call, report and cleanup operations.

```rust
let mut startup = node.system_mailbox_host_startup_controller(
    intent,
    "target/mailbox-operator/system-mailbox-profile.json",
)?;
startup.start().await?;
let mut call = startup.call_controller(maximum)?;
let ready = call.prepare().await?;
```

### Retain one bounded Call through source Ready

After actual startup succeeds, `controller.call_controller(maximum)` prepares
one original Call using a trusted finite `HostBudgetLimits`. The maximum comes
from operator configuration. It is fixed for this controller and checked by the
existing one-call/request/response bounds and the original local/root ledger;
message text supplies neither limits nor runtime, provider or credential choices.

```rust
let mut call = controller.call_controller(maximum)?;
match call.prepare().await {
    Ok(ready) => {
        let request = ready.request_sources();
        let consumer = ready.consumer();
        // Source use still needs Node::publish_mailbox_source_dispatch.
    }
    Err(error) => eprintln!("{error}"),
}
```

Construction requires this controller's actual successful, open startup, but
starts no work. `prepare` freshly checks the actual Ready before allocating,
then reserves one local Call, records its intent and source
binding, receives the next actual SDK Call, prepares its original request/input
sources, endpoint, credential, consumer and clock, and receives source Ready.
The fixture path checks its selected certificate and eight source roles. The
system path binds seven roles and uses its protected credential and endpoint
from the same Call. Each factory retains its current checks and first cut.
The controller retains those objects in `ReadyMailboxHostCall` and returns a
borrowed reference from `prepare`. There is no history constructor or
serialization conversion.

Canceling a borrowed `prepare` observer retains the same future. Repeated
preparation borrows the same first Ready or failure, without another allocation
or factory. Keep every Call controller through source/worker completion and
aggregate terminal recording. Ready alone supplies no source-use grant, known
usage, input ACK or budget credit. Guarded Dispatch and source completion remain
separate operations, composed by the explicit retained source method below.

`call.finish_root_cleanup()` explicitly stops an unfinished observer and joins
the entire original startup root, including earlier Calls. It closes further
root work. A completed first result remains historical data, and cleanup supplies
no replacement producer, terminal outcome or refund. Normal worker/operator
activation and complete controller orchestration remain separate.

The selected controller control passes two distinct actual SDK Calls, separately
checked Dispatch and source completion, the exact 65,536-byte final worker
answer, aggregate native cleanup, once accounting and Offline replay. This is
focused integration evidence. A preceding run's worker EOF remains a separately
owned P1: its capture records closed startup during response delivery but lacks
the first parent stop reason. Later passes do not attribute or close it. The
current bounded capture retains that reason for a recurrence; affected runtime
qualification and activation remain held until attributable resolution.

### Retain guarded source Dispatch and completion

`call.dispatch_and_complete_source()` explicitly runs guarded source use. It
prepares the original Call if needed, then keeps one future that invokes the
original Node's `publish_mailbox_source_dispatch` and
`receive_mailbox_source_completion` in order. The future holds the same actual
Ready and consumer; it accepts no caller-supplied metadata, grant, key, body,
lease pin or cutoff.
Directly claiming either stage first makes the composite method refuse its
original once guard.

Fixture and system Calls use the same completion and report controllers.
The source checks the reply length, digest and actual Call. The producer
delivers that reply through the Call's original guest FIFO. After source
agreement, the final worker must complete before a known-usage report can
settle the original holds. If a fresh Dispatch decision denies use, the
controller retains the refusal. Conservative reporting can record
`OutcomeUnknown` with no usage and keep the original holds.

Two local system controls exercise the source and producer independently.
The source uses a controlled result to return a matching reply and completion
with one Call, one input token and one output token. The producer receives and
delivers a 22-byte synthetic reply for a 413,136-byte input on its original
guest FIFO. Both controls join their peers. The original Node accounting
control is scheduled in the integrated native verification task.

```rust
let mut call = controller.call_controller(maximum)?;
call.prepare().await?; // Only source Ready; no provider use yet.
call.dispatch_and_complete_source().await?;
let consumer = call.result().unwrap().unwrap().consumer();
// Keep this actual consumer for original worker and aggregate terminal checks.
```

Canceling a borrowed observer during SQL, server, native publication or
completion waits leaves that original future in the controller. A later call
resumes it. It does not re-enter either once-only operation or create another
CheckStart, publisher, source or completion reader. The original publisher
still enforces fresh server capture, lease pin, current original resources and
native write/join checks; completion still needs the original source report,
actual joins and current original agreement.

`source_result()` is absent while pending and borrows the first failure or
returns the retained `Ok(())` after completion. A preparation failure is also
reported there, without a source attempt. Repeated calls retain the same first
result. A historical success supplies no continuing provider permission,
worker answer, terminal report, input ACK or budget credit. Original worker and
aggregate terminal recording remain separate.

`finish_root_cleanup()` first closes any pending retained preparation/source
observer, then consumes the original entire-root cleanup. Closing an unfinished
observer records the fixed controller-close failure; completed results stay
unchanged. No outcome, successful cleanup or refund follows from that fixed
failure alone. Cleanup failure retains original custody for another cleanup
call. Worker/terminal owners and the explicit normal Worker driver compose this
component as described above. Full runtime qualification remains pending, with
the current and older P1 incidents still open. The focused source
control uses compact normal input while preserving the full final answer and
original deadlines. It does not renew maximum-input qualification or resolve
those incidents.

### Preserve the original next frame

The physical channel now keeps one bounded next frame before handing its bytes
to the Call or terminal decoder. It claims that read on the actual channel
before checks or I/O. Once framing and family routing succeed, it retains the
exact length prefix, payload and first header instant before the original
resource postchecks. A duplicate or failed claim cannot restart the read. Another
frame is eligible only after the preceding actual Call consumed its frame.

The routing family is DATA: Call, or the answer/nonpublishable/lifecycle terminal
family. It does not accept a Call, prove finality or establish any outcome.
Unknown families, invalid lengths and partial frames refuse. The strict original
Call and terminal decoders still validate the full records and actual owners.
No caller-supplied buffer, ordinal or reader constructs this channel handoff.

A Call consumes the buffered bytes once and uses the payload cutoff captured
at the original header receipt, bounded by the original root and profile
lifetime. Handoff cannot renew that cutoff. Only the actual terminal factory
can move a terminal prefix to its once-only reader. That reader feeds the exact
prefix and payload to the existing strict decoder before reading the remaining
physical stream. It still requires the last actual Call's cutoff, complete
answer/lifecycle/EOF and actual direct-child/source/worker/root joins.
An unfinished read or buffered Call cannot supply terminal custody.

The actual Ready/root registers each next-read slot before its checks and retains
the native job before waiting for its result. Original cleanup closes registration, requests physical EOF and joins every
registered next read before its completed-root predicate can succeed. Pending
Node reads prevent a separate Call or terminal factory from consuming the same
frame. A completed family still supplies no outcome or accounting proof.

The explicit normal Worker uses this actual routing. Existing public Call and
final-worker methods retain their explicit contracts; a worker must not guess
finality from capacity, count or timeout.

Five focused controls pass bounded routing DATA, exact bytes, cut expiry,
untouched-creator once-refusal and unchanged strict terminal DATA decoding.
The selected actual Native two-Call path also passes the new Call buffer,
original direct terminal completion, report/receipt retry and final retirement.
Successful original prefetched terminal routing remains part of the retained
Node next-step integration; these checks do not establish that later path.

### Retain the actual next-step operation

After successful actual startup, create one next-step operation from that same
startup controller. Construction starts no native read. Keep the operation while
awaiting its original receive:

```rust
let mut next = controller.next_step_controller()?;
let family = next.receive().await?.kind();
```

`MailboxHostNextKind::Call` means the actual pending frame belongs to the Call
family. Use the existing `call_controller(maximum)` and its preparation/source
operations to consume it under the trusted finite maximum and original cutoff.
`Terminal` routes the actual pending prefix to the original final-worker path.
It does not establish that the work succeeded: the last actual Call's accepted
source, strict answer/lifecycle/EOF, direct wait and original joins still govern
`complete_worker()`. A terminal family with no actual Call supplies no known
completion; preserve a conservative result through the original reporting path.

The step has private fields, no Clone/serde/public constructor, and exposes only
routing DATA. Copying a kind or choosing an enum value cannot create the actual
pending frame, Call or worker owner. Incomplete, failed or already closed startup
refuses the next-step constructor. Another operation at the same actual Call
position cannot claim a second native read; only consumption of that actual Call
permits the next position. Neither a supplied ordinal nor a Call count chooses
terminal success.

Canceling a borrowed `receive()` observer leaves its same future pending in the
controller. `result()` is absent while pending, then borrows the first success or
failure. Repeated `receive()` returns that same result without rereading a frame
or renewing any cut. A completed result remains historical DATA after cleanup or
registry eviction, with no continuing permission.

`next.finish_root_cleanup()` first closes its own unfinished observer, then joins
the actual entire root, including registered next reads and existing Call/source/
worker jobs. A finished result remains unchanged. Explicit observer closure is
not a producer outcome or unused-resource proof. Cleanup failure retains original
custody for another cleanup call. The protected settings below supply only
configuration; the explicit normal Worker cycle/tick driver uses these same
actual frame owners.

The constructor/refusal integration passes its focused startup check. Both
selected actual Native known/unknown two-Call controllers also pass Call and
prefetched-terminal routing, after-read observer cancellation, competing-reader
refusal and replay of the same first result after cleanup and retirement. They
retain the strict source/worker validation, full 65,536-byte answer, original root
joins, report retry, acceptance and retirement checks. These are pinned synthetic
loopback controls. The normal Worker cycle/tick driver is implemented separately;
composed normal Native validation and full verification retain their own scope.
These earlier controls do not attribute historical EOF failures.

### Prepare explicit mailbox worker settings

`MailboxWorkerConfig` supplies bounded operator settings for the explicit
normal Worker entry point. It has no default and starts nothing. The complete
configuration is a closed JSON object with an 8,192-byte limit before decoding.
For the fixed synthetic profile, save version 1 as
`target/mailbox-operator/worker.json`.

```json
{
  "version": 1,
  "policy": "target/mailbox-operator/policy.json",
  "startup_profile": "target/mailbox-operator/mailbox-profile.json",
  "max_calls": 2,
  "call_maximum": {
    "calls": 1,
    "input_tokens": 4096,
    "output_tokens": 4096,
    "wall_clock_seconds": 10,
    "request_bytes": 2097152,
    "response_bytes": 2097152
  }
}
```

For the system-trust profile, save version 2 as
`target/mailbox-operator/system-worker.json`.

```json
{
  "version": 2,
  "policy": "target/mailbox-operator/policy.json",
  "startup_profile": "target/mailbox-operator/system-mailbox-profile.json",
  "max_calls": 2,
  "call_maximum": {
    "calls": 1,
    "input_tokens": 4096,
    "output_tokens": 4096,
    "wall_clock_seconds": 10,
    "request_bytes": 2097152,
    "response_bytes": 2097152
  }
}
```

All fields are required. The root and `call_maximum` must be named objects.
Positional arrays, unsupported versions, unknown or duplicate fields, scalar
coercions and trailing JSON refuse. Both names must be distinct canonical
repository-relative paths. Parsing opens neither name. The protected mailbox
policy and startup profile remain separate files with their own formats and checks;
configuration does not replace the policy's explicit enabled/disclosure decisions.

`max_calls` is an additional ceiling from 1 through 8, applied to actual Calls.
It cannot enlarge the original root's available resources or tell the driver
whether the next frame is terminal. Actual routing still determines the family;
only strict original completion can establish an outcome. One fixed
`call_maximum` supplies the trusted maximum for each Call. It uses the existing
Call validator: exactly one Call, positive wall seconds, all six values finite
and within the exact SQLite integer range, with dedicated request/response byte
caps. Zero input/output-token or byte maxima remain hard ceilings. The original
ledger must still admit each Call against actual remaining root headroom; this
example does not promise that two Calls fit an arbitrary root or lifetime.

Use `parse(bytes)` for a data snapshot or `load_file(relative)` for a fresh
protected snapshot. For the actual configuration source, retain its file owner:

```rust
let settings = MailboxWorkerConfig::hold_file(
    "target/mailbox-operator/worker.json",
)?;
settings.check_source()?;
let policy_name = settings.config().policy();
let profile_name = settings.config().startup_profile();
let maximum = settings.config().call_maximum();
// Keep settings through its consumer; recheck its source after waits.
```

File loading uses the existing protected same-volume reader: owned regular file,
canonical components, no symlinks, extra hard links, extended ACLs, writable
group/other components or nested repositories. The nonclone
`HeldMailboxWorkerConfig` retains the original descriptor and exact source
identity/bytes. Equal-byte file replacement, source changes or deletion make its
next source check refuse. Cloning the configuration snapshot retains only DATA;
it cannot substitute for that file owner, current policy or original host custody.
Referenced profiles, artifacts, credentials, journal and producer stay unopened.
The normal Worker carries the selected version into native startup, where it
opens the corresponding profile under the same retained mailbox intent. See
[System-trust operator profile](messages.md#system-trust-operator-profile) for
the system profile fields and their checks.

Four focused parser/protected-file controls pass the exact JSON bounds,
explicit maxima and capacities, closed-field/type/path refusals, unopened
references and original source change/replacement/deletion/link/mode checks.
The explicit poll, progression, setup and hosted components use these settings.
Normal `Worker::tick` integration and explicit CLI selection use the actual held
settings as described above; these settings alone enable no default mailbox mode.

### Retain actual preparation before hosted work

`MailboxCycleController` starts from the Node's actual retained Original and
actual held worker configuration. It claims one driver slot on that exact live
registry object before any awaited preparation. The claim provides no admission,
producer, completion or unused-resource permission. A foreign, inactive or
already claimed Original refuses; journal history or copied IDs cannot construct
another setup owner.

```rust
let settings = MailboxWorkerConfig::hold_file(
    "target/mailbox-operator/worker.json",
)?;
let mut cycle = node.mailbox_cycle_controller(original, settings)?;
let hosted = cycle.prepare().await?;
// Actual hosted controller; startup and source use remain its guarded operations.
```

Construction starts no producer. On construction failure,
`MailboxCycleBuildError::into_parts()` returns the native cause, the same actual
Original and held settings. Refusal does not silently discard their custody.

The setup controller retains one prepare/attach/local-intent future and its
actual inputs outside a borrowed `prepare()` observer. Canceling that observer
leaves the same pending future. Resuming does not select another attempt,
reserve another hold or repeat a completed CheckStart. Actual Node APIs still
check current state, policy, root resources and the first immutable cutoff at
their own boundaries. Setup may record an attempt, full hold and possible-
Dispatch marker; it starts no guest, guest-frame read or source producer.

The held configuration source is checked around observed setup waits. A changed
source, including equal bytes on a replacement inode, refuses further setup.
`setup_failure()` keeps the first native cause; repeated `prepare()` returns that
same refusal without restarting. Actual Original and any acquired host remain
retained for the separately guarded refusal-closure path.

On success, `hosted()`/`hosted_mut()` expose only that actual hosted controller.
Setup drops its Original aliases at handoff so later actual retirement can
collect the Original while the wrapper stays alive. The actual protected file
owner is privately shared through the hosted consumer; a cloned settings DATA
snapshot cannot replace it. `phase()`, `request_id()` and `command_id()` are
scheduling/correlation DATA, with no continuing eligibility or producer grant.

`stop_preparation()` closes only unfinished setup and releases its awaited
operation guards. It preserves actual inputs and any original hold/host on the
Node; a completed refusal or hosted handoff stays unchanged. Its boolean result
proves no non-use or cleanup. Unused credit still requires the original strict
Prepared/never-started proof. Possible Dispatched history remains conservative
even when a local-intent observation was lost or never returned to this caller.

The focused actual Original/SQLite control passes cancellation, foreign and
duplicate input recovery, configuration replacement, explicit stop, first refusal
and hosted handoff. It also checks cleanup before the first startup poll, later
startup refusal and setup-alias collection through actual retirement. Controlled
acceptance DATA isolates that last lifetime check; strict HTTP delivery is covered
by the separate finishing control. The existing startup cancellation and first-
result regression also passes. These checks start no VM. Retained Claim/cycle
progression and the explicit normal Worker wiring are described above; these
APIs alone enable no default mailbox mode.

### Close a setup refusal through its actual owner

`MailboxCycleController::progress()` observes the same setup future and then
progresses its actual hosted controller, or resolves the first setup refusal
through the original local closure APIs:

```rust
let first_local_report = cycle.progress().await?;
// Borrowed report DATA after local closure/root cleanup; retain the cycle.
```

The refusal path uses the actual Original and any actual attached host. It does
not reconstruct either from an ID, phase, saved report or journal row. A host
whose observation was lost is selected only as an existing alias on that exact
Original. The original APIs then independently enforce their proof requirements:

- A never-hosted Original uses guarded pre-dispatch closure and retains its
  actual `ClosedMailboxOriginal`. No host or native job is fabricated.
- An attached host first uses strict Prepared-only unused reporting. Its actual
  hold and birth rules must prove that no startup or Call registered. This may
  settle the original known-unused hold once.
- Only `UnusedUnavailable` selects the original conservative entry. That entry
  requires checked possible-Dispatch history or the exact first frozen choice.
  Empty registrations, a failed setup or a dropped intent do not earn zero
  usage. An unknown report preserves full holds and has no known usage.

A pending SQL closure future stays inside the controller when a borrowed
`progress()` observer is canceled. A finished storage error permits another
attempt through the same original API, preserving its first reason, event,
report and time. `setup_failure()` keeps the first setup cause even after local
closure succeeds. Closing does not require the changed settings file to become
valid again or fresh execution admission; it is also available while Offline.

The actual saved report and owner remain outside subsequent cleanup. An unused
report must commit before startup registration closes. Once saved, another
observation retries only the actual root join and never re-enters unused
persistence after that close. No failed producer restarts. `result()` stays
absent until the actual closure or host root cleanup finishes; later progress
returns the same local report. For this refusal branch, phase `Reported` means
that local boundary. Phase `Hosted` records the separate actual hosted handoff;
its controller exposes its own detailed execution phase.

`closed_original()` and `refusal_host()` borrow the actual successful closure or
attached refusal owner for explicit use with the existing frozen-report delivery
and accepted-retirement APIs. They do not convert the report into custody.
After the finishing method below observes native retirement, those aliases are
released and both getters return `None`. The saved local report stays available.
Local `Reported` is neither central acceptance nor controller retirement.
Retained Claim/cycle progression and explicit normal tick wiring are described above.

The focused real Original/SQLite control passes all three boundaries with report
INSERT rollback, canceled SQL observation and Offline retry. It verifies the
first event/report/time and setup cause, actual retained owner, host root joins,
zero accounting once versus unknown full holds, and one original CheckStart.
The Dispatched case drops an actual returned intent; it does not claim a test at
the unreturned-intent boundary. No VM or central report acceptance is used.

### Finish the same setup or refusal cycle

`MailboxCycleController::finish()` composes setup, the actual hosted execution or
local refusal, frozen-report delivery and native accepted retirement:

```rust
match cycle.finish().await? {
    Some(retirement) => {
        // Historical result of this completed native retirement operation.
    }
    None => {
        // Original report delivery deferred; keep the cycle and observe later.
    }
}
```

A hosted handoff delegates to that same actual hosted controller's finish.
A refused setup keeps its actual closed Original or attached host. Delivery uses
the original frozen outbox; retirement receives that actual owner and still
checks the native first choice, root joins, durable central acceptance and
scheduling cycle. A saved report, receipt or phase cannot stand in for custody.

Pending HTTP, SQL and postcommit retirement futures remain in the controller
when a borrowed finish observer is canceled. Another observation resumes the
same future. Only a finished delivery error/deferral or retirement error starts
another attempt through the original API. Setup, producer work and the first
report choice do not restart. `delivery_result()` and `retirement_result()`
borrow the current attempt's observation; a deferral is not acceptance.

After observing native retirement success, the refusal controller releases both
its setup Original and actual closure/host aliases. This permits the Original
to collect while the wrapper stays alive. `result()` and `setup_failure()` keep
the exact first local report and cause; the cached retirement result remains
historical DATA. Repeated finish reuses that result without recreating an owner,
repeating a request or authorizing a fresh Claim. The original normal Claim
entry must independently satisfy its durable gates.

Both cycle types expose `close_finishing_observers()` to drop only unfinished
transport/retirement futures and release their locks. Native original owners,
frozen report and any pending retirement intent remain for guarded retry or
reconciliation, including after an uncertain commit. A completed first result
stays unchanged. This method neither stops pending preparation/local refusal
nor claims root cleanup, unused credit, acceptance or retirement.

The focused actual strict HTTP/SQLite finishing control passes never-hosted and
Prepared known-unused refusal plus Dispatched unknown. It checks retained HTTP
observation, receipt rollback and first acceptance, retirement rollback, canceled
SQL, explicit finishing-observer close and retained postcommit observation.
Actual registry eviction and weak collection occur with the wrapper alive; first
report, cause, result and marker stay exact, with zero settlement once or full
unknown holds unchanged. The directly affected existing hosted-finish control
also passes. No VM or normal tick qualification is implied.

Post-feature verification now passes strict production-library Node lint and
five selected controls: physical Ready decoding, noninheritable input-directory
guards, all eight retained source identities, canceled refusal storage, and
accepted refusal retirement. Four diagnostic accessors are compiled only for
tests; production source checks remain in place. Hosted delegation and the
separate refusal helpers retain the original controller, pending futures and
first results. These results do not establish a full suite or renew VM/provider
qualification.

### Retain one hosted cycle through its local report

`MailboxHostCycleController` composes the original startup, next-read, Call,
source, final-worker and report operations. Construct it from an actual returned
`MailboxHostLocalIntent` and an actual held worker configuration. Its policy name
must match that original host; no command ID, phase, report or restored journal
row can construct this owner. Construction starts no producer:

```rust
let settings = MailboxWorkerConfig::hold_file(
    "target/mailbox-operator/worker.json",
)?;
let mut cycle = node.mailbox_host_cycle_controller(intent, settings)?;
let first_local_report = cycle.progress().await?;
```

The controller keeps each original operation as a field while a borrowed
`progress()` observer waits. Canceling that observer retains the same pending
startup, frame read, source, worker or report future. The next observation resumes
it. Actual Call frames create bounded Call controllers using the configured
maximum; each source must pass original guarded Dispatch and completion before
the next read. An actual terminal frame selects the last actual Call's strict
worker-completion path. Capacity never predicts terminal success. A terminal
without an actual Call or an additional Call beyond capacity takes the
conservative path through the original host.

Held configuration is checked between observed executing operations, including
after awaited operations before further execution. These are as-of source checks;
the original Node still enforces current policy, held profiles, budget, paid
start and original cuts inside each operation. Configuration changes stop further
progression and do not prevent cleanup or persistence of the original report.

A startup, Call, source, worker or known-report refusal preserves its first actual
error in `failure()`, including the native cause. The controller stops every
unfinished observer synchronously before awaiting whole-root cleanup, releasing
locks held by a canceled report future. It then uses the actual original
conservative report entry. That entry preserves an already frozen known or
unused choice and its proof requirements; it cannot manufacture another choice,
known outcome or resource credit from the error or phase. Without an existing
choice, actual possible-dispatch history governs the conservative unknown report.

Incomplete cleanup or report-storage errors return with their actual owners
retained. Cleanup can also complete every native join while preserving an earlier
source/job error. The cycle consumes the original cleanup operation's private
joined value and retains that diagnostic in `cleanup_failure()`. Its `failure()`
still keeps the first native cause. That completed stop can proceed to the
original conservative report; the public `finish_local_startup_cleanup()` method
continues returning its native error. Published `Joined` phase DATA cannot replace
the actual operation or supply a join, outcome or refund.

A later `progress()` retries only incomplete original cleanup or report persistence,
including while Offline; it never restarts a failed producer. Event, report,
usage and first choice remain with the original Node. Explicit
`finish_root_cleanup()` closes pending observers before the actual root join.
It preserves any completed first result and grants no known-unused credit.
Cleanup also works before the first startup poll: it atomically claims a closed
native startup slot, then joins that same root. A later startup factory cannot
claim the slot or reopen registration. This actual closed owner supplies no
known-unused outcome; possible dispatch still retains full holds.

`phase()` and `call_count()` are scheduling DATA. `result()` stays absent until
phase `Reported`: the first report is saved locally and the actual root is joined.
Repeated `progress()` then returns the same first local result. `failure()` stays
historical if conservative reporting succeeds. `Reported` does not establish
central delivery, acceptance or controller retirement. Use the finishing method
below for those original operations. The retained pre-host refusal and finishing
paths and explicit normal tick integration are described above. Protected
operator startup and full runtime qualification remain separate.

The focused actual failed-startup control passes missing-profile and explicit-
stop variants with canceled SQLite startup/report waits, first-cause retention,
report INSERT failure/retry, root joins and unchanged full holds/no settlement.
The existing standalone startup cancellation/first-result control also passes.
Selected actual normal Worker known/unknown Native controls now pass, including
first-cause retention when an active source loses schedulability, actual joined
cleanup with its diagnostic, frozen reporting and accepted retirement. The
earlier individual-controller passes keep their own narrower scope.

### Deliver and retire the same hosted cycle

`cycle.finish()` first progresses that same hosted execution to its local report,
then delivers the original frozen outbox report and retires the actual joined
host after durable central acceptance:

```rust
match cycle.finish().await? {
    Some(first_retirement) => {
        // Historical insertion result of this completed original operation.
    }
    None => {
        // Delivery deferred; retain this cycle for a later observation.
    }
}
```

The controller retains each pending HTTP and retirement future. Canceling a
borrowed `finish()` observer leaves the same operation pending. A later call
resumes it, including a retirement that committed before its observer was lost.
Only a finished delivery error/deferral or retirement error creates another
attempt through the original API. The report event, body, disposition and first
acceptance remain fixed; successful delivery is reused while retirement retries.
No producer operation is restarted, and no separate input ACK or accounting path
is added.

`delivery_result()` borrows the current transport attempt. `Deferred` supplies no
acceptance; the next explicit finishing attempt may retry when the Node becomes
schedulable. Native transport or receipt-storage failures are preserved under
`MailboxHostError::ReportDelivery`, including their original error source.
`retirement_result()` borrows the actual retirement attempt. Receipt DATA never
replaces its actual same-Node host, original joins, first report, durable
acceptance and controller-cycle checks.

Explicit `finish_root_cleanup()` also closes unfinished finishing observers,
releasing their held locks. The fixed outbox and pending retirement remain owned
by the original Node APIs; cleanup grants no producer retry or budget credit.
Completed local report, delivery and retirement results stay unchanged. A
successful finishing result is historical DATA, with no continuing permission or
new owner. Every later Claim still uses the original durable controller gates.
`phase()` remains `Reported` for the local component, and `result()` keeps its
same first local report throughout finishing and registry eviction.

The focused actual strict HTTP/SQLite control passes canceled delivery, receipt
rollback, Offline deferral, retirement rollback/canceled SQL, actual postcommit
observation loss and weak collection. It preserves first report/cause/acceptance/
marker/results and full unknown holds after missing-profile or explicit-stop
startup. These are synthetic loopback controls without a VM or happy-known
execution. Happy-path composed Native validation, pre-host progression, normal
tick wiring and full runtime qualification remain separate.

### Retain the original final worker completion

After accepting the actual final Call's source completion, use
`call.complete_worker()` to retain the original worker reader and agreement:

```rust
calls.last_mut().expect("actual final Call").complete_worker().await?;
let originals: Vec<_> = calls.iter()
    .map(|call| call.result().unwrap().unwrap().consumer()).collect();
let saved = node.record_mailbox_host_known_calls(&originals).await?;
```

The caller selects the actual final Call. The wrapper infers no finality from
counts or saved DATA. The original Node validates accepted source custody,
terminal sequence, complete answer/lifecycle/EOF, the actual worker wait and
current original scope and cutoff. `complete_worker` may prepare the Call if
needed, but it does not dispatch provider work; original source acceptance must
already exist. Call it after the source operation. A first refusal, including an
early precondition refusal, stays this controller's first worker result.

Canceling a borrowed worker observer keeps that same future. A later call resumes
its original SQL/native waits rather than re-entering the once-only worker API.
`worker_result()` remains absent while pending and returns the first borrowed
failure or historical `Ok(())` afterward; an original preparation failure is also
reported there without a worker attempt. Success is no terminal report, input
ACK, continuing use permission or budget credit.

Whole-root cleanup closes a pending worker observer before source/preparation
cleanup, retaining the original native owners through their real joins. Completed
first results stay unchanged. The explicit stop supplies no successful producer
outcome. Keeping a worker result and retrying persistence of a frozen report are
separate operations: report failure must not start another worker reader. The
retained report operations below implement that separation. Normal worker,
operator and full runtime qualification remain later work.

### Retain known-report persistence and retry

After actual source and final worker completion, retain a report operation from
one through eight prepared Call controllers belonging to the same startup:

```rust
let mut report = {
    let actual_calls: Vec<_> = calls.iter().collect();
    controller.known_report_controller(&actual_calls)?
};
let saved = report.persist().await?; // Borrowed immutable report DATA.
```

The constructor keeps private live aliases, starts no native work and accepts
no report body, event, usage, IDs or cutoff. Empty or oversized input refuses;
an unprepared Call or Call from another startup refuses. Preparation alone is
no completion proof: the original Node still checks the exact complete ordered
Call registry, accepted source and current final worker custody, scope and cut
before choosing a first known report. A previously chosen unknown stays unknown.
Known recording consumes the original native root joins before atomic local
report/accounting persistence. No input ACK or server settlement follows.

Canceling a borrowed `persist()` observer leaves the same future pending.
`result()` is absent while pending, then borrows that attempt's result. Repeated
`persist()` calls retain the same failure until an explicit retry:

```rust
// After observing a storage failure, keep all original controllers alive.
let saved = report.retry().await?;
```

`retry()` replaces only a finished failed persistence attempt. It calls only the
original report API with the same actual consumers. If an attempt is pending,
it resumes that future; success stays cached. The original Node preserves the
first event, report, time and nullable usage across storage failure, cancellation,
cleanup and Offline retry. Before any first choice, its current completion
checks still apply. Source and worker controllers retain their own first
producer results; storage retries never dispatch, reread a worker or renew a
lifetime. The cached report is historical DATA and grants no execution or
accounting authority. The explicit normal Worker composes these same owners;
affected runtime qualification stays subject to the separately owned EOF
incidents and full verification.

The selected two-Call Native control passes the original source/worker/root
path, a real settlement-write abort and a canceled SQLite-blocked retry while
Offline. It checks exact first choice, rollback, one settlement, cached success
and unchanged producer results. This focused control uses compact normal input
and the full final answer; maximum-input qualification and full runtime
verification remain separate.

### Retain conservative reporting and explicit cleanup

When current original completion is unavailable after possible dispatch, create
an unknown-report operation from the same startup controller. It also works
after startup failure; its constructor needs no successful Ready or Call DATA.
Stop pending producer operations before conservative reporting. For a failed or
canceled startup with no Call operations:

```rust
controller.finish_cleanup().await?; // Stops its pending startup future, then joins.
let mut report = controller.unknown_report_controller();
let saved = report.persist().await?;
report.finish_root_cleanup().await?;
```

For started Calls, stop their pending controller operations before the original
root cleanup as well. Reporting does not stop those retained producer futures.
The unknown operation invokes only the original Node's
`record_mailbox_host_unknown`: checked possible Dispatched identity and the
original full hold are still required. It cannot replace a first known choice;
that choice still requires original native joins and exact accounting. A first
unknown remains `CompletionUnavailable`, usage stays absent and all root/Call
holds and the concurrency slot stay retained. Native cleanup supplies no credit.

`report.finish_root_cleanup()` drops its own pending persistence future before
joining the actual root. This releases any original locks retained by a canceled
report observer. It sets an unfinished attempt's controller-close failure;
already completed attempt results remain unchanged. Cleanup failure/cancellation
keeps the original native owners for another cleanup call. This operation grants
no known outcome and starts no replacement producer.

A first terminal choice remains on the actual original even when cleanup drops
the pending writer. Afterward, `report.retry()` can persist that exact choice
through the same original API, including while Offline. Without a first choice,
closed historical worker success cannot become new known completion; use the
conservative operation. A later known-report operation replays a first unknown
unchanged. Startup/source/worker controllers retain their own first producer
errors, separately from retryable report storage and explicit-close failures.
The selected retained controller path also composes actual strict outbox
acceptance and [terminal retirement](#retire-a-completed-durable-controller-cycle).
The explicit normal Worker now composes these actual owners; protected operator
activation and full runtime qualification remain separate.

Focused controls pass failed-profile and explicitly closed startup variants,
unknown-report INSERT rollback, canceled SQLite retry, explicit writer/root
cleanup and exact Offline persistence with full holds. The Native pair also
passes known reporting canceled before its first choice, root cleanup followed
by conservative unknown and unchanged known-entry replay, plus the existing
known-report retry control. These use actual two-Call source/worker custody and
full answers. They do not close the separately owned EOF incidents or qualify
normal worker automation, maximum inputs or full runtime behavior.

### Deliver the original controller result

The selected composed control uses the retained startup controller around
`start_mailbox_host` through actual original Call/source/worker completion and
report delivery. Repeated starts borrow the same actual Started object. It retains the same
startup/operator/Ready/Call and consumer throughout. Accepted source/worker
completion and all root native joins establish the original report; the outbox
then transports that frozen report without reconstructing execution.

After the original consumer's completion lifecycle described above:

```rust
let saved = node.record_mailbox_host_known(&consumer).await?;
match node.deliver_mailbox_report(saved.report.command_id).await? {
    MailboxReportDeliveryProgress::Recorded(receipt) => {
        println!("{}", receipt.acceptance.event_id);
    }
    MailboxReportDeliveryProgress::Deferred => {
        // The fixed intent remains pending for a later connected sweep.
    }
}
```

The focused Native control covers a full65536-byte Answer and a first unknown
result that stays unknown. Both consume actual source0/worker0/VM/reader/drain/
root waits and close the original key. The known case charges measured local
counts and releases its slot; the unknown case retains its full hold and slot.
Transport receipt DATA changes neither result nor local accounting.

In the full-answer case, cancellation after the loopback service receives the
report leaves no local receipt. A following acceptance INSERT fault also leaves
it pending. Retrying through `deliver_pending_mailbox_reports` sends the same
event/report/mode and keeps the first server acceptance epoch/time. Once recorded,
Offline replay returns that receipt without another RPC. No failure starts
another runtime or replaces the first cutoff.

Use the same pinned inputs and serial optimized command as the startup control,
with filter `original_mailbox_node_controller_delivers_its_frozen_original_report`.
The selected test passes both cases in43.68s after a2m21s build; these are
observations, not benchmarks. PEER-COLLAB.4.4.6.5.4 owns this focused result.
The rerun after unused-host implementation passes both cases under
PEER-COLLAB.4.4.6.3.3.2.2, against those earlier worker inputs. Focused prepared
grammar and bounded HTTP compatibility also pass under PEER-COLLAB.4.4.6.6.1:
prepared9 refuses legacy versions and retains its finite strict boundaries.
Ordered request factories now retain local custody as described below. Their
automatic controller loop and aggregate completion remain pending, with the same
original owners and first cutoff required. Current changed-worker Native
verification is owned by PEER-COLLAB.4.4.6.4.2.3.2.3 after that implementation;
the earlier pass does not qualify those changed inputs.

Its report responder is loopback: signed-service reply/quota/central settlement/
input ACK, real-provider, ordered multi-Call, complete feature and rollout
qualification remain separate. Ordinary8 is unchanged; the production9/8
endpoint requires its original signed9 session.

### Prepare one original startup profile

`MailboxHostLocalIntent::prepare_local_startup(profile_file)` binds a held
operator profile to that actual mailbox host. After validating the trusted
relative path, it claims one retained startup slot before its first awaited
local check. Competing calls cannot create another preparation.

```rust
let startup = intent.prepare_local_startup(
    "target/mailbox-operator/mailbox-profile.json",
).await?;
startup.check_local().await?; // As-of local/policy/source checks only.
let first_startup_cut = startup.monotonic_deadline();
let settings_data = startup.profile();
```

The held profile must select the original local hold's runtime and provider
names. Its startup lifetime begins at the first claim, including time already
spent waiting for local admission and reading the operator file. The fixed
startup cut is the earlier of that bound and the original host's monotonic cut.
Neither cut is renewed by repeated checks or another attachment alias.

The returned `PreparedMailboxHostStartup` has private fields and no Clone,
serde or constructor from data. `profile()` returns only immutable settings;
`attachment()` aliases the same host. Its local checks verify the held source
before and after current local budget/policy and Node checks, including SQL
waits, then sample the startup cut again. A valid equal-byte file replacement
during a SQL wait therefore refuses when the wait finishes.

`MailboxHostLocalIntent::prepare_local_system_startup(profile_file)` selects the
held version 2 profile through the same original startup slot. The version 1
and version 2 methods compete for that slot. Whichever claims it first retains
the claim through failure or cancellation.

```rust
let startup = intent.prepare_local_system_startup(
    "target/mailbox-operator/system-mailbox-profile.json",
).await?;
startup.check_local().await?;
let first_startup_cut = startup.monotonic_deadline();
let system_settings = startup.profile();
```

The resulting `PreparedSystemMailboxHostStartup` keeps the original host and
protected profile together. It checks the original policy's runtime and
provider names, uses the earlier startup cutoff, and rechecks the held file
and local admission across waits. The system version exposes its own profile
data. System runtime/source preparation and execution require later steps.

`local_startup_phase()` on the attachment reports Unclaimed, Claimed or
ProfileHeld. These are as-of observations: ProfileHeld remains an observation
if the source later changes or expires. Cancellation, failure or handle loss
keeps the claimed slot and original full hold. Installed profile/cut custody
stays on that slot; no replacement preparation, retry, refund or release is
inferred. The slot holds no strong Host or Node backreference.

The selected actual HTTP/SQLite control passes concurrent once claims,
current-policy refusal, changed profile name after a blocked SQL wait and
canceled preparation retaining its claim. Existing original clock/hold and
weak-registry checks still pass. This is local profile preparation only:
fixed worker source, channel, Ready/input exchange, received Call/request and
credential custody are separate steps. No worker, runtime, artifact,
certificate, provider credential or process is opened or started here. Current
server and paid producer admission, native cleanup, completion and accounting
remain separate; no full feature qualification follows this focused control.

#### Original-bound startup and readiness data

The retained preparation derives protocol5 data with no caller-supplied scope,
input, source selector or replacement deadline:

```rust
let prepare_data = startup.preparation_frame().await?;
let complete_input_data = startup.input_frames().await?;
let ready_data = startup.parse_readiness(&ready_json_payload).await?;
// Encoding/parsing does not send, receive or authenticate a worker.
```

The preparation frame has a four-byte big-endian length followed by at most
4,096 bytes of closed JSON. Both families carry protocol 5, profile
`darwin_arm64_serial_mailbox`, the original scope, held runtime, artifacts and
provider paths, the operator's host control port and both remaining lifetimes.
Fixture startup uses kind `prepare_mailbox` and adds its certificate path and
fixture port. `PreparedSystemMailboxHostStartup::preparation_frame()` encodes
kind `prepare_mailbox_system` with the three protected paths and host control
port. Remaining whole startup milliseconds come from the
first cut; the call allowance is capped by that remainder. Less than one whole
millisecond refuses. Oversized combined configuration refuses rather than
truncating a name or increasing the frame allowance.

Each preparation method checks original local, policy and source state before
and after encoding. A selected Node test reads both actual protected profile
shapes, checks exact wire fields, call lifetime clamping, expiration and the
payload cap. The native sender uses the same encoder after the original clock.

Input records carry that same original scope and exact complete canonical run;
they use the existing [bounded input record contract](#bounded-mailbox-input-records).
No mailbox text becomes a path, script or budget selector.

Ready JSON has exactly protocol5, kind guest_mailbox_ready and scope_id matching
the retained original. The payload limit is4096 bytes before deserialization;
the caller supplies the payload without its length prefix. Wrong families,
scopes, duplicates, unknown fields and invalid integer types refuse.
`MailboxStartupReadyData` is untrusted label data. Parsing it records no
once-only receive or readiness transition and authenticates no worker source.

`scripts/harness_mailbox_startup_wire.py` independently decodes the closed
preparation data and encodes bounded Ready labels. The system producer decoder
accepts protocol 5 kind `prepare_mailbox_system` with the original scope,
runtime, artifacts and provider references, host control port and both
lifetimes. It rejects fixture port and certificate fields. The fixture
decoder still requires the original complete fixture shape. Six focused
Python tests check bounds, mixed/ambiguous refusals and original input. The
selected actual original Rust control also crosses that decoder and the
complete input reader, then validates its returned Ready data. This measures
data interoperability on the controlled original; no worker/channel/VM or
provider has started.

A stored frame is not continuing permission or a renewed timer. The eventual
actual sender must derive fresh data at its boundary and enforce the same
original cut through writes, reads and native cleanup. Fixed source/work,
actual channel startup and once-only Ready/input delivery remain separately
owned before received Call, credential or producer integration.

#### Retain native mailbox startup input

`scripts/harness_mailbox_startup.py` adds an unselected `MailboxStartup` library
owner. Its no-argument `from_stdio()` factory obtains the actual quiescent
native pipe bootstrap, using the existing descriptor transport and its claimed
close ledger. The caller must satisfy that transport's main-thread and startup
conditions. This creates physical pipe custody; it authenticates no Node,
original mailbox host, authority or budget.

```python
startup = MailboxStartup.from_stdio()
try:
    startup.receive_input()       # Reads the actual pipe once; no supplied bytes.
    startup.check_preparation()
    original_data = startup.input # Complete immutable DATA only.
finally:
    startup.finish()             # Requires the actual input reader to have ended.
```

The owner reads one bounded preparation frame and then at most the finite
mailbox input record stream. It keeps the typed fixture or system preparation
selected by that frame. The complete shared input decoder validates every
record and the whole envelope before the owner publishes any input. It can
retain the full413136-byte envelope. It uses a separate mailbox input binding;
the contribution task's32768-byte input contract remains independent.

The first preparation frame must arrive within the bootstrap's original
five-second window. Once that frame supplies its bounded lifetime, the input
cut is anchored to the same original child startup instant. A delayed frame
does not begin a fresh lifetime. The eventual Node sender must first observe
the original child clock preface and derive its remaining frame at that
boundary; an old stored frame cannot renew the original host's cut.

`receive_input()` claims once before reading. Failure, EOF, expiry or a second
attempt creates no replacement receiver. `offer` and complete `input` remain
inspection data after close or expiry. No runtime/provider profile, certificate,
credential, work file, VM, Ready publication, Call or provider is opened here.

`close()` stops new receives while retaining the imported descriptors. An active
read ends through its original deadline or actual parent EOF.
`MailboxStartupCleanupPending` retains the owner when `finish()` encounters an
active reader or unresolved native cleanup. End and join that reader before
calling the exception's `finish_cleanup()`; inspection data is no proof of that
join. Cleanup delegates to the existing once-claimed native close ledger and
never reconstructs ownership from descriptor numbers or saved labels.

Four focused controls run seven isolated native children. The full envelope
arrives unchanged; wrong family/scope, excessive frame, parent EOF and delayed
expiry refuse. A pending reader keeps all four imported descriptors until
actual EOF and join. Every child restores its signal mask and reports zero
leftover descriptors, with parent reader/writer threads joined. These are
native transport controls; fixed worker/source selection, protected input/work
preparation, original Node channel/Call binding and runtime qualification remain
separate implementation steps.

#### Retain protected runtime, provider and certificate sources

`scripts/harness_mailbox_sources.py` adds `MailboxProfileSources.from_startup`.
It requires the actual complete `MailboxStartup` input owner, claims one source
state before protected file I/O and installs that state on the startup. Losing
the returned handle leaves the actual file descriptors retained there.

```python
sources = MailboxProfileSources.from_startup(startup)
try:
    sources.check_preparation()
    provider_intent = sources.provider_settings  # Immutable DATA; no key.
    same_sources = startup.retained_profile_sources()
    assert same_sources.is_same_sources(sources)
finally:
    sources.close()
startup.finish()
```

Preparation holds the operator-selected runtime profile and pinned assets,
the provider profile and its protected directories. The fixture kind also
holds exact certificate bytes and requires the fixed endpoint and probe model.
Certificate loading is capped at 4,096 bytes and checks the PEM header and
held name and bytes. The system kind uses the protected HTTPS profile and
operator model, refuses the fixture hostname, and opens no certificate.
Neither shape reads credential contents or starts work, a VM, a runtime
query or a provider operation.

The original startup retains one actual source state, with a weak cancellation
reference back to that startup. A lookup aliases only that state; saved data,
settings or a scope label cannot construct absent custody. Repeated preparation
refuses even after failure or closure. The same first deadline and cancellation
apply before and after file preparation; no constructor accepts a replacement
cut. Metadata inspection remains available after cancellation or expiry.

Startup cleanup refuses while the source scope remains open. Close serializes
source inspection and file closure, preserves actual errors across repeated
calls, and never retries a released descriptor number. `private_causes` exposes
the original preparation/close exceptions as diagnostics. Startup cleanup keeps
source close failures visible too; a later clean-looking callback return cannot
erase the original failure or establish completion/accounting credit.

Five focused source controls run seven isolated native children with actual
complete input and protected files, using small controlled asset pins. They
exercise retained lookup/handle loss, cancellation, equal-byte provider and
certificate replacement, wrong model, and a positively observed native close
failure with descriptor reuse. All source descriptors close; the input owner's
four imports stay held until its scopes end. The system cases verify the
complete input, first cut, configured provider model, no certificate, and
fixture-domain refusal. Normal-path weak references show
no startup/source ownership cycle. The seven directly affected native input
cases also pass. No real installed-asset, TLS, Node, worker or VM qualification
follows these controlled source tests. Explicit boot/work preparation follows
below; fixed worker/channel integration remains separate.

#### Prepare boot and private VM files

The same actual source owner offers `prepare_work()`. This takes no replacement
input, path, deadline or cancellation signal. It claims preparation once before
opening boot files or creating work, and retains the resulting scopes on the
original startup state. A failed first attempt cannot be retried.

```python
sources = MailboxProfileSources.from_startup(startup)
try:
    sources.prepare_work()
    sources.check_preparation()
    private_path_data = sources.work_relative
    fixed_argv_data = sources.prepared_arguments()  # Does not launch anything.
finally:
    sources.close()
startup.finish()
```

Preparation requires a boot artifact directory separate from the runtime's
attempt directory, including ancestor overlap. It holds the existing mailbox
qualification file and three pinned boot files. Work uses an exclusively created
private `mailbox-<uuid>` directory below the held runtime attempt directory.
Eight collisions refuse; an existing directory is never adopted, repaired,
changed or deleted. Partial and completed files remain for owned diagnostics.

Inside that new directory, preparation holds `owner.json` with the original
scope and complete-input digest, exact `mailbox-input.json` bytes, firmware-v2
manifest and bounded parts, two inference FIFOs, and the initial sparse1GiB
disk with read/write descriptors. It also holds the fixed installed QEMU
executable for metadata checks. The input and firmware receive all413136 bytes
when that is the original extent; no task-input conversion or truncation occurs.
All scopes use the first startup deadline and cancellation signal. Credential
contents remain unread. No executable query, child, VM, provider or network
operation begins.

`check()` inspects original held/named files, bytes and identity, including
after expiry or cancellation. `prepared_arguments()` rechecks the original cut
and returns only fixed argument DATA for the original host-control port. A path,
argument list, marker or successful file check grants no launch, Node/Call,
spending, completion or accounting permission.

Close cancels first and closes the actual VM-file consumer before any borrowed
boot, work or profile descriptor. Concurrent consumer cleanup retains every
outer scope until that invocation ends. A same-thread active consumer refuses
close and keeps those scopes for later cleanup. The first refusal or native
close error remains visible even after cleanup finishes; released descriptor
numbers are never retried. Startup pipes remain held until source cleanup ends.

Five focused controls run eleven isolated native startup children with actual
protected files, complete input and forty retained preparation descriptors on
successful cases. They check exclusive collision handling, overlap and partial
failure, equal-byte input replacement, cancellation and first-cut refusal.
Controlled bodies exercise the actual VM preparation's execute/close methods
and thread joins without starting a native VM. An injected actual input-FD close
failure positively observes one close, preserves the original cause and leaves
a test-owned reused descriptor alive. Every child consumes its threads/imports
and reports no leftover descriptors. Small patched boot/asset pins, a controlled
executable and8KiB disk establish custody behavior only; installed assets,
native runtime, worker source/channel and full feature qualification remain
separate gates.

#### Publish original mailbox preparation data

The preparation path of the actual `MailboxStartup` uses three once-only operations:
`announce_clock()`, `announce_readiness()` and `wait_preparation_end()`.
They use its original imported control pipes and accept no supplied frame,
source, scope, deadline or descriptor number.

```python
startup = MailboxStartup.from_stdio()  # Quiescent native bootstrap first.
startup.announce_clock()
startup.receive_input()
sources = MailboxProfileSources.from_startup(startup)
try:
    sources.prepare_work()
    startup.announce_readiness()
    stop_data = startup.wait_preparation_end()  # Only parent EOF is accepted.
finally:
    sources.close()
startup.finish()
```

Clock publication sends exactly `b"RB-MAILBOX-CLOCK-1\n"` before any input
receive. It uses the startup's original five-second bootstrap window. This
fixed preface carries no timestamp or permission. A future actual Node launcher
must receive it before deriving fresh remaining-time preparation data; a saved
frame cannot renew the first cut. This mailbox preface differs from the task
worker's clock family.

Readiness requires successful clock publication, complete original input and
actual retained boot/work/VM-file preparation. It checks those original sources
before, during and after the bounded send, then writes the existing protocol5
length-prefixed `guest_mailbox_ready` frame with the original scope. The first
startup deadline covers preparation and send; no receipt starts a new timer.
These are actual local writes of preparation DATA. They authenticate no Node,
source origin, received Call, paid authorization or completed producer.

The following preparation-end wait accepts only EOF from that original parent
pipe. Any byte, including a proposed execution command, refuses. Cancellation
and the first deadline also refuse; this library provides no execution route.
Each operation claims before I/O, and failures never reset its claim. Duplicate
operations refuse without canceling the first operation. An active send or read
keeps the original imports alive even if source cleanup has finished.
`finish()` refuses until that operation's active scope ends. A caller that starts
an I/O thread must join it before final cleanup. Only the operation's own private
token clears its active marker; this is no outer thread-join or accounting proof.

Three focused controls run seven isolated native children. They observe the
exact distinct clock and Ready bytes, complete413136 input, EOF, duplicate and
unprepared-phase refusals, extra-byte refusal and an advanced-clock expiry
control. Controlled selector boundaries keep actual publisher/read scopes open
while `finish()` refuses and all four imports remain held. Both threads then
return/join, and all original/imported descriptors match the expected census.
The parent writer's intentional EOF close is checked explicitly. The seven
existing native input cases also pass. Small boot/assets/disk fixtures and
controlled wait boundaries establish this I/O ownership contract only; fixed
isolated main, Rust interpreter/source custody, actual Node channel/Call and
native runtime/producer/full qualification remain separately owned work.

#### Receive the original execution publication

A `startup.receive_execution()` API handles the fixed main's post-Ready wait.
It accepts no bytes, descriptor, callback,
scope or replacement deadline. After this startup has published actual Ready,
it claims the same sole reader as `wait_preparation_end()` before waiting on
the original retained control pipe. Choosing either path consumes that shared
claim; a duplicate or concurrent call refuses without stopping the original read.

```python
# After the same actual startup/input/source preparation and Ready publication:
publication = startup.receive_execution()
if publication is None:
    pass  # Original parent EOF; no execution record received.
else:
    assert publication is startup.execution_data  # Immutable received DATA only.
    # The fixed coordinator must use the retained original owners.
```

The reader handles fragmented four-byte length prefixes and payloads. It
refuses zero or more than4096 payload bytes before allocating that payload,
partial EOF, malformed protocol5 execution data, a different scope or a digest
that does not match the entire immutable input received by this startup. Even
otherwise equivalent JSON with different trailing whitespace does not match.
The original absolute startup cut and current source checks apply before and
after each readiness wait/read; no incoming frame extends that cut.

Only the claimed reader cancels its startup on a payload/read failure. An active
read retains all imported descriptors through cancellation and attempted cleanup;
`finish()` still waits for that actual operation to return. A caller-owned reader
thread must be joined. Successfully received immutable labels remain inspectable
through `execution_data` after cleanup, with no current-use permission.

Five focused controls now exercise18 isolated native cases for this shared
channel: full413136-byte input, Ready, fragmented publication, EOF, duplicate/
concurrent claims, changed raw-input digest/scope, malformed bounds/truncation,
original cut, replaced profile bytes and active-read cancellation/cleanup. All
original imports and threads are consumed with no leftovers; source slots stay
unclaimed and the prepared VM remains unused in those receiver controls. The
replaced-profile control waits for the fixture peer's complete publication,
then edits the prepared profile and checks that the receiver refuses execution.
The actual fixed main below now uses this receiver before its coordinator. The receiver grants no
original Node/source origin, Call, VM/provider execution, spending or accounting
authority. Actual source association, consumer/grant and producer integration
remain separately owned.

#### Fixed isolated mailbox main

`scripts/harness_mailbox_worker.py` is a distinct, currently unselected
entrypoint. It accepts no selector arguments and requires isolated
Python, disabled site loading and environment import paths, and disabled
bytecode writes (`-I -B -S`). This is a source contract, not a new user-facing
activation command or a qualified runtime selection.

The main checks quiescent single-thread startup with only the three expected
stdio descriptors, requires null stdout/stderr, then imports its fixed native
bootstrap on stdin. Unexpected inherited descriptors refuse without being
inspected or swept closed. The read-only kernel descriptor inventory is an OS
input; private files and diagnostic output stay on the repository volume.

After native bootstrap it publishes the distinct mailbox clock, receives the
complete original input, retains profiles and boot/private VM files, sends
Ready and receives one bounded matched protocol5 Execute or original parent EOF.
EOF closes preparation without a watcher, runtime query or Call/source-slot
claim. Malformed, partial, foreign-scope, wrong-input and legacy execution
publications refuse before runtime. A matched publication invokes only the
same startup's fixed retained coordinator, described below. That coordinator
derives the original caller/VM/parent, first Call, reply, answer and lifecycle;
no flag selects an alternate command, source, body, callback or cut.

The main retains actual startup through synchronous I/O and coordinator cleanup.
Before a coordinator exists, cleanup looks up retained source state even when a
factory failed before returning a handle, closes it and finishes original pipes.
Once a coordinator exists, the main consumes its original pending cleanup until
actual retirement. Unknown caller/parent/VM starts preserve the process, files
and control; missing thread identity proves no absence. Cleanup observes only
original acknowledgement, joins, loan release, admissible first lifecycle and
outer closes. It starts no caller/VM/Call/answer and renews no cut. Its observation
can outlive the original work cut and remain pending without acknowledgement.
Parent EOF alone does not retire unresolved native custody. An interruption of
the observation wait is retained while cleanup continues. Same-root pending
markers do not accumulate as a new failure on each observation.

Original exceptions remain held through cleanup. Exit0 requires either original
EOF with clean preparation cleanup or complete local coordinator flow/send/
cleanup without retained failures. Any preparation, execution, unexpected input or cleanup
failure returns1; invalid flags/arguments return2. These local exit statuses and
Ready bytes grant no Node/Call, spending, completion or accounting permission.
Stdout/stderr remain null, and participant input or private exception text is
not emitted there.

Four preparation/refusal controls consume nine native children: four execute the actual
fixed source file as the main module with controlled small assets/runtime/disk,
one checks actual bootstrap/clock/stdio before a post-entry test seam, three
check flags/argv/wrong stdio, and one checks an inherited-descriptor refusal
against a still-owned parent canary. Complete413136 input, exact clock/Ready,
EOF success, provider refusal before Ready and extra-byte failure pass. A
controlled error raised after actual source closure forces exit1 while original
pipe cleanup still completes; this particular injected error is not a native
FD-close qualification. Each composed child confirms no descriptors remain
beyond its original stdio, no source slot is claimed and no VM has run. Every
direct child is reaped. Test-only recording/asset patches provide scoped main
and custody evidence; installed assets, actual Rust interpreter/private-work
binding, original Node/channel/Call and native producer/full feature qualification
remain separate work before public Node selection.

Fifteen additional controls execute this same fixed source file as the isolated
main module, using original native bootstrap/full input/control, small controlled
boot/runtime pins, a diagnostic first-Call guest and a separate quiescent
eight-lease source peer. Together all19 focused controls pass. The complete
route returns0 only after exact reply delivery, ordered answer/lifecycle and
actual caller/VM/parent/source/root cleanup. Query and answer faults remain
failed. Unknown caller/parent/VM starts keep the actual process and scopes alive
before a separate diagnostic acknowledgement releases their native start.
Interrupted caller and parent joins are consumed; a parent interruption after
lifecycle sends nothing again. An interrupted cleanup-observation sleep keeps
unknown scopes held. Actual parent EOF while a diagnostic guest awaits its reply
stops and reaps that guest before failed terminal cleanup. Foreign scope, changed
input digest, legacy/partial Execute and original expiry start no VM. All actual
children/threads join; descriptors drain and private lookups remain empty.
These are diagnostic-child controls, with actual VM/firmware/SDK, original
Node/source/grant/provider/paid/accounting proof still pending under
`PEER-COLLAB.4.4.6.4.3.4.2` and `PEER-COLLAB.4.4.6.4.3.4.3`. Node terminal
reception remains under `PEER-COLLAB.4.4.6.5`; public selection stays closed.

#### Record the unselected worker's source inputs

The fixed mailbox worker's static review pointer lives in
`.doctrine/source_reviews.toml`, separately from the source-main pointer. Its
bounded inventory is derived from authored sources rather than read from a
generated JSON input. It records the fixed
entrypoint, every file in its flat local Python import closure with exact byte
length and SHA-256, and entry names in its actual `scripts/` search directory.
Directory contents outside that search path are not added merely because they
contain tests. Tracked top-level names include possible extension-module
candidates; adding a name can change import resolution outside the literal
local import closure. Unexpected untracked names refuse review. Generated
`__pycache__` and Finder `.DS_Store` entries are excluded so clean and cached
checkouts share the same record. The import walker still sees cache/package
names when checking unsupported imports; excluding cache metadata does not
establish which bytecode an interpreter actually loads.

```bash
python3 -B scripts/project_env.py python3 -B scripts/check_mailbox_worker_sources.py
python3 -B scripts/project_env.py python3 -B scripts/check_mailbox_worker_sources.py --export
```

The required project hook derives the reviewed inventory from the Git revision
introducing its authored marker. Source, namespace, schema or selector-code drift
requires an explicit task-owned review and a new work unit. A new marker needs
its new staged owning record and binds only the exact index; full history is
required, and unavailable provenance refuses. Diagnostic `--export` writes both
inventories under ignored `target/source-reviews/` and changes no review.
The node build independently derives these reviewed contracts into Cargo's
ignored output directory; see [building](annex-building.md#repository-local-development-and-verification).
The checker reuses the existing flat-import reader, which refuses
untracked local inputs, relative/local package imports and direct dynamic or
reflective import/execution forms requiring further review. Original bounded
same-volume source reads check each file before and after reading. Source and
namespace changes, missing files, symlinks, duplicate JSON fields and numeric/
boolean type changes cannot silently match the recorded snapshot.

| Static mailbox source-review component | Bound |
| --- | --- |
| Local Python source files | 128 |
| Aggregate complete source bytes | 1MiB |
| Script-directory namespace entries | 2048 |
| Encoded source-review record | 256KiB |

Focused controls rederive actual protected fixture bytes/hashes and falsify
changed, added, removed and untracked sources, namespace shadow candidates,
schema/types/duplicate fields, finite limits, unsafe imports and actual symlinks.
They also check that an extension candidate changes the namespace while an
unrelated test-directory file does not. The instrument has its own negative
self-controls and is included in the normal required hook.

This record is explicitly unselected DATA. It does not review unused file
contents, standard-library/native dependencies or actual runtime behavior. It
holds no file descriptor and grants no source-origin, Node, Call, spending,
launch, completion or accounting permission. The existing selected-action
profile/program/qualification record is unchanged. Actual Rust source-file
and interpreter/private-work custody follow below. Native activation and
original channel/producer/full gates remain separate.

#### Hold source files on the original Rust startup

Both prepared Rust startup types expose `prepare_source_files()`. It claims
once on the actual original startup before its first local/SQL await. It
accepts no caller-supplied source path, manifest, descriptor or deadline.
The source record is compiled into the
Node binary, and all accepted paths are fixed flat names below the actual
repository's `scripts/` directory.

```rust
let source_files = startup.prepare_source_files().await?;
source_files.check_local().await?;
let count_data = source_files.source_count();
let same_files = startup.retained_source_files().expect("actual retained slot");
assert!(source_files.is_same_sources(&same_files));
// File custody and observations grant no worker, Call or paid permission.
```

The returned `PreparedMailboxHostSources` has private fields, no public data
constructor, Clone or serde. The startup retains its actual source slot through
caller-handle loss. That slot contains files and phase state, with no strong
Host/startup backreference. A lookup aliases only a complete retained slot;
`MailboxHostSourcesPhase::{Unclaimed, Claimed, Held}` is as-of DATA. A failed or
canceled factory keeps its claim and any stored files; a copied phase or a
second factory cannot resume or replace it. Incomplete-slot recovery remains
owned by the original channel lifecycle before terminal/known-unused proof.

Opening holds the actual repository/script directory descriptors and every
source file in the compiled snapshot. Files must be bounded, regular,
owner-controlled, read-only/noninherited descriptors on the repository volume,
without symlinks, extra hardlinks or extended ACLs. Exact complete bytes,
lengths and SHA-256 are checked against the compiled record with metadata
checks before and after reads. All reads retain the startup's first cut.
Directory enumeration uses the pinned dependency's public fd-relative API and
a fresh cursor, so repeated checks do not consume another owner's directory
position. Unsupported ACL platforms refuse; no other-platform runtime pass is
implied by the selected macOS controls.

Later local checks inspect actual held/named file identity, timestamps,
permissions, flags and the portable namespace before and after the original
SQL/state waits. They also recheck the original protected profile, policy,
runtime and first deadline. The full hold and original attempt stay the same;
no generic Node root or new reservation is allocated. This step opens no
interpreter, worker environment, channel, process, provider credential or VM.

Four native file controls check the actual compiled source set, repeated
fd-relative enumeration, same-byte replacement, changed bytes, links, modes,
flags, directory/namespace changes, cut/schema limits and symlink refusal.
Clean/cache metadata names agree while other new candidates refuse. The one
affected actual HTTP/SQLite original-host control adds concurrent source claim,
actual lookup/handle loss and cancellation of a current-check SQL wait, then
checks policy revocation and protected-profile replacement after a wait. It
preserves the first cuts and retained files. First/final source-factory wait
cancellation and broader expiry/runtime cases remain separately scheduled;
these focused passes do not establish full feature or loaded-source provenance.

#### Fixed launchers retain private bytecode lookup

The source review found and repaired a portability defect: its initial snapshot
included ignored local `__pycache__` entries, which a clean checkout would lack.
Both the required checker and actual Rust source owner now use the portable
namespace, reject untracked candidates and explicitly tolerate generated cache/
Finder metadata. No cache is adopted as a reviewed source input.

A controlled native diagnostic also establishes that `-I -B -S` can still load
old cached helper code after an equal-length source update with the same mtime.
`-B` prevents writes, and does not prevent those reads. A fresh private cache
prefix makes the same child load the current source without writing a cache.
The retained procedure is
`docs/tasks/artifacts/peer-collab/mailbox_bytecode_2026_11_10/README.md`.

The actual Rust fixture/source-fixture, guest/broker/serial/task and raw-read
launch paths now create an exclusive `python-cache-<UUID>` directory under their
own held work directory. Its mode is `0700`; the owner retains root, work and
cache descriptors, rejects symlinks, cross-volume paths, changed identity,
permissions, ACLs, inherited descriptors, nested repositories and any cache
contents. Repeated checks use fresh directory cursors. Creation never adopts an
existing cache or deletes it during child cleanup. Retained work now includes
this empty directory even when the child refuses before profile/runtime setup.

Each fixed launch supplies `-I -B -S -X pycache_prefix=<derived private path>`
before its script name. The prefix is derived from the current repository root
and the actual environment; no persisted absolute project path or caller cache
selector is accepted. `-B` keeps the exclusive lookup empty. For example, a
timestamp-valid old `scripts/__pycache__/helper.<tag>.pyc` cannot override current
`scripts/helper.py` through the ordinary adjacent cache lookup. The native
controlled old/new helper demonstrates that distinction with the installed held
interpreter. Seven identity/content/permission cases and both environment owners
are checked, alongside the original raw-read helper and original fixture/guest
launch refusal, full hold and cleanup behavior.

The new mailbox worker remains unselected; its installed interpreter and
exclusive environment bind to the actual source handle as described below.
Source-file pins and these focused loader checks do not establish full feature,
loaded-source/runtime, confinement, paid-use or accounting qualification. The
diagnostic attributes no historical worker/runtime failure.

#### Bind the original mailbox environment

After `startup.prepare_source_files().await`, the actual source handle provides
`sources.prepare_environment().await`. It accepts no program, work path, argv
or cache selector. A private slot in those same retained sources claims once
before any SQL wait. Concurrent or later preparation refuses rather than making
another environment or refreshing the original deadline.

This step holds the trusted installed `python3` selected from the host's absolute
PATH entries, with the existing read-only regular-file, ownership, permission,
size and ACL guards. The executable is a necessary read-only external toolchain
input. Project work is created exclusively under
`target/mailbox-workers/worker-<UUID>`, on the repository's volume with mode
`0700`. It contains its own retained private empty bytecode lookup. The ordinary
guest family stays under `target/guest-workers`; no directory is adopted,
renamed or deleted to switch families.

The returned `PreparedMailboxHostEnvironment` retains the original startup and
sources. Its `environment()` returns only the relative work location as DATA.
`sources.retained_environment()` aliases an actual completed retained slot after
handle loss; `local_environment_phase()` reports `Unclaimed`, `Claimed` or
`Held`. Neither phase nor relative location constructs ownership. The slot has
no Host/Startup/source backreference, and completed physical inputs are stored
before the final awaited check. A canceled current check leaves those same
inputs and the first cut held by the original startup.

`environment.check_local().await` checks the actual installed input, work/cache,
held sources, operator profile, original local policy/state and original cut on
both sides of the SQL wait. It refuses changed work permissions after a wait;
current policy revocation and protected-profile replacement still refuse. The
actual original HTTP/SQLite control covers concurrent once claim, completed
lookup, returned-handle loss and canceled current check. Physical controls cover
distinct exclusive environments, same-volume/private/cache custody and expired
cuts; the directly affected ordinary guest/cache controls still pass.

This prepares inputs only: it starts no child, channel, VM, model or provider
request, creates no generic Node root and grants no Call or spending authority.
Failed/canceled preparation never resets the claim. Synchronous constructor
failure closes only unexposed local input handles; created private directories
remain retained artifacts. First/final environment-factory cancellation and
broader composed expiry cases remain with the focused preparation owner. Actual
channel allocation follows below; child exchange, lifecycle cleanup and full
loaded-source/runtime qualification remain open.

#### Retain creator-owned mailbox channels

The actual prepared environment provides `environment.prepare_channel().await`.
It accepts no capacity, descriptor or endpoint. Its private slot claims once
before the first local/SQL check and creates the existing serial transport from
the original held call maximum. The physical pool has at most eight source
slots; that allocation never adds calls to the budget or admits a source.

The original environment retains the actual control pipes, bootstrap pair and
source pool before the final awaited check. The returned
`PreparedMailboxHostChannel` and `environment.retained_channel()` alias that
same complete allocation. `local_channel_phase()` is only `Unclaimed`,
`Claimed` or `Held` DATA; `source_capacity()` reports the actual held pool size,
not remaining calls or a dispatch allowance. No phase/capacity/descriptor
constructor, Clone or serde can create this owner. Failed or canceled
preparation keeps its spent claim and any stored resources.

`channel.check_local().await` rechecks the original profile, sources, installed
interpreter, private work/cache, local policy/state, first cut and untouched
creator descriptors around SQL waits. The creator check covers the held pipe
roles/flags, source ends, publisher copies and bootstrap descriptors before any
stdio transfer. The untouched creator check refuses a handoff, attempted
publication or canceled channel as untouched preparation. After actual fixed
builder preparation below, the channel retains that real builder's stdin and
checks its still-unpublished resources. After actual clock exchange below, it
checks the still-held published resources instead; that predicate alone proves
no receiver adoption or permission. No native lock spans the SQL wait.

The actual original HTTP/SQLite control passes concurrent claim, complete
lookup, returned-handle loss, canceled current check and changed pipe flags
after a real SQL wait. Policy revocation and profile replacement still refuse
through the channel handle. Physical controls cover capacities one/eight and an
oversized maximum, zero/expired refusal and changed inheritance flags. The
ordinary serial bootstrap control still performs its actual one/eight-slot
native exchange with two quiescent probes; this is shared-transport evidence,
not a mailbox child exchange.

Mailbox allocation starts no child and sends no bootstrap, clock, input, Ready,
Call or provider request. Fixed builder preparation, child startup and clock
exchange follow below; broader recovery remains separately owned. These allocation checks do not establish a close,
join, known-unused, accounting or full runtime/source-origin result.

#### Retain the fixed builder before stdin handoff

The actual channel provides `channel.prepare_launch().await`. Despite its name,
this method prepares a builder and starts no child. It claims once before SQL
waits, obtains only the original installed-interpreter/private-work environment
and creates a fixed Command for `scripts/harness_mailbox_worker.py`. The flags
are `-I -B -S -X pycache_prefix=<actual private cache>`, with an empty inherited
environment and fixed PATH/LANG/HOME/TMPDIR, private cwd, null stdout/stderr and
a new process group. No supplied argv, program, path or endpoint selects work.

```rust
let sources = startup.prepare_source_files().await?;
let environment = sources.prepare_environment().await?;
let channel = environment.prepare_channel().await?;
let launch = channel.prepare_launch().await?;
launch.check_local().await?; // As-of original inputs and builder, no child or paid grant.
```

The original physical channel stores this Command **before** moving its actual
creator stdin into the builder. It retains the unpublished pipes/source pool
and builder through the final awaited original check. No native lock spans a
SQL wait. The returned `PreparedMailboxHostLaunch` retains the same actual
original channel; `retained_launch()` aliases only a completed retained builder.
`local_launch_phase()` returns `Unclaimed`, `Claimed` or `Prepared` DATA. Its
claim marker has no Host/channel backreference and cannot construct custody.
Failed or canceled preparation never resets that claim.

Before builder preparation, the physical channel also retains the **same actual**
source-file and installed-environment guards. These guards carry the original
cut and have no Host, startup or task-slot backreference. They therefore keep
the terminal native inputs alive independently of outer preparation handles,
without creating an ownership cycle. A different environment or renewed cut
cannot replace them. A focused native lifetime control confirms that the last
physical owner retains both guards and releases them when it drops. This does
not establish child or background-job cleanup; those consumers remain pending.

`launch.check_local().await` rechecks actual builder resources and all original
source/profile/interpreter/work/cache/policy/state/cut gates around waits. The
actual original HTTP/SQLite control passes concurrent claim, complete lookup,
returned-handle loss, canceled current check and the existing policy/profile
refusals through the launch handle, preserving the first cut and pool.

A separate native ownership control injects a missing cwd into a private actual
builder to force an OS spawn error. No child is returned, the original builder
still owns stdin, and the actual bootstrap peer remains open until exclusive
builder cleanup, then reaches EOF. This is a controlled native ownership probe,
not a production mailbox launch or a simulated success. The ordinary one/eight
slot serial exchange still passes. No bootstrap, clock, full input, Ready, Call,
VM/query or provider request is activated by this builder preparation; actual
child/wire exchange, lifecycle recovery and full qualification remain separate.

#### Internal direct-child ownership

The physical mailbox channel now has an internal once-only fixed-child operation.
It requires its retained terminal inputs, the prepared builder and the exact
first cut. Successful OS spawn stores the actual `Child` before releasing the
builder. Failed spawn retains that builder and its stdin, together with the
first actual error. Spawn alone establishes no loaded-source or Ready result.
The original-host async startup factory is described below; ordinary worker
roots continue to leave this mailbox path unselected.

Direct cleanup closes the original channel to request EOF, then waits on the
held `Child`. It uses no PID/group signal and does not renew or require the work
cut. Interrupted waits retry; lost wait ownership remains failed and cannot be
waited again. The owner keeps native inputs through this cleanup. Exclusive Drop
uses the same EOF/wait operation, including poisoned-state recovery, and supplies
no durable completion or accounting record.

Focused native controls pass real fixed process creation, repeat refusal, cleanup
after the actual original cut expires, failed-spawn stdin/error retention and
exclusive Drop followed by a native parent `ECHILD` observation. The latter is
an observer of direct-child cleanup, never PID-based custody. No bootstrap,
clock, full input, Ready, VM/query, provider, descendant-cleanup or paid-use result
is established. Broader lifecycle recovery remains separate.

#### Start the original fixed child and retain its native jobs

`launch.start_child().await` now claims startup once, before any SQL wait. It
checks the original inputs and local gates, stores a native thread handle on
the original launch slot, and then awaits and joins that exact thread. The
thread starts only the retained fixed builder and carries the physical terminal
owner and first cut; it has no Host, startup or task-slot backreference. No native
mutex spans an await. Current native resource checks return `WouldBlock` while
another native operation owns their mutex.

```rust
let launch = channel.prepare_launch().await?;
let child = launch.start_child().await?;
child.check_local().await?; // Current direct-child custody, with no Ready or paid grant.
child.finish_child_cleanup().await?;
```

The sealed `PreparedMailboxHostChild` retains the same original launch and
complete startup slot. `launch.retained_child()` aliases only a completed
startup, including after returned-handle loss. Its current check repeats all
original gates around waits and verifies actual unwaited Child custody. The
phase values `Unclaimed`, `Claimed`, `Started`, `CleanupClaimed` and `Cleaned`
are as-of DATA. A completed startup can still be aliased after cleanup; its
current check then refuses. Phase, PID and exit data cannot construct custody.

If startup errors or its future is canceled, retain `launch` and call
`launch.finish_child_cleanup().await`. This recovers the same incomplete claim,
requests original EOF, waits on the exact Child and consumes the registered
startup, clock, input-send and cleanup jobs.
It needs no live work cut or successful current admission. A canceled cleanup
future leaves the same jobs available for another cleanup wait. Registration
and cleanup are ordered so a new start job cannot appear after cleanup has
closed registration. Final exclusive job Drop joins any remaining native thread;
it never detaches the job. Cleanup can therefore outlive the work deadline.
The first actual startup error remains retained and is returned even when
direct cleanup succeeds. Cleanup failures remain failed, with broader recovery
still owned separately. A poisoned job bookkeeping lock also remains a failure,
but the wait now continues until its actual native thread is joined before
returning that failure. The completed-cleanup marker requires actual joined
state for every registered job. A paused-thread/poison control reproduces the
earlier premature return and passes after this repair.

The actual HTTP/SQLite/native control passes concurrent startup, complete lookup,
handle loss, canceled current checks and post-wait policy/profile refusal through
the child handle. A separate actual original is canceled after real spawn while
its native startup thread is paused. Cleanup reaps that child before the paused
thread returns, survives cancellation of its own future, then joins both original
threads after release. Full hold and first cut remain unchanged. These are focused
ownership checks. Clock exchange follows below; full input/Ready, Call/credential/producer,
final-root-drop faults and full runtime qualification remain separately owned.

#### Receive the original mailbox clock after native transfer

`child.receive_startup_clock().await` claims once before SQL waits, publishes
only the original control/source descriptors and reads the exact
`RB-MAILBOX-CLOCK-1` preface, including its newline. It accepts no supplied bytes,
socket, timestamp or replacement deadline. A retained native job performs that
I/O under the first cut; original policy/state/profile/source/environment gates
run before and after it. The first actual control read retires redundant parent
publisher copies. Successful local publication by itself proves no receiver
adoption or clock receipt.

The shared serial publisher requires an operation cut at most five seconds
away. Bootstrap publication and clock read therefore share one subcut capped
by both that bound and the original startup cut. A valid 25-second startup
profile keeps its original overall cut; this I/O bound neither replaces nor
renews it. Native and original-host controls cover that longer valid profile.

```rust
let child = launch.start_child().await?;
let clock = child.receive_startup_clock().await?;
clock.check_local().await?;
clock.finish_child_cleanup().await?;
```

The sealed `PreparedMailboxHostClock` retains that actual original child and
completed clock slot. `child.retained_clock()` aliases only a complete receipt,
including after handle loss. `local_clock_phase()` reports `Unclaimed`, `Claimed`
or `Observed` DATA. Its current check verifies actual published resources and
all original gates again; none of those phase values can construct a receipt.
Cancellation keeps the claim, partial transfer and native job on the same
original. Existing same-launch/child cleanup includes that job before reporting
completed direct cleanup. No source/stdio/I/O claim is reset.

The fixed child captures its local origin before sending this preface. A later
actual sender must derive remaining whole milliseconds **after** receiving it,
from the Node's earlier original cut. The child's origin precedes that remaining
time calculation, so applying that remaining duration cannot extend the Node
cut. Existing pure frame/codec methods remain DATA only. The actual sender
and Ready receiver follow below.

Focused native checks pass actual one/eight-slot import and exact clock, repeat/
expired-check/changed-flag refusal, and a deliberately wrong preface injected
through the creator's real still-held writer. That injection is a negative
control; it never supplies a fabricated positive. The same children reach direct
EOF/wait cleanup. The actual original HTTP/SQLite control passes concurrent
clock claims, complete aliases, handle loss, canceled current checks and post-wait
policy/profile refusal through the clock handle. Dedicated clock I/O-cancellation
faults and broader verification remain pending. No full input, Ready, Call, VM,
provider, paid-use or full loaded-source qualification follows from this clock.

#### Send the original preparation and full input once

`clock.send_startup_input().await` claims once before any wait. It derives the
preparation frame from the held fixture or system profile after the actual clock
receipt. It encodes the complete retained original run and stores those
immutable frames before the final current check and native job await.
It accepts no supplied input, endpoint, path or deadline.
Each frame's actual prefix/length, the frame count and total stream size are
bounded. The frames retain their same actual physical owner and first cut,
without a Host or task-slot backreference.

```rust
let clock = child.receive_startup_clock().await?;
let sent = clock.send_startup_input().await?;
sent.check_local().await?;
sent.finish_child_cleanup().await?;
```

One native job writes the preparation and every full-input record under a
single I/O subcut of at most five seconds, capped by the original startup cut.
The remaining lifetime is never recalculated per chunk. After actual clock
transfer, I/O borrows the same channel through `Arc`; it holds no child-state
mutex while writing. No descriptors are duplicated. Cleanup can stop the
original writer while retaining the actual reader, pool and terminal file guards.
Mutable creator handoff/publication requires exclusive ownership before sharing.

The sealed `PreparedMailboxHostInput` retains that original clock and completed
write slot. `clock.retained_input()` aliases only a complete write; the phase
values `Unclaimed`, `Claimed` and `Sent` remain DATA. `Sent` records the native
write and current post-checks. Reader acceptance, file preparation and Ready
still require their own actual receipts. A child may already have exited while
its original unwaited custody remains held. The current check supplies no
liveness or spending promise.

Error or cancellation retains the input claim, any prepared frames, native job
and partial actual write. The same launch/child/clock/input cleanup consumes the
registered send job before reporting completed direct cleanup; no send is
replayed and no accounting credit follows from stop or exit. Registration and
final completion use the original cleanup gate, with no native mutex across an
await. Source/profile/policy/state/environment and first-cut gates repeat around
waits and after I/O.

Focused original HTTP/SQLite/native controls pass actual writes, concurrent
claim, complete aliases, handle loss, canceled current checks and post-wait
policy/profile refusal. A different actual original is canceled after its real
write while the native send thread is paused. Cleanup reaps the child before
that thread returns, survives its own future's cancellation, then joins every
original job. Full hold and first cut stay unchanged. The fixture's runtime and
provider names are private missing paths, so these checks establish write
custody without claiming Ready. Existing native child/clock/FD and shared serial
writer-borrow cancellation controls pass. Full-size/backpressure/partial-write
faults and broader qualification remain separately owned. This sender alone
does not establish Ready; the actual receiver follows below. Call, VM, provider
and paid-use activation remain pending.

#### Receive actual file-preparation Ready once

`sent.receive_ready().await` claims the original receive before any wait. A
retained native job reads one length-prefixed payload from the same actual
published channel, bounded to 1–4,096 bytes under the unchanged startup cut.
It retains the complete raw payload on the physical owner before post-checks.
The original startup's closed protocol/scope decoder then parses those bytes;
the parsed DATA stays in that original receive slot before further current
checks. No public constructor accepts copied bytes, a phase, an endpoint or a
replacement cut as evidence of original receipt.

```rust
let sent = clock.send_startup_input().await?;
let ready = sent.receive_ready().await?;
ready.check_local().await?;
let scope_label = ready.data().scope_id(); // already received DATA
ready.finish_child_cleanup().await?;
```

The sealed `PreparedMailboxHostReady` holds the original input and completed
receipt. `sent.retained_ready()` aliases only a complete receipt, including
after handle loss. `local_ready_phase()` reports `Unclaimed`, `Claimed` or
`Received` DATA. Current checks repeat original source, profile, policy, state,
environment and first-cut checks. Receipt grants no continuing child liveness,
Call, VM/query, credential, provider, spending, completion or accounting right.

Failure or cancellation keeps the once claim, any actual bounded receipt and
native job. No second read or incomplete alias is available. The same original
cleanup consumes the registered Ready read along with startup/clock/send jobs
and actual direct child wait; registration and completion share its closing
gate. Reader/pool/file owners remain held while I/O borrows them.

Focused original controls pass missing-profile EOF refusal and, with explicitly
selected real pinned publisher assets/mailbox artifacts, actual unmodified
worker file preparation and provider-profile refusal. The native positive checks
the exact original input and owner-file digest/scope/work readbacks, concurrent
claim, complete aliases, canceled current SQL check, policy revocation, unchanged
full hold/first cut, EOF and direct exit0. The refusal retains actual EOF through
joined cleanup/direct exit1 and leaves no runtime work. These use fresh private
runtime/provider/work files and a synthetic certificate, with an installed
read-only QEMU handle; no credential is opened, QEMU queried or VM/provider
started. They qualify controlled file preparation, not TLS or runtime execution.
The system test reaches the same Ready owner through the original system
startup, clock and input pipe. It checks the original input bytes and cutoff,
duplicate refusal, retained aliases and worker exit 0 with joined cleanup.
System Ready preparation ends before Execute and needs no fixture CA or key.
Normal Worker and CLI selection remain pending.

```rust
let startup = intent.prepare_local_system_startup(profile_path).await?;
let operator = startup.prepare_operator_sources().await?;
let files = startup.prepare_source_files().await?;
let environment = files.prepare_environment().await?;
let channel = environment.prepare_channel().await?;
let launch = channel.prepare_launch().await?;
let child = launch.start_child().await?;
let clock = child.receive_startup_clock().await?;
let sent = clock.send_startup_input().await?;
let ready = sent.receive_ready().await?;
assert_eq!(ready.monotonic_deadline(), operator.monotonic_deadline());
startup.attachment().finish_local_startup_cleanup().await?;
```

To select that protected-input control, set repository-relative input paths and
use the canonical project environment (one build worker/test thread):

```bash
REASONBRAID_NATIVE_MAILBOX_ARTIFACTS=target/harness-gateway-probes/guest-composite/f7fa13e6ec564b42b6b6b700e6268427 \
REASONBRAID_NATIVE_GUEST_ASSETS=target/harness-gateway-probes/assets \
python3 -B scripts/project_env.py cargo test --locked -j 1 -p reasonbraid-node --lib \
  original_system_mailbox_ready_preserves_input_and_joins_without_execute \
  -- --ignored --nocapture --test-threads=1
```

The inputs must already exist and pass their real pins; this control neither
downloads them nor reclassifies an earlier receipt. Its startup profile uses the
valid original 25-second lifetime. Native sparse-disk verification requires RAM
admission. Malformed/partial/canceled-read faults remain separately owned before
composed or full qualification. Incomplete-original cleanup follows below.

#### Publish execution permission from the original Node

Ready proves file preparation. The same actual Node can separately call
`publish_mailbox_execution(&ready, &operator).await` with the operator-source
holder retained by that startup. An independently created Node with identical
visible IDs and credentials refuses before claiming this operation.

```rust
let operator = startup.retained_operator_sources().expect("original holder");
let publication = node.publish_mailbox_execution(&ready, &operator).await?;
publication.check_local().await?; // local/source/pair observation only
let same = ready.retained_execution_publication().expect("complete alias");
assert!(same.is_same_execution_publication(&publication));
publication.finish_child_cleanup().await?;
```

The original Ready retains one claim before any wait. Publication makes a fresh
central `CheckStart` exchange after the local start marker, then repeats current
local policy, state, budget, source and first-cut checks after waits. A private
fence retains the actual captured channel/token/epoch pair through subsequent
waits; unchanged public context labels cannot replace it. This creates no new
reservation or lifetime. `check_local()` does not renew the central check.

Both protected startup families retain their actual held profile in the same
native Execute job. The system path type-checks. Its pinned VM/SDK first-Call
test remains pending because the guarded linked job could not start with the
available host memory. The ready-stage system test above covers the path through
native Ready.

Before native I/O, the retained slot owns its exact frame and joined write job.
The native closure retains terminal channel/file/pair resources, never a Node,
Host, startup or slot backreference. The bounded protocol5 frame contains only
`kind: guest_mailbox_execute`, the actual `scope_id` and SHA-256 of the whole
original input, plus `protocol: 5`; it has a four-byte big-endian length prefix
and at most 4,096 payload bytes. The separate Python decoder rejects unknown
fields, duplicate fields and unbounded labels. These fields authenticate no
sender and cannot construct an original owner.

`local_execution_phase()` reports `Unclaimed`, `Claimed` or `Published` DATA.
Only completed publication has an alias. Failure or cancellation preserves the
claim, any received `execution_server_check_data()` and registered resources;
retrying cannot send a second frame. Original cleanup joins the write job along
with existing readers and direct child wait, including when the factory returned
no complete handle. No phase or successful write proves worker acceptance,
VM startup, a Call, source/provider permission, usage or accounting credit.

Focused native controls pass actual publication, foreign-Node refusal, concurrent
claim, alias recovery, changed same-epoch token, canceled SQL check, post-server
policy revocation and canceled initial SQL wait with full hold/cut unchanged.
Use the explicit assets and canonical command above with test filter
`original_mailbox_execution_publication_requires_current_original_and_joins`.
That earlier native pass used the then EOF-only worker: published bytes caused
direct exit1; refusal/cancellation sent none and closed with exit0. The current
fixed main receives Execute and may query/start its VM before original cleanup
stops it. Current native revalidation now passes the same selected Rust control:
all three actual original Node/HTTP/SQLite/fixed-child cases: publication,
revocation after the central check, and cancellation during the local SQL wait.
Native jobs and direct waits are consumed.
Foreign original/concurrent once claim, alias recovery, fresh central check,
same-epoch pair fence, current SQL/policy gates, original cut and full hold remain
checked. Published Execute ends with joined stop/exit1; no-publication refusal
and cancellation end with exit0. The ignored label now states enduring explicit
asset/RAM prerequisites rather than mutable progress status.

Actual protected publisher/firmware-v2 pins and public QEMU11.1.1 are checked
before the job. Cargo uses one build worker and one test thread, with fresh measured headroom and
the existing native rising-above90 trend guard. Admission checks actual space
for the conservative job peak plus reserve. The final native run passes one
selected test with297
filtered. Its sampled observations and explicit limits are recorded under
`PEER-COLLAB.4.4.6.4.3.4.2.1`; these are not a peak-memory or benchmark claim.
The control does not inspect whether a VM entered before stop or supply a
successful VM/SDK first Call. The separate unchanged-main pinned VM/SDK diagnostic
below now passes under `PEER-COLLAB.4.4.6.4.3.4.2.2.1`; native parent stop also
passes as described below. Private-response refusal also passes;
two current-request file refusal controls also pass as described below,
with original source-use/grant and composed/terminal
qualification still separately owned. Python diagnostic-main evidence remains
distinct from this original Rust publication/cleanup result.

#### Receive the original Call and retain its private request

After execution publication, the same original Ready can receive the next
protocol5 Call from its fixed child. This is a physical bounded read, rather
than a constructor from copied Call labels:

```rust
let received = ready.receive_call().await?;
let first_call_cut = received.monotonic_deadline();
let request = received.prepare_request_sources(&operator).await?;
request.check_local().await?;
assert_eq!(request.monotonic_deadline(), first_call_cut);
let alias = received.retained_request_sources().expect("complete original request");
assert!(alias.is_same_request_sources(&request));
// Retain the original host and all descendants through actual native cleanup.
host.finish_local_startup_cleanup().await?;
```

The first complete Call header fixes its deadline before payload reads and SQL
waits: the held profile's call lifetime, capped by the original startup cut.
The original receipt checks scope, sequence, whole-input digest and finite
request/output limits. A failed receive keeps its claimed slot and grants no
retry or complete alias. Slots remain bounded by the original held call count
and the eight-slot transport ceiling.

Request preparation claims once and borrows only that startup's original
operator holder. It derives the attempts directory, work name, request extent,
digest, model, output cap and full expected input from the actual retained
owners. It opens and retains the private request through the existing checked
namespace/file interface. Caller-supplied bytes, paths, descriptors or deadlines
cannot create this owner. Complete aliases keep the same slot after handle loss;
an alias does not preserve current permission after policy revocation or expiry.

The explicit native control now covers this original Rust Node path with the
actual fixed main, pinned firmware and SDK, a full65,536-byte mailbox body,
controlled central HTTP replies and real SQLite. It independently compares the
produced request's final user text with the complete original envelope. It also
covers concurrent request claims, receive capacity, complete aliases, policy
revoke/restore, cancellation during a current SQL check, and SQL held across the
first Call cut. The resumed physical check can return a source I/O timeout;
a fresh original check returns `Expired`. Both refuse without renewing time or
releasing the full hold. All native jobs and direct child waits are consumed.

The pinned synthetic SDK asks for2,048 output tokens. An original hold of10
therefore refuses the actual Call and retains its incomplete claim. The positive
case starts with an explicit finite2,048-token hold; the control does not change
product limits or enlarge a refused hold. This measurement uses the maximum
body, not the separate413,136-byte maximum-envelope diagnostic fixture.

Use the same explicit asset environment and Cargo command above with test filter
`original_mailbox_received_call_retains_current_request_and_first_cut`. Native
fixtures are deliberately retained for independent input/request/journal reads.
Fresh RAM admission and single-worker execution remain required. Exact results
and original failed-fixture diagnoses live under
`PEER-COLLAB.4.4.6.4.3.4.3.1`.

This received protocol Call and request custody are distinct from a local
budget-call binding. No credential is read and no source producer, protected
response, answer or terminal reception is qualified here. Original budget/input/
credential binding, fresh per-call grants and source agreement/composition remain
owned by the following leaves; source usage, accounting, real issuer/provider,
public selection and full verification remain separate.

#### Clean up an incomplete original startup

`host.finish_local_startup_cleanup().await` reaches that original host's
retained startup slots directly. It works when a factory failed or was canceled
before returning a complete source, environment, channel, launch or child
handle. It never constructs a complete alias or uses phase/row/Ready DATA as
replacement custody. An unclaimed startup refuses with `StartupIncomplete`;
the method does not create one merely to clean it up.

```rust
let host = intent.attachment();
// Keep this original attachment even if a later preparation future is canceled.
let cleanup_result = host.finish_local_startup_cleanup().await;
let drain_observation = host.local_startup_cleanup_phase();
```

Cleanup closes startup registration before observing its descendants.
Registration, synchronous file/environment/channel/builder construction, and
their final complete marks share that gate. A factory awaiting SQL when close
wins cannot later open or publish resources: it returns `StartupClosed`.
No gate spans an await. Existing child registration and native-job cleanup share
the child's gate, so actual startup, clock, input and Ready jobs are consumed
without opening a second factory. Cleanup does not require current admission,
unchanged source names or an unexpired work cut.

`MailboxHostStartupCleanupPhase` reports `Unclaimed`, `Closing` or `Joined`.
`Joined` records actual registered native jobs and direct child cleanup, or the
absence of those consumers after registration closed. Source/profile/environment
file guards can still remain on the retained original until owner drop. An
earlier native failure can be returned even when cleanup has reached `Joined`;
neither that phase nor an exit code proves successful preparation, known-unused
work, released holds or accounting credit. Complete aliases remain as-of DATA
and their current checks refuse after close. Cancellation of cleanup retains
the closing state and jobs; retry this method on the same original attachment.

Focused original controls cover a canceled initial profile factory, a source
factory closed during its actual initial SQL wait before any file opens, cleanup
after a changed source-name refusal, and a canceled actual native start whose
attachment-only cleanup survives cancellation and consumes the paused thread.
The native no-child failure control preserves its first actual spawn cause and
original stdin through cleanup. It checks that the original stdin remains open
while the failed builder holds it, then observes actual EOF within a bounded
cleanup interval. A peer that stays open or sends data fails the control.
Other factory/final-SQL/expiry and malformed/
partial/canceled-read faults retain the composed verification owner; no full
runtime or production qualification follows.

### Retain an original call before its data write

#### Hold the selected private operator files

`startup.prepare_operator_sources().await` claims one retained operator-source
slot before any wait. It opens only the runtime and provider files selected by
that original startup, with a 4,096-byte ceiling for each. The sealed
`PreparedMailboxHostOperatorSources` holds those actual files and the original
startup. It accepts no replacement settings, profile paths or deadline.

```rust
let operator = startup.prepare_operator_sources().await?;
operator.check_local().await?;
let (credential_name, version_label) = operator.credential_reference();
// These are immutable references. No credential file has been opened.
```

The shared protected reader adds an explicit private-file/private-final-parent
option for this path. It retains read-only files under the repository root,
rejects links, special files, unsafe ownership/modes/ACLs and volume crossings,
and checks exact bytes plus held/named identity again. Both the file and its
final parent must have no group/other permissions. Protected ancestor checks
remain; the existing ordinary protected-reader mode is unchanged. A private
holder also refuses if only its final parent's privacy changes after opening.

Closed runtime data requires the fixed runtime-profile identifier and separate
canonical asset and attempt references. Provider data requires the same
identifier, TLS 1.3 with system trust, a bounded versioned credential
reference outside provider attempts, and configuration outside those attempts.
The runtime, provider, credential and TLS records all use named JSON fields.

The fixture startup requires the fixed synthetic endpoint and model. A startup
from `prepare_local_system_startup()` uses the same `prepare_operator_sources()`
method and accepts an operator-selected model of up to 128 characters and a
canonical HTTPS `/v1/responses` endpoint. For example,
`https://api.example.com:443/v1/responses` and `model-1:/revision` meet the
input rules. The endpoint must name a lowercase DNS host and use the default
HTTPS port or explicit port 443. System startup rejects the reserved fixture
hostname `provider.example.invalid` in both port forms before opening the
referenced provider credential or handing configuration to a worker.

These checks do not establish asset pins, named attempt
directory identity, TLS, a credential lease or provider-use permission.
`runtime_attempts()`, `provider_attempts()` and `credential_reference()` return
DATA references only. This API opens none of their named directories/files and
does not read assets, a certificate or a credential.

`retained_operator_sources()` aliases only a completed actual slot, including
after returned-handle loss. `local_operator_sources_phase()` reports `Unclaimed`,
`Claimed` or `Held` DATA. Original source/profile/policy/state/cut checks repeat
around waits. Registration, synchronous opening and the final complete mark
share startup's closing gate; cancellation retains the original claim and any
stored guards. There is no strong Host backreference from the retained slot.
Startup cleanup joins consumers; these file guards remain until their owning
original is dropped. File custody alone cannot release holds or authorize work.

Six focused file controls pass, covering the fixture and system settings,
same-byte replacement, privacy, type, extent and closed-schema refusals.
The Node library type-check passes. An actual fixture startup passes concurrent claims,
complete aliases/handle loss and canceled current SQL checking before the
existing real pinned file-preparation Ready/cancellation/direct-cleanup control.
Actual held request/work namespace, credential and original budget-call binding
remain separate implementation steps; other factory/current/fault and full
source qualification retain their owners.

#### Compare supplied Call labels with the original

`startup.parse_call_offer(expected_sequence, payload).await` checks bounded
protocol-5 `guest_mailbox_call` DATA against the retained original scope and the
SHA-256 of its complete encoded mailbox input. It repeats original current
checks around validation, preserving the first cut. Repeated parses claim no
native receive or Call slot. `MailboxStartupCallData` contains labels only.

| Field | Accepted DATA |
| --- | --- |
| `protocol`, `kind` | Exactly `5`, `guest_mailbox_call`; older task/serial families refuse. |
| `scope_id` | The original startup scope. |
| `sequence` | The expected ordinal, from 1 through the original held calls, capped at the physical ceiling of 8. |
| `work` | Canonical repository-relative path: at most 1,024 bytes, 16 components, 255 bytes per component. No file is opened. |
| `request_bytes` | From 1 through 2,097,152; actual held file extent remains a later check. |
| `output_tokens` | From 1 through the original held output-token maximum, capped at 2,048. This is not a new allocation. |
| `request_sha256` | Exactly 64 lowercase hexadecimal characters; no request bytes are read or authenticated here. |
| `input_sha256` | The complete original mailbox envelope's SHA-256, including metadata and body. |

The JSON payload is 1–4,096 bytes, excluding its four-byte length prefix.
Unknown/missing/duplicate fields, invalid types, nonfinite numbers, unsafe paths,
foreign scope, changed input digest or enlarged caps refuse. A matching work
name or digest establishes no actual source/file/credential custody.

```rust
let labels = startup.parse_call_offer(1, &bounded_payload).await?;
let request_length_label = labels.request_bytes(); // DATA, not a held file
```

The independent Python `harness_mailbox_call_wire.parse_call` and `call_frame`
use the same closed field family and fixed physical caps. The encoder checks
field bounds before allocating encoded JSON; it returns bytes without sending
them. Its generic DATA checks do not know the Node's current scope or smaller
held maxima. Focused original Rust → Python → Rust controls check that agreement,
original comparisons and canceled current SQL checks, alongside Python bounds/
duplicate/type/path/pre-encoding refusal controls.

The fixed worker still prepares files and waits for EOF. Its reviewed83-file
closure includes this Call codec, the execution-publication codec and the physical
mailbox request validator through the credential module's closed optional branch. That main does not use
them to receive or publish a Call. Successful actual Call/consumer/VM/grant and
usage-accounting qualification remain separate work; these DATA controls do not
establish them.

#### Receive from the original channel

The actual receiver is `ready.receive_call().await`. It accepts no supplied
payload, path, ordinal or cut. Before any wait it retains the next read slot on
that actual Ready owner, bounded by original held calls and the physical ceiling
of eight. A previous incomplete claim cannot be retried or skipped. The native
job carries only the original physical channel, ordinal, startup cut and actual
held profile call lifetime; no Host or slot backreference travels to its thread.
After its first complete four-byte header, native receive captures a monotonic
call cut from that profile lifetime, capped by startup. Payload I/O and all
subsequent source/decode/SQL checks use that same cut. Waiting cannot renew it.

The receiver reads one bounded prefixed payload from the same actual published
channel. Complete raw bytes remain on the physical owner before post-checks;
the original receipt cut is retained before post-native SQL waits, and the
closed decoder stores parsed DATA on that read slot before further waits.
`monotonic_deadline()` on a complete received Call exposes its retained call cut.
Only completed native read/decode/current checks can return the sealed
`PreparedMailboxHostReceivedCall`. Its `data()` exposes labels, not a held
request, credential, local allocation or provider grant.

```rust
let received = ready.receive_call().await?;
received.check_local().await?;
let request_label = received.data().request_sha256(); // no file is opened
received.finish_child_cleanup().await?;
```

`ready.retained_received_call(sequence)` aliases only a complete actual slot;
`local_call_receive_phase(sequence)` reports `Unclaimed`, `Claimed` or
`Received` DATA. Losing a returned handle does not reconstruct custody from
those observations. Later reads require the previous complete receipt, with no
parallel readers on the serial channel. No first cut or read claim resets after
failure/cancellation. All registered read jobs join through the existing child
cleanup gate. Poisoned bookkeeping is recovered only to consume original jobs
and still returns an error; it cannot grant current access.

Focused native evidence covers pending-read cancellation and cleanup after real
pinned file-preparation Ready. The fixed worker emits no Call. Aborting the
factory retains the claim/job, refuses another reader and supplies no complete
alias. Attachment-only cleanup stops original transport I/O, sends original EOF,
consumes every native job and direct child wait, and preserves the actual
`InvalidData` cancellation refusal on repeat. The shared transport sets its
closed flag before closing the writer, so this explicit cancellation refusal is
distinct from a naturally observed EOF. Full hold and first cut stay unchanged.
The first new control incorrectly expected EOF; its retained diagnostic proved
`Joined` and the exact transport cause before the assertion was corrected.

Successful native Call receipts, complete aliases/current checks, later ordinals,
Call-bank poison and malformed/partial/expiry faults remain unqualified until
their owned producer/composed controls run. The above code is the receiver
interface, not evidence of a successful actual Rust/Node Call. The fixed Python
main now produces its first Call in diagnostic-child controls; original pinned
VM/SDK/Node producer-backed qualification remains pending.
Held request/provider/credential association and actual source/paid-use admission
remain separate work.

#### Hold a request under the selected provider namespace

The implemented factory is
`received.prepare_request_sources(&operator).await`. It requires an actual
received Call and the operator-file holder from that same original startup;
another original refuses before the claim/open. The caller supplies no work
name, request bytes, descriptor, model, limit or replacement cut.

```rust
let request = received.prepare_request_sources(&operator).await?;
request.check_local().await?;
let held_extent = request.request_bytes(); // actual held bytes, not usage
request.finish_child_cleanup().await?;
```

The physical holder opens the protected provider attempts directory, the private
work directory beneath it, and only its fixed `request.json`. Paths must remain
canonical, under that selected namespace, on the repository volume, with safe
ownership/modes/ACLs and no symlink or nested-repository traversal. Repeated
checks compare the actual root/attempts/work directory identities and the exact
held/named request file. Matching bytes in replacement directories/files cannot
replace those guards. No work is created or adopted as a new execution owner.

The read-only request must have the exact declared extent and SHA-256, from 1
through 2 MiB. Its final user text must match the **whole original mailbox
envelope**, including metadata, unchanged. Duplicate JSON keys or a changed
envelope refuse even if the new file's own digest is internally consistent.
The request model must agree with the held operator settings and its output
limit with the received declaration. These are file/label association checks;
full provider schema, actual source/credential and budget-call admission remain
separate gates.

Physical request-file mechanics are shared with the existing task wrapper;
each wrapper still compares its own independent run type. The diagnostic family
tag labels file errors only and selects no task/mailbox runtime or Node root.
Existing task identity diagnostics remain compatible.

`PreparedMailboxHostRequestSources` is sealed and retains the actual received
Call and same operator/file guards. `retained_request_sources()` aliases only a
complete slot; `local_request_sources_phase()` returns `Unclaimed`, `Claimed` or
`Held` DATA. Claim/open/final marks are ordered with startup and child close,
with no mutex across an await. Stored guards survive cancellation and repeated
current/source checks. The slot has no strong Host backreference. This API reads
no key/certificate/asset, starts no provider/worker, creates no reservation and
supplies no known-unused, completion or accounting proof.

Five focused native **physical file** controls pass namespace/input/model/output/
digest/extent binding, file and directory replacement, unsafe paths/types/modes,
whole-envelope metadata change/duplicates and the exact 2 MiB boundary. Four
existing task-file controls pass against the shared reader. The original-Call
factory compiles with those controls, but its successful original Rust/Node
Call receipt remains unqualified by Python diagnostic-main controls. Its positive/foreign/current/canceled
factory/alias checks remain explicitly unqualified under the producer/composed
owners; these file fixtures construct no original Call owner.

#### Associate the request, original budget and transport trust

The source-input factory accepts the original budget binding described below:

```rust
let binding = call_intent.prepare_source_binding().await?;
let inputs = request.prepare_source_inputs(&binding).await?;
inputs.check_local().await?;
let call_cut = inputs.monotonic_deadline();
let certificate_extent = inputs.certificate_bytes(); // Zero for system trust.
inputs.finish_child_cleanup().await?;
```

The caller supplies no path, byte buffer, limit, receipt, clock or second
reservation. A foreign budget original refuses before either claim. Actual
request and budget association markers are once-only, so a budget binding cannot
serve two native Calls. Failed/canceled preparation leaves those claims and the
whole maximum retained; it supplies no complete alias or retry/refund authority.
The request's exact extent and received output declaration must fit that actual
call's held maximum. The effective cut is the minimum of the native receipt cut
and original budget call cut, with no fresh lifetime at this factory.

`PreparedMailboxHostSourceInputs` retains the actual request and operator
guards, the terminal budget Call and source slot, and its transport choice.
Fixture input custody holds the selected private certificate. System input
custody can prepare the same original native source endpoint with no CA file.
Fixture credential acquisition requires its held CA. System credential
acquisition requires the original completed certificate-free input selection.
Each checks that family before it claims work or opens a key.
Retained slots have no strong Host backreference. Complete-only
`request.retained_source_inputs()` and `local_source_inputs_phase()` expose
aliases or `Unclaimed`/`Claimed`/`Held` observations; current checks remain required.
Request/operator/native source guards are rechecked after budget SQL waits, and
the immutable cut after every awaited group. Registration, synchronous open and
final held marking share startup/child close gates, with no mutex across waits.

For an original system Call, the held credential and original endpoint are
prerequisites for retaining the protected input files.

```rust
let endpoint = inputs.prepare_source_endpoint().await?;
let credential = inputs.prepare_system_credential_inputs().await?;
credential.prepare_system_input_files().await?;
credential.check_system_input_files().await?;
assert_eq!(credential.monotonic_deadline(), endpoint.monotonic_deadline());
```

The system credential slot retains the work directory, request, provider profile,
profile directory, credential directory, attempts directory and repository root.
Fixture custody also binds its selected CA to the same request. The system check
revalidates the original file identities, credential, endpoint and cutoff around
the admission waits. After retaining those files, the caller can start the fixed
system source and send its preparation frame on the same endpoint.

```rust
credential.prepare_consumer_sources().await?;
credential.prepare_consumer_environment().await?;
let source = credential.prepare_system_consumer().await?;
source.receive_clock().await?;
source.send_preparation().await?;
source.receive_ready().await?;
source.check_ready().await?;
```

The system frame uses the original protected provider profile and complete Call
labels. The native writer and Ready reader use the same seven system files,
endpoint and cutoff. The one Ready read checks the complete original Call
labels. Fixture Ready keeps its original eight-file and certificate checks.

Publish source dispatch through the original Node after source Ready.

```rust
node.publish_mailbox_source_dispatch(&source).await?;
```

The Node takes the same once-only dispatch claim for either trust profile.
It obtains a fresh `CheckStart` decision with the original lease pair, then
rechecks the original Ready, Call, physical files and cutoff before writing
Dispatch. A refusal retains the first cause and prevents reissuing the claim.
Completion, reply delivery and accounting require their separate checks.

The fixture certificate comes only from the actual held operator profile. A configured
key or provider-attempts collision refuses before any certificate open. Its
private protected file and final parent, exact held/named identity/bytes, regular
single-link type, owner/mode/ACL, repository volume and no nested-repository
boundary are checked. The bounded read accepts at most 4,096 bytes and recognizes
only the PEM header. It establishes no X.509 chain, TLS or transport trust.
Child cleanup consumes the original native jobs/direct wait; file guards remain
retained until their actual owners drop. `Joined` supplies no dropped-FD,
known-unused, completion or accounting proof.

Both families apply the full
closed text/local-function provider body gate to the actual held request. It
requires the selected model and received output declaration, `stream: true` and
`store: false`. It accepts bounded text messages/history, reasoning, client
metadata and the seven existing local function names (`exec_command`,
`write_stdin`, `request_user_input`, `view_image`, `get_goal`, `create_goal`,
`update_goal`) with a bounded closed schema subset. Function names and historical
arguments remain DATA; this validation executes no function.

Unknown fields, provider retrieval input kinds, remote/unknown tools, stored or
schema references, duplicate keys/function names, nonfinite numbers and wrong
scalar types refuse. Structural bounds are depth 32, 16,384 nodes and 1,024 items;
ordinary text is at most 65,536 UTF-8 bytes, with narrower identifier/metadata
limits and bounded content parts/tools/schema collections. Only the actual last
user text matching the **entire original mailbox envelope** can exceed the
ordinary text bound, within the overall 2 MiB request ceiling. Other history,
instructions, annotations and schemas retain their original limits. Literal URL
text is permitted as text and starts no fetch.

The actual request file guards are checked before and after validation. An
immutable canonical representation is retained once on the same source-input
slot before certificate I/O and final current waits. This shadow is for later
decoded secret-reflection checks: the actual original raw request FD, digest and
extent remain authoritative, and the original final-user text is not projected
or altered. A matching shadow constructs no new source owner.

Four focused DATA controls pass complete schema/type/reference/duplicate
refusals, exact size/text/item bounds, the sole wider original value and
independent current Python mailbox-validator agreement. A real private
request-file control passes the new gate and replacement refusal: a request
that matches the original input/model/output can still fail the full provider
schema. Those checks type-compile the original factory, without creating a
received Call owner from DATA.

Four physical certificate controls and the actual original terminal budget
binding/maxima/once/current/expiry control pass. Real pinned Ready/pending Call
cancellation and joined cleanup also pass. The original received source-input
factory now passes a native control through the actual Node, fixed main, pinned
VM and SDK with a full65,536-byte mailbox body. It accepts the actual request,
original budget binding and selected private certificate after full typed
provider validation. An independently received original on another actual Node
has the same visible command but its own budget owner; supplying that binding
refuses before claiming the request slot.

The first system native run preserved 394,410 original input bytes in the
protected-model request and reached original budget and endpoint custody. It
observed zero certificate bytes and refusal of the fixture credential factory
before its claim. A subsequent repeated fixture policy check reached the
original cutoff. The focused system test now ends after the system-specific
assertions. The corrected native system and fixture runs remain pending guarded
host headroom. The current Node library type-check passes.

The native positive covers concurrent once claims, complete aliases after handle
loss, policy revoke/restore, a canceled current SQLite check and a check held
past the first effective cut. The resumed physical check returns `TimedOut` and
a fresh input check returns `Expired`; neither renews the native or budget cut.
A separate actual factory canceled during its initial SQLite wait retains its
claim, no complete alias and no retry. Both original journals retain their full
holds and one per-call maximum/dispatch intent, with no new root or report.
Rows remain historical DATA rather than original custody or usage proof.

Use the same explicit asset environment and canonical Cargo command above with
filter `original_mailbox_source_inputs_bind_original_budget_and_keep_canceled_claims`.
It uses controlled central HTTP replies and actual SQLite, consumes native jobs
and direct waits, and retains fixtures for independent input/request/journal
readback. The certificate fixture is a checked private PEM-header file, not an
X.509/TLS qualification. Exact evidence and sampled RAM admission are recorded
under `PEER-COLLAB.4.4.6.4.3.4.3.2.1`. Original credential/consumer preparation,
source handoff/grant and terminal/full qualification remain separate.
These tests create no receipt owner from copied DATA.
**This source-input factory reads no key**
and grants no source use, provider dispatch or paid permission. The separate
credential factory below performs private key preparation.

#### Compare received mailbox source leases with opened files

The separate `harness_mailbox_input_match.match_inputs` function compares an
actual received eight-FD capsule with exact protected mailbox inputs:

```python
from harness_mailbox_input_match import match_inputs

match_inputs(capsule, profile=profile, work=call_work, body=raw_request_file,
             certificate=certificate_file, request=validated_mailbox_request,
             call=mailbox_call_data)
# None means this comparison passed; it grants no source or credential use.
```

It accepts only the exact `OpenedInputCapsule`, protected profile/directory/
held-file classes, `MailboxValidatedRequest` and protocol5 `MailboxCallData`.
The old generic request/offer matcher retains its original family and limits.
Mailbox Call data is validated even when directly constructed, and must equal
the request's captured bounded labels, including full original input SHA. Raw
request spelling and extent remain exact; no canonical shadow replaces the body.
Scope, ordinal and work must match the received labels and actual call work.

The work must still be named below the actual selected attempts directory.
The held request/certificate must be `request.json` and `certificate.pem` in that
same work, with the request's exact raw bytes. Under the received capsule's lock,
all eight actual opened kernel objects are compared with its received source
pins: work, request, certificate, profile file, profile directory, credential
directory, attempts and repository root. Profile/request/held names and source
versions are checked before and after comparison. Equal contents and labels in
a different work/profile, replaced names, closed leases or later changes refuse.

Seven focused controls pass with actual SCM_RIGHTS transfers, full mailbox/raw
request bytes, typed/label/identity faults, equal-byte copies, same-byte named
replacement, exact received-FD close behavior and a controlled late lease close.
The comparison opens no key and starts no command/thread/runtime. Matching
physical sources does not establish credential safety: a raw request that hides
a reflected synthetic key through JSON escaping matches its actual FDs, then the
existing credential lease rejects its decoded reflection and closes its actual
key FD. The unchanged generic matcher controls pass with native permissions;
the sandbox-only `/dev/fd` setup refusal is retained separately.

This is an as-of read-only comparison, returning no owner or use permit. The
caller must retain every actual lease/opened owner through consumer cleanup and
recheck after waits. It does not authenticate the bridge's peer, original Node,
current source endpoint, key lease, cut, grant or native consumer. Those bindings
remain separately owned before any original source use. The matcher is included
in the fixed mailbox main's reviewed import closure; inclusion and the new
diagnostic-child execution path do not construct its original consumer/grant.

The fixed source worker also has a system input helper for a retained
`prepare_mailbox_source_system` offer. It opens the protected provider profile
and original work, validates the exact bytes of `request.json` against the
original mailbox Call, and holds the request open during comparison. The
system capsule carries seven files: work, request, provider profile, profile
directory, credential directory, attempts and repository root. The helper
uses the original capsule labels and physical file pins and rechecks the
retained preparation before yielding the open inputs.

In focused controls, an actual seven-descriptor transfer matches the original
482,333-byte request for a separate system profile and its `operator-model`.
A changed input digest, different capsule scope, equal-byte replacement of
`request.json`, closed capsule, fixture offer, and mismatched body model
all refuse. These file controls leave the anonymous header unread. The fixed
main selects these seven leases when the original Node sender prepares a
protected system Call. Fixture preparation continues to describe eight leases.

#### Adopt the separate mailbox source bootstrap

The unselected `harness_mailbox_source_startup.MailboxSourceStartup` library has
one no-argument `from_stdio()` factory. It must run on the sole main thread,
before watchers, runtime execution or any other descriptor actor. Its closed
slot0 protocol is `RB-MAILBOX-SOURCE-PIPES-1` followed by a newline and EOF.
Exactly three actual rights belong on the first byte, in fixed order:

| Position | Physical role |
| --- | --- |
| 1 | Nonblocking control read pipe |
| 2 | Nonblocking control write pipe |
| 3 | Anonymous read-only key-header pipe |

The native startup ledger owns every actual import before ancillary labels or
roles are interpreted. Missing, extra, truncated, later or wrong-role rights and
partial/trailing input refuse and drain those imports. The fixed five-second
receipt cut starts before waiting. The once claim is shared with the existing
serial and one-call startup factories; a refused family cannot retry through
another factory. Signal masks and borrowed physical stdin are restored/detached
on completion or failure. The factory retires stdin's socket directions; active
control uses the actual pipe owner, with no later rights receipt on slot0.

Adoption validates actual pipe access, owner and noninheritance. It makes only
the adopted header reader nonblocking and retains exact pins. It reads no key
material, parses no curl configuration and starts no native command. A caller
cannot supply bytes, descriptor roles, command, path or replacement cut. The
owner exposes original startup time as DATA, checks and the typed control owner;
it has no public key/header descriptor getter, copying or serialization path.

```python
from harness_mailbox_source_startup import MailboxSourceStartup

startup = MailboxSourceStartup.from_stdio()  # Before any watcher or runtime.
try:
    startup.check()
    original_origin = startup.startup_started  # Observation, not a fresh grant.
finally:
    try:
        startup.close()  # Stops I/O and control writes, retaining both readers.
    finally:
        startup.finish()  # This example started no reader/consumer borrows.
```

A real source main must end and join **every** reader, selector and consumer
borrow before calling `finish()`. That exclusive boundary is the fixed caller's
contract; this library does not infer a join from metadata or Python actor state.
`close()` preserves both readers while their selectors remain alive. An active
clock publisher also keeps its write descriptor until that publisher's selector
exits; logical stop prevents new I/O, and scope exit then closes the writer.
`finish()` refuses with `MailboxSourceCleanupPending` while this owner's read or
publish scope remains active, retaining the actual owner for later cleanup. It
claims all closes once, retains errors and never retries an ambiguously released
numeric descriptor, even if another file reuses it. Repeated cleanup returns the
retained failure. The original Node must retain the actual key loan through the
consumer's join before retiring key storage.

Twenty-one isolated native cases pass, including exact untouched512-byte-key
header bytes/EOF, actual control traffic, shared once refusal, malformed rights,
five-second timeout, import/post-transfer/mask-restoration interruption, selector
join and sticky close-error/descriptor-reuse cleanup. The existing pipe-control
bank also passes. This is physical bootstrap custody only. Known same-end aliases
refuse; on Darwin opposite pipe ends can have different pins. An actual feedback
witness passes local shape checks, confirming that shape cannot establish
independent pairs or original key provenance. The original Rust constructor and
retained consumer binding still own that proof before any use. Header validation
and fixed mailbox transport are described below. The separate source main is
implemented with focused checks; its actual end-to-end proof, original consumer/
grant/jobs and full verification remain separately tracked. The existing
mailbox producer main does not select this source family. Its reviewed static
closure now includes these modules through the separate private engine branch.

#### Receive original source preparation before material

After the three-role bootstrap, `announce_clock()` once publishes exactly
`RB-MAILBOX-SOURCE-CLOCK-1` plus a newline on that actual control write pipe.
`receive_preparation()` then once reads one four-byte big-endian length and one
1–4,096 byte payload from the same actual read pipe. Neither operation accepts
caller bytes, a channel, replacement deadline or callback. Claims precede I/O;
duplicate calls refuse without canceling the first active or completed operation.
Receive before the original clock refuses and consumes that receive claim.

The separate closed preparation object has exactly these fields:

```json
{
  "protocol": 5,
  "kind": "prepare_mailbox_source",
  "provider_profile": "target/private/provider.json",
  "fixture_port": 12345,
  "lifetime_ms": 1000,
  "call": {
    "protocol": 5,
    "kind": "guest_mailbox_call",
    "scope_id": "example_scope",
    "sequence": 1,
    "work": "target/private/attempts/call-1",
    "request_bytes": 482342,
    "output_tokens": 2048,
    "request_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "input_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
  }
}
```

These are example labels, not an original received Call or protected source.
`harness_mailbox_source_wire.preparation_frame()` encodes bounded DATA only;
`parse_preparation()` decodes a payload without its length prefix. Unknown,
missing, duplicate or malformed fields refuse. The nested Call uses the existing
protocol5 decoder, including ordinal1–8, complete request extent up to2MiB,
output cap2,048 and both lowercase SHA-256 labels. The profile is a bounded
repository-relative file label outside the work path. The fixture port is an
integer1–65,535 and lifetime an integer1–30,000ms; booleans refuse. This new
family is rejected by the generic source preparation decoder.

The system preparation codec uses protocol 5 and the separate kind
`prepare_mailbox_source_system`. It carries the same nested Call, provider
profile reference and lifetime. Its closed schema has no fixture port or
certificate field.

```python
system_frame = wire.system_preparation_frame({
    "protocol": 5,
    "kind": "prepare_mailbox_source_system",
    "provider_profile": "target/private/provider.json",
    "lifetime_ms": 1000,
    "call": call_labels,  # The same complete protocol 5 Call object as above.
})
system_data = wire.parse_system_preparation(system_frame[4:])
```

Both codecs require their own kind and closed shape. Tests cover the nested
request limit, all outer fields, the exact 4,096-byte payload ceiling and
mutual refusal. The fixed main decodes one complete frame and selects the
closed schema by kind. Unknown kinds, duplicate labels and a fixture port in
a system frame refuse without falling back to another schema.

The fixture descriptor checks initialize the verified native extension before
measuring the mailbox startup. The interpreter retains its image, while the
before-and-after comparison still checks all mailbox descriptors.

```python
startup.announce_clock()
data = startup.receive_preparation()  # Actual original pipe, not supplied DATA.
startup.check_preparation()           # Physical custody and original live cut.
assert startup.deadline == startup.startup_started + data.lifetime_ms / 1000
# This has not opened a key, queried a runtime, announced Ready or granted use.
```

An explicit system caller can use the same actual source owner and clock:

```python
startup.announce_clock()
data = startup.receive_system_preparation()
startup.check_preparation()
assert startup.deadline == startup.startup_started + data.lifetime_ms / 1000
```

The fixture and system receive methods consume the same original once claim.
The fixture method refuses system preparation, and the system method refuses
fixture preparation. The fixture credential factory also refuses a retained
system offer before reading the anonymous header. Six actual system receipt
cases pass alongside the existing fixture pipe and header checks. The fixed
main binds the selected system request and header using the same pipe owner.

Clock publication and preparation receipt both finish within five seconds of the
origin captured **before bootstrap waiting**. The accepted lifetime remains
anchored to that same origin, rather than the later receive time. Delays consume
it. A fully received but already expired preparation publishes no complete offer
and never receives another attempt. The future original Node sender must consume
the exact clock first, then floor remaining milliseconds from its tighter actual
Call/source cut; copied labels or a later timer cannot renew that cut.

`preparation_data` retains the immutable object after successful receipt and
cleanup; it remains None on incomplete or expired receipt. `deadline` and retained
labels are observations, with no current grant. `check_preparation()` requires
live original pipes, a complete retained offer and the original live cut. The
bootstrap/header check still consumes no material. Source FD/file matching and
credential/header validation must follow before runtime or provider work.

Read and publish scopes retain explicit active tokens. Stop prevents new I/O;
finish reports `MailboxSourceCleanupPending(owner)` while either scope remains.
A read scope keeps control/header readers held. A clock publisher also keeps its
write FD while its selector is active, then closes it at scope exit. After the
actual caller joins the operation, retry cleanup on that same retained owner.
The first I/O failure is retained privately, and no phase or pending exception
constructs a replacement owner or proves native consumer completion.

Three focused controls pass, including13 isolated actual stdio cases: fragmented
clock writes and three-byte reads, zero/oversized/truncated/foreign frames,
once claims, original delayed expiry, live expiry, five-second timeout, paused
read/publish cleanup and real thread joins. Header bytes remain untouched by
preparation. The21-case bootstrap regression also passes. This is an unselected
library with no original Node/Call consumer, source lease/key binding, Ready,
fresh grant, VM/provider use, accounting or full feature qualification. Matched
header material and the verified synthetic transport are described below;
the source-main integration and its separate actual qualification are described below.

#### Encode closed source messages without creating a grant

`harness_mailbox_source_messages` adds four protocol5 DATA families for the
source-main integration. Every message contains the complete nested
protocol5 Call: scope, ordinal, work, request extent/output cap and both request/
input SHA-256 labels. The existing Call decoder and its limits are reused.

| Kind | Additional fields | Meaning of the DATA |
| --- | --- | --- |
| `mailbox_source_ready` | `response_bytes: 2097152` | Advertised fixed response ceiling |
| `mailbox_source_dispatch` | `response_bytes: 2097152` | Matching publication labels |
| `mailbox_source_response` | Actual `response_bytes`, `response_sha256` | Metadata for a separately owned private body |
| `mailbox_source_completed` | Actual response extent/SHA, `calls: 1`, nullable input/output token counts | Reported completion labels |

The response/completion extent is1–2,097,152 bytes and the digest exactly64
lowercase hexadecimal characters. Reported token counts are independently null
or integers0–2^63−1; null is not zero. Counts do not establish billing, actual
resource use, a completed outer call or settlement. The generic protocol1/2
source/session contracts and1MiB response ceiling remain unchanged.

```python
import harness_mailbox_source_messages as messages

call = {
    'protocol': 5, 'kind': 'guest_mailbox_call',
    'scope_id': 'example_scope', 'sequence': 1,
    'work': 'target/private/attempts/call-1',
    'request_bytes': 482342, 'output_tokens': 2048,
    'request_sha256': 'a' * 64, 'input_sha256': 'b' * 64,
}
common = {'protocol': 5, 'call': call, 'response_bytes': 2097152}
ready = messages.ready_frame({**common, 'kind': messages.READY})
publication = messages.dispatch_frame({**common, 'kind': messages.DISPATCH})
labels = messages.parse_dispatch(publication[4:])
# labels.call is immutable DATA; this has received nothing and granted no use.

response = {**common, 'response_bytes': 1181558, 'response_sha256': 'c' * 64}
metadata = messages.response_frame({**response, 'kind': messages.RESPONSE})
completion = messages.completed_frame({
    **response, 'kind': messages.COMPLETED, 'calls': 1,
    'input_tokens': None, 'output_tokens': 12,
})
reported = messages.parse_completed(completion[4:])
assert reported.input_tokens is None
```

Each encoder returns a four-byte big-endian length plus a1–4,096 byte JSON
payload; parsers take only the payload. Response encoding produces metadata
alone, not a body or a send owner. Unknown/missing/duplicate fields, wrong
families, booleans in numeric fields, overflow, malformed paths/digests and
unbounded nested Calls refuse. No message accepts a deadline, key, command,
descriptor role, callback or new response ceiling. Outer scalar faults and
invalid nested Call bounds refuse before JSON encoding. Immutable decoded
objects can be copied; they supply no original source, receive, current Node
admission, dispatch, child cleanup or refund proof.

Three focused codec controls and four existing Call controls pass. These are
pure DATA tests with no pipes, key read, child, runtime or HTTP. Actual once
readiness/dispatch I/O is described after source-call preparation below; private
body/completion publication and the implemented isolated main follow afterward,
with their distinct focused evidence and original-host qualification limits.
These codecs do not select a new runtime route.

The Rust physical source control now has a once-only completion-metadata read.
It claims before validation or native waits, bounds the prefix to 1–4,096 bytes
before allocating, checks every completion field and the complete nested Call,
then requires terminal EOF under the same supplied cutoff. An extra byte,
truncation, a writer that remains open past the cutoff, or a stopped control
refuses; every attempted read remains spent.

The fixed response ceiling remains 2,097,152 bytes. The received extent and SHA
are labels: this reader does not receive or hash the separately owned response
body. Reported token fields are required even when unknown:

| Wire token count | Preserved result |
| --- | --- |
| `null` | Unknown, distinct from zero |
| `0` or integer `-0` | Known zero |
| Integer 1 through 2^63−1 | Exact reported count |
| Missing, Boolean, string, fractional/exponent syntax or overflow | Refused |

Three focused physical controls pass with actual Python encoding, fragmented
private pipes, strict scalar/duplicate/nested/extent/EOF refusals, nullable
counts and a witnessed EOF wait through the first cutoff. Every peer child is
joined with its private empty Python lookup retained. These are physical DATA
controls. The actual source process also has a retained native completion
reader. It derives the Call and immutable cutoff from the same Ready/Dispatch
path, registers its handle before reading, and retains metadata or its first
failure before an observer can disappear. Only terminal file, input, key, lease
and process guards enter its thread. Reception permits a naturally exited
source; continuing process liveness is not a terminal receipt requirement.

Cleanup closes registration, stops the physical source and joins this reader
alongside the other actual jobs before key storage can retire. Two selected
controls pass: missing Dispatch/closed registration cannot start a reader; an
actual fixed source's incomplete completion stream preserves the first EOF
failure after its observer is dropped. The source and drain have joined and the
key loan has returned while the paused reader still prevents key closure. The
same retained reader then joins before storage closes. This refusal control
observes source exit1, no completed metadata and no protected response.

The original completion factory below passes an original-host EOF control,
positive source0 agreement and two selected original nullable/zero-report
controls. Selected protected-body/FIFO integration is described later;
composed faults and outer terminal completion remain separately required.
No original completion, source use, usage charge or refund follows from labels.

The Node's once-only completion factory takes the same original consumer:

```rust,ignore
node.publish_mailbox_source_dispatch(&consumer).await?;
node.receive_mailbox_source_completion(&consumer).await?;
consumer.check_source_completion().await?;
let response_labels = consumer.source_completion_response_data();
let reported_usage = consumer.source_completion_usage_data();
```

The original claim and actual native reader are retained before SQL waits.
The factory checks the original Node runtime, request, budget, input files,
accepted Dispatch and lease pin under the first cutoff; it accepts no supplied
frame, source, deadline, status or usage. Successful agreement requires the
actual reader and source native jobs to join with source exit zero, matching
completion metadata and reported counts/extent within the original maximum.
Unknown token counts remain unknown. Current original checks after SQL waits
do not demand a still-running source after its natural exit. A native failure
retained during a SQL wait takes precedence over a later observer error.

Losing the observer leaves an incomplete spent claim and the original native
jobs for cleanup. A later completion failure does not relabel an already
published Dispatch as a failed publication. The optional response and usage
tuples are historical DATA after agreement; they neither hash the protected
body nor prove guest receipt, accounting, unused work or a refund. Selected
protected-body/FIFO integration has its own original-owner controls below;
outer terminal completion and full qualification retain separate owners.

The original EOF control uses an actual Node, received Call, full request,
budget binding, private source inputs, Ready and freshly published Dispatch.
A foreign Node refuses before claim, and missing Dispatch does not spend a
completion claim. The actual source's incomplete completion stream retains
`UnexpectedEof`; another receive cannot retry it. Original root cleanup joins
the reader, source and other jobs before key closure, preserving that same
first failure and every hold. The published Dispatch remains historical success.
No completion response/usage tuple is returned. This control observes source
exit1 and no TLS response fixture; it establishes no accepted protected response,
positive source0 agreement, guest receipt, billing or refund.

The positive control keeps the same source live while the TLS fixture holds
its response. It registers and polls the original completion future, releases
the fixture through EOF and joins that actual fixture child, then awaits the
same completion future. The actual source exits zero and both original reader
and source native jobs join before agreement. The report matches the fixed
2,024-byte synthetic response and its independently derived SHA-256, with
`Some((1, Some(1), Some(1)))` for calls, input and output counts. The first cutoff
does not change and another receive remains claimed.

After source exit, the continuing source-liveness check returns `BrokenPipe`;
the original current completion check still succeeds. Root cleanup then joins
the remaining jobs before closing the key, retains the historical report and
leaves every original hold intact. This first focused case exercises known
counts of one. Source agreement alone establishes no protected body/FIFO delivery,
guest consumption, outer terminal accounting or refund.

Two additional original-host controls use the closed held TLS cases
`usage-unknown` and `usage-zero`. They preserve these distinct historical tuples:

| Actual final response token fields | Original accepted source usage DATA |
| --- | --- |
| Both token dimensions absent | `Some((1, None, None))` |
| Both token dimensions integer zero | `Some((1, Some(0), Some(0)))` |

Both packets deliberately retain nonzero total/detail values. These are source
agreement controls: the pinned CLI rejects the partial `usage-unknown` object.
The successful unknown-usage outer fixture instead uses `usage-absent`, omitting
the whole object while preserving unknown token counts. The source does not use
other fields to infer either token dimension. The actual TLS
response extent and digest agree with the original source report; the same
original completion future, Node, request, budget, Dispatch, key, native reader
and source joins remain required. Current agreement succeeds after source0,
then refuses after root cleanup closes the key. The exact nullable or zero tuple
remains historical without acquiring current permission.

Both native controls pass under unchanged startup30s/Call15s cutoffs and retain
the complete original root and per-call holds. Root cleanup consumes the stopped
worker and every original job; no worker completion is accepted and no outgoing
report is created. Reported calls remains one even when both token counts are
zero. This selected source-report scope supplies no known-unused work, charge
reduction, settlement or refund. Changed-current/first-cause faults and full
verification remain separately scheduled.

The fixture also implements the closed `usage-over-input` and `usage-over-output`
cases. They preserve reported input11/output1 and input1/output2049 respectively,
without clamping either count. Focused provider and actual held TLS controls pass.
Candidate original-host controls compare those reports against original maxima
10/2048, require `SourceCompletionRefused`, retain the same first error and spent
claim through cleanup, and accept no source/worker report or hold release.

Both original-host controls now compile and pass in one focused native run:

| Fixed TLS case | Reported input/output | Original maximum | Original result |
| --- | --- | --- | --- |
| `usage-over-input` | `11 / 1` | `10 / 2048` | `SourceCompletionRefused` |
| `usage-over-output` | `1 / 2049` | `10 / 2048` | `SourceCompletionRefused` |

The actual source exits0 and its original native reader/source jobs join. Its
physical report keeps the exact larger count, response extent and digest, while
the original source-completion claim stays spent and returns no accepted response
or usage tuple. The worker-completion factory returns that same retained source
cause before claiming worker completion; its answer and first-failure getters
remain absent. A valid physical report and source0 supply no original acceptance.

Root cleanup consumes the stopped worker and every original reader/source/drain
job before key storage closes. The same `SourceCompletionRefused` identity and
unclamped physical report remain; Dispatch stays historical success, the full
original root/call holds remain, and no outgoing report is created. These are
selected input/output over-bound refusal controls under unchanged cutoffs.
Changed-current/first-native-cause faults, outer completion/accounting and full
verification retain separate owners. The earlier resource refusal started no
Cargo/VM child; it supplies no test evidence. Fresh RAM admission enabled this
actual native run without a quiet window or any deadline/cap change.

#### Prepare matched anonymous header custody

After actual source preparation and quiescent reception of the eight-FD input
capsule, the fixture path prepares material on the original startup:

```python
credential = startup.prepare_credential(
    capsule, profile=profile, work=work, body=body,
    certificate=certificate, request=request)
credential.check()
same = startup.retained_credential()  # Complete actual state only.
same.check()
# Retain startup, capsule and all opened sources through later consumer cleanup.
```

The arguments are actual protected owners. No call labels, material bytes,
key/header descriptor, command, path or replacement deadline can be supplied to
this factory. It derives Call/profile labels and the original cut from its own
received preparation. Before **any** header read, it compares the actual capsule,
protected profile/work/raw request/certificate and all eight source identities
using the mailbox matcher. The opened profile name must also equal the actual
received profile label. Matching and live cut checks repeat around each wait and
read and after material validation. Wrong sources, changed names, closed leases
or expiry refuse without consuming any header bytes.

Only the already adopted private header pipe is read. Its entire extent, including
EOF, must fit the one fixed header syntax used by the original Rust key loan:

```text
header = "Authorization: Bearer <validated ASCII key>"
```

Exactly one final newline is required. The key is8–512 ASCII letters, digits or
`_ . + = / -`. Short/long values, quotes, NUL, CRLF, incomplete syntax, a wrong
prefix or any trailing curl option refuse. The implementation validates bytes
rather than forwarding arbitrary curl configuration. A raw request that hides a
reflected key in JSON escapes is rejected against the existing canonical request
shadow. The exact original raw request remains the future transport body.
No credential file is opened or reopened by this operation.

The fixed source worker's system preparation uses the same original header
operation with the actual retained system offer and all seven current file
identities. It compares the open inputs before any material read. A closed
lease or a fixture offer leaves the original header unread. The full header
syntax and the request's escaped-key reflection check apply in both modes.
The fixture transport rejects a system credential before claiming a fixture
call or accessing its runtime.

The material read stays within the original startup+5s preparation cut and the
original overall cut. The attempt claims once before matching or I/O. A refused,
interrupted or expired attempt cannot reissue the header. Original incomplete
state is registered before matching/reading, so cleanup can find it even if no
public handle is returned. A blocked header read uses the existing active-I/O
scope: finish retains its original control/header FDs and returns pending until
the caller ends and joins that read.

The sealed `MailboxSourceCredential` exposes public checks only. It has no key,
header or descriptor getter, copy/serialization support or constructor from
DATA. Complete aliases share the actual original state; losing an alias does not
lose cleanup ownership. `retained_credential()` can return that completed state
after later cleanup, but its check then refuses. Original root cleanup clears the
private material reference before retiring imported descriptors, without claiming
memory zeroization. State keeps a weak root reference; returned aliases retain
the root. Cleanup serializes independently and releases the root lock before
waiting for the state lock, so current checks can unwind through a stopped root.

Twenty-two native isolated cases pass, including8/512-byte keys, actual
three-byte header reads, full raw mailbox/source matching, zero reads on wrong
profile/request/closed capsule/name replacement/expiry, strict syntax/EOF and
escaped reflection refusal, duplicate/alias loss, late capsule close, blocked
read cleanup and concurrent current-check/final-cleanup joins. All original
imports are consumed and no key file is opened by preparation. The13-case source
preparation and21-case bootstrap regressions also pass.

This is physical anonymous-header custody, not an authenticated original key
file, Node, per-call source grant or provider permission. The actual original
Node must retain/check its real key loan, source pair and tighter Call cut through
consumer joins. The fixed mailbox transport now has a separate prepared-call family described
below; it does not impersonate a legacy `CredentialLease`. Header preparation
itself starts no command, VM, TLS exchange or provider dispatch. The
actual source-main qualification and original factory/grant/producer/composed/full verification
remain separately owned before activation.

#### Retain private stdin through native cleanup

The new anonymous-header family now has its own private stdin owner and native
scope. The later fixed transport can prepare it only from an actual completed
`MailboxSourceCredential`. There is no public constructor or key/FD/command/
replacement-cut callback API. The existing `CredentialStdin` branch still requires
its original actual key-file lease, cancel identity and cut checks. The new
engine branch recognizes one exact separate private class, with its own actual
root/cancel/cut/thread-bound scope. Structural lookalikes refuse.

Preparation claims once before I/O, requires quiescent main-thread startup and
registers the incomplete pipe owner on the original root before creating ends.
Signals stay blocked until both actual pipe ends are held. The fixed header is
rebuilt from the already validated private key; arbitrary curl configuration is
never supplied. A nonblocking writer fills only this bounded header, then closes
before preparation completes. A512-byte key produces more than Darwin's512-byte
PIPE_BUF; no atomic-write guarantee is claimed. An unexpected full/short pipe
refuses without retry or a new key lifetime. Actual readonly/CLOEXEC pipe identity,
original source/current metadata and the original preparation cut are checked.

The root retains this new pipe separately from its original header reader. No
long metadata mutex is held across native use. One private native-use scope
claims before work, retains the original root/inputs and ties engine access to
its actual source and acquiring thread. The original root supplies its own stop
Event. A foreign cancel Event, wider cut, other thread, absent scope or alternate
stdin asset refuses before child creation. A duplicate or failed use cannot
reissue the pipe. This is resource lifetime control, not a per-call Node grant.

A system input control consumes the exact bounded header from this same
stdin owner with the original cancellation token and deadline. It checks
refusal outside the native scope and after its single permitted use, then
confirms both the stdin pipe and the original header descriptor close with
the startup. The controlled read starts no provider process. System route
selection and native provider dispatch remain in the next integration step.

`close()` requests cancellation while keeping native stdin and material held.
`finish()` returns the same pending root while a native scope remains active;
metadata or a thread identifier does not manufacture a join. The actual monitored
operation must consume its child and output pipes before leaving that scope. If
the engine returns `CleanupPending`, the scope retains the actual Child/work and
finishes that child's cleanup before unwind. Its first uncertainty remains
private even after later reaping. An unexpected unreaped escape retains the actual
pending Child and active root rather than reporting cleanup complete.

After native scope return and the actual caller's join, original cleanup closes
private stdin before clearing header material and retiring original imports.
Close failures stay visible, and a released numeric descriptor is never closed
again even if a canary file reuses it. A completed native scope or joined cleanup
alone establishes no provider success, unused work, refund or accounting fact.

Eleven isolated native cases pass. Four actual monitored children exercise normal
and512-byte-key handoff, cancellation, and recovery from controlled unconfirmed
cleanup. All four are reaped with closed output pipes. The consumer reports exact
header syntax/extent, no secret in its environment and no inherited extra source
FDs; parent observation checks that the secret is absent from argv/environment.
Other cases cover absent/foreign scope/cancel/cut/thread, native launch failure,
pipe-fill and restored-mask interruption, and sticky close-error/number reuse.
Current checks still work while native custody remains held. Nine legacy stdin
controls and the original Rust source/host custody control also pass.

The private-engine integration first grows the reviewed fixed source closure
83→89 files/808,696 bytes and selected source premises459→465. Its six added
mailbox modules are static dependencies, with profile/program/eight historical
qualification identifiers unchanged. The prepared-call integration below updates
those counts again. Reviewed inputs never renew runtime qualification. The new
family is still unused by the fixed mailbox main. Actual full TLS proof remains
next, followed by the source main, original Node/key/pair/cut/job factory,
fresh grant, producer and composed/full verification. This slice performs no
TLS/provider/VM work and creates no original Node/Call owner.

#### Prepare the fixed source call and admit its response

The fixture path prepares a source call from its matched credential:

```python
from harness_mailbox_source_transport import MailboxPreparedSourceCall

prepared = MailboxPreparedSourceCall.from_credential(credential, runtime)
prepared.check()
same = startup.retained_source_call()  # Alias actual complete preparation only.
completed = prepared.dispatch_completed()  # One attempt, including refusal.
body = completed.response_body_for(request)
```

The runtime must be the actual fixed `FixtureRuntime`; its caller retains that
runtime and consumes its version-query cleanup. The factory takes no body, CA,
work directory, profile, port, endpoint, deadline, command or result dictionary.
It derives those inputs from the original header state's actual capsule/files
and received preparation. The endpoint is the existing fixed synthetic HTTPS
fixture and the key must start with `synthetic-`. The actual certificate must
have the expected PEM marker. Real key-file custody and Node admission remain
separate; this call cannot select a live provider URL.

An actual incomplete call state is retained on startup before current checks
and stdin preparation. Failure returns no complete alias and cannot retry. The
terminal state holds the actual header/stdin/runtime/request guards with a weak
root reference. Complete aliases retain root/state; losing an alias does not lose
cleanup ownership. The factory and dispatcher expose no copying, serialization
or constructor from DATA. `used`, `process_data` and private causes are as-of
observations. They provide no grant, Child owner, completion or refund.

Dispatch claims once before checks or I/O. It uses the existing fixed curl
arguments: exact raw body and CA descriptors, anonymous stdin, loopback fixture
port, HTTPS/TLS1.3, no redirects/retries/proxy and fixed monitored CPU/memory/time/
output admission. It rechecks the actual inputs immediately before spawn and
after return. The private native scope consumes actual child cleanup before
unwind. Actual generated process data and private capture survive a later current
or semantic refusal, without accepting caller-produced evidence. No refusal
reissues the call. The original overall cut is always the ceiling.

The system call uses the actual system header state and held `SystemRuntime`.
It derives the HTTPS endpoint from the protected profile and rejects the
fixture hostname. Its TLS 1.3 command uses system trust, the original body
descriptor and private stdin, without a fixture CA, loopback route override,
proxy or retry. It shares the original one-use, cancellation and monitored
cleanup path and admits the same bounded mailbox response. The system
dispatch interval is capped at 30 seconds and by the original overall cut.

A controlled engine test reads the exact stdin header in the native scope
and returns a mailbox response larger than 16 KiB with explicit one-token
usage fields. The completion remains bound to the exact original
request. Cancelled dispatch and a fixture endpoint produce zero engine
invocations. These tests substitute the engine result and make no provider
request. The fixed source main selects the call from the original kind.

Response admission recognizes exactly the legacy key-file lease and the separate
sealed source credential. It does not use a structural lease adapter or reopen
a key. Source material stays under its actual state lock while response bytes,
metadata and decoded events are checked, with current checks before and after.
The existing2MiB mailbox body ceiling,1KiB metadata, empty stderr and complete
monitored-child requirements remain separate. The generic response ceiling stays
1MiB. Raw and JSON-escaped key reflection both refuse. Completion still requires
one final successful response identity/state; token fields remain reported DATA,
not provider billing, Node authorization or an outer completed outcome.

Sixteen controls pass using actual stdio/capsule/file owners and a controlled
runtime/engine result: derived arguments and active stdin scope, full response
and exact2MiB ceiling/plus-one refusal, origin, alias loss, once use, synthetic-key/
CA domain refusal, raw/escaped reflection, malformed completion/metadata/stderr/
unreaped data, engine failure/capture retention and before/after cancellation.
No child/TLS exchange is produced by those controls. The separate actual full
new-family TLS diagnostic below now passes. The original Rust source/host
control also passes with the expanded91-file snapshot. After source readiness/
dispatch/publication/runtime cleanup and parent-reader integration the current fixed closure is94 files/851,425 bytes and
selected source premises470; profile/program/eight
qualification identifiers are unchanged. Full/runtime/original Node/Call/source
and fresh-grant qualification remains separately owned.

#### Keep the executable held through pending version-query cleanup

Runtime qualification precedes source-call preparation and its native-use scope.
If the monitored version query returns an actual `CleanupPending`, qualification
now consumes that original child through the public cleanup owner while the work
directory and held executable remain live. Constructor failure closes the
executable only after recovery has consumed the child and pipes. A use deadline
does not cut short owned cleanup, and recovery never retries the query.

Even when recovery succeeds, qualification refuses with the original pending
cause retained. If recovery reports another failure, the exception group keeps
both the original pending observation and cleanup failure. Its original unknown
row is not rewritten as a successful query. Transient cleanup failure retains the
same child/tool/work through the next cleanup attempt; uncertainty after reaping
refuses without signaling the consumed PID again.

Four physical controls use real disposable children and descriptor holders with
controlled pending-query DATA. Before the repair, all four closed the holder
while the child was unreaped and its pipes remained open; safety cleanup still
consumed every child inside its work scope. The repaired path holds the tool/work
through actual recovery, closes only after child/pipes join, preserves first
causes/unknown DATA and queries once. These controls do not qualify an installed
runtime or sampled native receipt. Sixteen ordinary fixture controls and one
directly affected full isolated-source TLS positive also pass, with its actual
version query/POST and all four native children consumed. No historical incident
cause is attributed. Fixed-main and original consumer/Node proof remain later.
The reproducer's own emergency path also retains work/tool/pipes through the
original public cleanup owner. A fifth actual-child control injects an initial
reap refusal, proves the holder stays live through real recovery and retains
that first refusal afterward. This protects a future red run; it changes no
product/runtime qualification or query behavior.

#### Publish readiness and receive matching labels on the original pipes

After completing the actual sealed source call, use its original startup owner:

```python
startup.announce_readiness()  # Derives full labels from the retained unused call.
publication = startup.receive_dispatch()  # Original pipe only; no bytes/cut args.
if publication is not None:
    startup.check_dispatch()
    assert startup.dispatch_data is publication
# These methods start no provider call and establish no fresh Node permission.
```

Ready requires the actual complete, current, unused source call retained on this
root. It publishes the closed protocol5 Ready labels and fixed2MiB ceiling on
the original control write pipe. Its once claim precedes checks/I/O. The complete
send and final source check must finish within the earlier of the original
overall cut and five seconds from the pre-bootstrap origin. No caller can supply
a channel, frame, command or deadline.

The bounded dispatch wait is captured once **before Ready I/O**, capped by the
original overall cut and five seconds from that capture. A delayed receive cannot
start a replacement timer. The overall source lifetime remains unchanged.
Dispatch reception uses the sole synchronous read scope, so an immediate reply
already buffered in the original pipe is valid without an extra startup thread.
It accepts exactly one bounded protocol5 dispatch message, checks every nested
Call field against the original preparation and checks the actual unused source
again before retaining labels. Wrong family/cap/scope/ordinal/work/hash/extent,
partial or extra input refuses. EOF with no frame returns None and stops the
root; EOF inside a frame refuses. Every attempted receive consumes its claim.

`dispatch_data` remains immutable inspectable DATA after receipt and cleanup.
`check_dispatch()` requires the live original source and unused call; it refuses
after close, expiry or use. Duplicate Ready/receive attempts cannot replace or
cancel a previous successful publication. Received labels grant no Node/source/
key authority, native dispatch, usage, cleanup, refund or safe retry.

Full protected-input matching runs before and after the complete operation.
Actual root/pipe/header/unused-call/cut checks remain active through fragments
and waits. Repeating full input validation per three-byte write had consumed the
five-second window; the measured fix keeps that window unchanged. If inputs
change during a fragmented send, label bytes can reach the peer before the final
check refuses. This never completes local Ready state or makes those labels a
current permission. A changed source during receive likewise publishes no
complete dispatch DATA. Native use still needs its own current source checks.

The root retains the actual active I/O token and every borrowed descriptor until
the selector returns. Attempted `finish()` reports the same pending root; an
active publisher retains its write FD, and an active reader retains read/header/
stdin custody. Join the actual operation before finishing cleanup. Active I/O
errors retain their first cause. An already expired pre-I/O admission consumes
the claim without reading the buffered frame or inventing an active-I/O cause.

Twenty-five isolated physical I/O cases pass with actual three-/eight-role
imports and protected files. They cover whole/fragmented immediate replies,
all label faults, no/used/changed source, changes during send/read, once claims,
EOF/partial/extra data, original/global and delayed wait expiry, paused selector
cleanup and first write error. Runtime qualification is controlled DATA in these
cases; no runtime child or HTTP is executed. The13-case preparation regression
and original Rust92-file source/host custody control pass. Static inclusion
renews no qualification. Private reply/completion publication follows below;
actual end-to-end isolated-main/Node/consumer/fresh grant/VM/composed proof remain separate tasks.

#### Publish the original private body before completion labels

The source call now retains the exact `CompletedResponse` it creates after its
native scope has joined and the current source checks pass. Publication derives
from that retained result and its original request. A caller cannot supply a
response object, replacement body, digest, usage, process observation, channel or
deadline. The fixed caller supplies only its actual `GuestReplyWriter`, adopted
from stdio2 before any startup threads or runtime queries:

```python
# Actual matched dispatch, original source/key binding and current authorization
# precede use. This library example establishes no fresh Node grant.
startup.check_dispatch()
call.dispatch_completed()  # Root retains the actual accepted result.
reply = startup.prepare_publication(original_reply_writer)
reply.send_response()      # Prefix, protocol5 response metadata, exact body.
reply.send_completion()    # Protocol5 completion on original control writer.
# Join the actual parent reader/native/selector consumers, then startup.finish()
# inside the original protected-input lifetimes. Parent still waits for source exit.
```

Preparation consumes one attempt, retains incomplete state before checks or
waits, and requires the actual complete source call, successful matched dispatch,
consumed call and original retained result/request. It refuses an unused or
failed call, another reply type, a closed reply or changed protected inputs.
`retained_publication()` recovers an alias only after preparation completed; it
cannot reconstruct an owner from metadata or renew use after cleanup.

The private reply is a four-byte metadata length, the closed protocol5 response
frame payload, then exactly the admitted response bytes. The response extent is
1 through2,097,152 bytes and its lowercase SHA-256 covers those exact bytes.
Completion repeats the full original Call, actual extent and digest, reports
`calls: 1` for this one completed producer, and preserves each provider token
report independently. Missing or unrepresentable counts remain null; zero
remains zero. These are private reported facts, not billing or outer completion.

Body and completion sends claim once before checking or writing. Completion
requires the actual successful body-send state; partial writes, refusal or an
error cannot be retried through an alias. Both sends use one publication cut
captured during preparation: the earlier of the original overall cut and five
seconds from capture. Delaying completion starts no new wait window. Original
root cancellation and current source/pipe checks remain effective. Full input
matching runs at operation boundaries, with cheap current owner/cut checks per
fragment. All bytes can reach a peer before the final full check refuses; local
sent state then remains false and cannot authorize completion or acceptance.

Publication occurs while the root and original protected inputs remain current.
`finish()` cancels the root, so it must follow publication and actual consumer
joins. An active publisher makes `finish()` report the same pending root and
retains reply/control/header/stdin/material until its selector returns. The root
owns incomplete publication cleanup too. The reply duplicate closes once after
the full body send; fixed stdio2 stays held until process exit. Local sent flags
and copied completion labels prove neither parent receipt nor cleanup. The
parent must independently consume source/native joins before key retirement.

Twenty-five isolated pipe cases pass with controlled runtime results and no
native/HTTP execution: the full escaped64KiB answer, exact2MiB ceiling, fragmented
body/metadata/completion writes, lost aliases, independently null/zero usage,
missing/failed/unused source, wrong/closed reply, source changes before/during
writes, cancellation, expiry/delayed completion, actual write errors and paused
selector cleanup. Incomplete factory cleanup retains and retires its reply;
source changes after complete bytes reach the peer still leave local sent state
false. The16-case source transport bank and four reply-owner controls pass.
The fixed isolated main described next integrates these interfaces with focused
checks. Actual main TLS/refusal/cancel and original Rust/Node/fresh grant/VM
qualification remain separate; legacy1MiB response owners are unchanged.

#### Fixed source main and joined parent cancellation

`harness_mailbox_source_worker.py` is a separate implemented source entrypoint.
It accepts no arguments and requires isolated Python with environment isolation,
no site initialization and bytecode writes disabled. Its three original stdio
roles are fixed: bootstrap socket on0, source-capsule socket on1 and private
reply pipe on2. It refuses extra inherited descriptors or wrong role shapes
before resource adoption. Invocation/flag refusal exits2; preparation/execution/
cleanup refusal exits1. Clean parent closure before dispatch or a completed
private flow exits0. Exit status alone establishes no outer outcome or refund.

The entrypoint connects these existing owners in this order:

| Stage | Actual lifetime requirement |
| --- | --- |
| Adopt reply and three bootstrap roles | Quiescent main thread; original physical stdio stays held |
| Clock and anchored preparation | Original once claim and cut. The frame kind selects eight fixture leases or seven system leases |
| Open/match inputs, read anonymous header, query runtime, prepare sealed stdin/call | All complete before any parent watcher thread |
| Ready and exact matching dispatch | Original synchronous pipe I/O; labels establish no Node permission |
| Start parent watch and consume source call once | Root retains the actual reader/thread before start; EOF, extra input or original cut cancels the same root |
| Send private body then completion | Actual retained result; inputs remain current through final checks |
| Stop admission, join reader/native/selector consumers, finish root and inputs | Actual joined custody before any borrowed descriptor retires |
| Parent consumes source exit/jobs before retiring key storage | Still a separate original-launcher obligation; sent labels cannot replace it |

`startup.start_parent_watch()` takes no channel, callback, Event, command or
deadline. It requires the actual matched dispatch and unused source call. The
root retains incomplete watcher state and its original `ControlReader` before
starting the sole reader thread. A repeated attempt cannot stop or replace the
first reader. The actual thread reads only the original cancellation direction;
it accepts no further grant or command. Unexpected input retains its first
private cause, and EOF/extra input/original expiry stops the actual root/Event.

An alias from `retained_parent_watch()` names only completed watcher preparation;
its `closed` and `reason` properties remain inspectable DATA after cleanup.
Losing that alias cannot lose root-owned thread/descriptor custody. `finish()`
refuses with the same pending root until the actual reader is joined, including
when its thread already returned but its join is unconsumed. Its causes retain
the actual reader cleanup owner. `finish_parent_watch()` stops admission and
consumes the original reader even after a failed, interrupted or uncertain start/
join. It never holds the root mutex across a thread join. No new reader or use
lifetime is created during recovery. Cleanup has no hard time bound when the OS
cannot confirm an uncertain start or join; the actual owner and inputs stay held.

The main performs this cleanup inside the original opened-input scopes. If a
registered consumer remains pending, it retains those scopes through cleanup
instead of turning a pending tag into a join or unwinding borrowed files. It
publishes no unframed exception text on the reply pipe. When the actual private
work was opened, failure details are retained in its fixed `source-error.log`
before the work scope ends; an existing log is not overwritten.

Eleven isolated physical parent cases pass: original/duplicate/lost aliases,
pending finish, EOF/extra/cut, before-dispatch refusal, failed and interrupted
starts, interrupted join and first read error. Two focused main controls exercise
five received-input flows with separate pipe-peer processes. Fixture cases cover
full private body and completion, no-dispatch EOF and extra-input refusal. System
cases receive the clock, send the original system preparation, match seven
descriptors and check both full body/completion and no-dispatch EOF. Actual
entrypoint flag, argument and stdio refusals also pass. Runtime output is
controlled, with no provider call and all actual peer children/readers joined.
The positive peer keeps its writer
through actual source scope cleanup: exiting immediately after reading completion
labels correctly caused the source's final current check to refuse. This check
and the original cut remain unchanged. The original Rust94-file custody control
also passes. The actual full TLS main positive now passes as described next;
the protocol and TLS/reflection refusals below also pass. Actual held-POST
cancellation and the separately instrumented pending-cleanup proof below also pass.

The original Node producer still sends fixture preparation. System producer
publication, normal Worker and CLI selection, and end-to-end live provider
verification remain later. Separate reviewed flat records cover the mailbox
producer main and source main. Static inclusion does not qualify the runtime
or establish original Node/source/key binding and authorization.

#### Exercise the unchanged fixed main through real TLS

Run the fixed diagnostic without selectors:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_source_main.py
```

The parent creates and validates the complete original413,136-byte input and
481,991-byte raw provider request before creating its synthetic key. It starts
the exact unchanged `harness_mailbox_source_worker.py` with isolated Python,
fixed stdio roles, no arguments and a fresh private bytecode lookup. Actual three-
role bootstrap/eight-role input publication, source clock, complete Ready and
matching dispatch all pass. The real source POST uses the fixed loopback HTTPS
fixture with TLS1.3, exact authorization/host/path/content type/body and no key
in the request body.

The parent reads the private framed metadata and exact1,181,558-byte response,
checks its SHA-256 and complete original Call, then checks matching completion
extent/hash/Call and independently reported usage. The full escaped65,536-
character answer survives unchanged. Completion reports one call and1/1 fixture
token counts; these private reports establish no billing or outer completion.
The parent stores the actual received body and independently reads it back.

The positive now passes on actual darwin27.2.1arm64. Source exit0 follows the
complete flow. The parent keeps the original control writer, key loan and held
inputs until actual source exit; only afterward does its owned source-group
cleanup signal/reap. The two native children directly created by this parent
(material preparation and the source process), their pipes/stdio copies, fixture
threads and held parent scopes are consumed. Key/request bytes remain unchanged,
the key is current through join and the private Python lookup stays empty.

The source protocol exports no internal native-child count, version-query row
or monitored POST receipt. The diagnostic records `source_native_child_count:
null` and `source_native_rows_observed: false`; it does not invent a total or
copy another diagnostic's rows. Earlier component proofs cover those private
library paths. This witness adds actual unchanged-main execution, full wire/HTTP/
body/exit behavior and the observed parent lifetime boundary. Three closed DATA/
selector controls reject false/missing observations, type/hash/HTTP/authority
faults and invented native rows/counts. DATA grading itself creates no owner or
native authority.

`diagnostic_qualified: true` applies to this bounded synthetic positive. The
source main remains unselected; the protocol/EOF/cut refusals below now pass,
while real cancel/pending-main proof remains separately owned. Original Node/source/key/
cut/fresh grant/producer/VM/paid/accounting/composed/full qualification is pending.
Fixed94 files/851,425 bytes and selected470 whole source premises remain
unchanged. Only the reviewed namespace grows297→298 for this diagnostic; no
profile/program/qualification identifier is renewed.

#### Refuse original protocol faults before a POST

Run the fixed protocol diagnostic without selecting a case:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_source_main_protocol.py
```

It executes four closed cases against the same unchanged isolated main, actual
three/eight-role publication and complete original input/request. Each source
first publishes matching Ready. The parent keeps its key/input/fixture scopes
through actual source exit and consumes source-group cleanup only afterward.

| Case | Actual observation |
| --- | --- |
| Parent EOF before dispatch | Source exit0, no dispatch or private response/completion, no POST, no error log |
| Zero dispatch length | Source exit1, bounded-frame refusal in the private source trace, no POST/body |
| Foreign complete Call | Source exit1, original Call-label mismatch in the private trace, no POST/body |
| Dispatch after original wait cut | Parent waits5.1s after Ready while its original key/overall cut stays live; source exit1 under the earlier captured dispatch cut, no POST/body |

All four now pass with no fixture HTTP requests and no private response file.
The three invalid/expired cases keep their actual `source-error.log`; the
parent's source-exit-aware read records missing response bytes after actual
unreaped source exit. It does not pretend to observe EOF while still holding
original writer copies. Source internal native rows/counts stay unobserved.
Missing response extent, SHA and usage remain null, not invented zero values.

The eight parent-created native children across these cases, owned pipes/stdio
copies, fixture threads, held input/key scopes are consumed. Key/request bytes
remain unchanged, key is current through source join and the private lookup stays
empty. Three DATA/selector controls and the directly affected positive bank pass;
one actual full TLS positive also passes again. This is diagnostic evidence for
protocol behavior, not known-unused accounting, refund, safe retry, current Node
permission or an outer completed call. Even clean EOF/exit0 cannot supply those
authorities. No source-main guard or timer is weakened.

Only the reviewed protocol diagnostic is added to the namespace (298→299).
Fixed94/851,425 bytes, selected470 sources/all hashes/profile/program/eight
qualification identifiers remain unchanged. TLS/trust/reflection follows below;
actual held-POST cancellation/pending-cleanup main proof remains separately owned.

#### Refuse TLS and reflected keys through the unchanged main

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_source_main_refusal.py
```

This fixed diagnostic runs five real cases against the same unchanged main,
original full request, actual roles/Ready/dispatch and retained parent scopes:

| Case | Actual observation |
| --- | --- |
| Wrong trust | A second actual certificate/key pair supplies the server; source holds the original CA. Their certificates differ. No POST or response is written. |
| TLS1.2-only | Source still requires TLS1.3; no POST or response is written. |
| Raw key in response value | One exact authorized TLS1.3 POST, one fixture response written, no private accepted body/completion. |
| JSON-escaped key in value | Same one-POST/write/refusal behavior. |
| JSON-escaped key as field name | Same one-POST/write/refusal behavior. |

All five pass. Each actual source exits1 with a private protected-response guard
trace and no private response file; response extent/SHA/usage stay unknown/null.
The eleven parent-created native children (including the second real trust
material), owned pipes/stdio copies, fixture threads and key/input scopes are
consumed. Key remains current through source exit before parent signals and key
retirement; key/request files are unchanged and private lookup stays empty.

The main exports no curl exit status, captured-byte count or native process row.
Those facts stay unobserved here; another diagnostic's60/35 statuses or capture
sizes cannot be copied into this witness. The actual private traces identify the
response guard, and the fixture separately records whether a request arrived and
its response was written. This is evidence of the unchanged main's refusal path,
with no invented source telemetry. Three new and six directly affected DATA/
selector controls pass, and the actual full TLS positive passes again.

The bounded main positive/protocol/TLS-reflection component is now covered;
actual held-POST cancellation/read-failure and pending recovery remain next.
Refused output proves no completed outer call, known-unused disposition, refund
or safe retry. Main is still unselected; original consumer/source/key/cut/current
Node grant/producer/VM/paid/accounting/composed/full proof remain separate.
Namespace299→300 adds only this reviewed diagnostic. Fixed94/851,425 bytes,
selected470 whole source premises and profile/program/eight qualification
identifiers remain unchanged.

#### Cancel the unchanged main after a complete held POST

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_source_main_cancel.py
```

This fixed diagnostic runs two actual unchanged-main cases. The fixture first
receives the entire original481,991-byte request over authorized TLS1.3, then
holds its response using paired arrival/release events.

| Case | Actual observation |
| --- | --- |
| Original parent control EOF | After POST arrival, close the original control writer; source refuses and exits1 with no private accepted body. |
| First parent reply-read failure | Raise one fixed exception after arrival and before reply read; finally closes original control, consumes source cleanup and preserves the exact first exception object. |

Both cases pass. The response stays held through actual source exit before parent
group signals/reap; fixture release and thread consumption follow. Key/input
owners remain live through the source join. All four parent-created native
children and their pipes/stdio copies are consumed; key/request files stay
unchanged and private lookup empty. Each fixture writes one response after
release, which records server activity rather than source acceptance. Both source
traces show the original live-root guard refusing after cancellation, with no
private response/completion and null usage. Twelve focused DATA/selector controls
and the directly affected actual full-response positive pass.

Source-internal native statuses/rows/counts remain unexported/unknown. This proof
supplies no completed outer Call, known-unused/refund or safe retry authority.
Actual pending-native recovery through main remains separate, as do original
consumer/source closure/key/cut/jobs/current Node grant/producer/VM/paid/accounting/
composed/full verification. Product main remains unchanged and unselected.
Namespace300→301 adds only the diagnostic; fixed94/851,425 bytes, selected470
premises and profile/program/eight qualification identifiers remain unchanged.

#### Retain pending native cleanup through actual main

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_source_main_pending.py
```

A separate fixed diagnostic child calls the unchanged `main()` under the same
isolated flags and fixed stdio. It observes the actual original startup root and
native Child, then injects exactly one refusal at POST cleanup. The real runtime
query is unchanged. This is an instrumented main-path witness; its executable
image includes the closed diagnostic wrapper. The literal-main protocol above
still exports no internal native rows or counts.

The actual case passes after one exact authorized TLS1.3 full POST and fixture
response. Its observations keep three different stages explicit:

| Stage | Actual observation |
| --- | --- |
| Original pending cleanup | Same actual POST Child unreaped; header, stdin, control, parent reader, work, body, CA, profile and eight received FDs retained. Root finish refuses with that pending owner. |
| Public recovery | Exactly one recovery reaps that Child with exit0 and closes its pipes while original inputs remain held. The original receipt stays `cleanup_unknown`, child exit null, direct reap false and group confirmation false. |
| Main completion | Main exits1 without accepted body/completion; root finished, parent reader joined, native scope inactive, header retired and stdin FD closed. Root retains the original pending cause and exact first exception group. |

The original receipt's full1,181,602-byte capture includes its footer; captured
bytes do not become an accepted response. The call-retained process row matches
the original uncertain row byte-for-byte as canonical JSON after recovery. Later
actual Child joins are recorded separately. Both observed source-native children
(query and POST), both parent-created children, their pipes/stdio copies and all
key/input/fixture scopes are consumed. Key stays current through source exit
before parent signals; files remain unchanged and private lookup empty.

The wrapper creates bounded private observation DATA only after actual main
returns, reopening the same pinned work directory. Diagnostic inspection failures
cannot bypass actual public recovery. Fifteen DATA/selector controls and the
literal-main full-response positive pass. Main/parent/root product code, original
guards/cuts and qualification identifiers remain unchanged. Namespace301→303 adds
only these two diagnostics; fixed94/851,425 bytes and selected470 premises match.

This closes the bounded source protocol/main component. Main remains unselected;
original Rust factory/source closure/key/cut/jobs/coupling, current Node grant,
producer/VM/paid/accounting/composed/full proof remain separately owned. Controlled
cleanup recovery supplies no completed outer Call, known-unused/refund or safe
retry authority and attributes no historical unknown cause.

#### Exercise the source transport in an isolated process

Run the fixed diagnostic without selectors:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_source_transport.py
```

The parent creates protected synthetic inputs and validates the complete mailbox
request before creating the key. It retains the actual key lease, anonymous
header stdin, body/CA/profile files, directories and source child until cleanup
joins. A separate interpreter receives exactly the three bootstrap pipe roles
on stdio0, eight original input descriptors on the distinct stdio1 bridge, and
uses a dedicated stdio2 pipe for bounded diagnostic DATA. It opens no key file.
The parent's TLS fixture threads do not exist in the source process, so every
source adoption and stdin preparation still satisfies the single-threaded
startup contract. No quiescence or production host guard is patched.

After consuming the actual source clock, the parent floors the remaining
original key/call cut into the closed preparation message. The source anchors
that lifetime before bootstrap. It matches the actual transferred files before
reading the header, measures the real fixed curl runtime, prepares the sealed
source call and dispatches once. The parent independently reads the saved
response and observes the actual TLS request. The source retires its native
scope, stdin, header material and imports before reporting success; the parent
joins the actual source group/child and fixture threads before retiring its key.

The measured macOS27.2.1 diagnostic passes with413,136 input bytes,481,991 raw
request bytes,1,181,558 response bytes and the full65,536-character escaped
answer. It observes one exact TLS1.3 POST with the expected route, Host, body,
content type and Authorization, no credential in the body, strict once refusal
and unchanged source key/request files. Four actual native children are reaped:
TLS material generation, the isolated source, its curl version query and its
curl POST. Their owned pipes and the source/parent descriptor scopes close;
source key-file opens and private causes are zero. The fresh private Python
cache remains empty. Three focused DATA/selector controls validate the grader
and fixed entrypoints; those tests alone establish no native result.

`diagnostic_qualified: true` applies only to this synthetic exchange. The child
is a diagnostic entrypoint. The separate source main is implemented with focused
checks; its actual Ready/dispatch/cancel proof remains pending. Original Rust consumer/key/cut coupling, Node admission, VM producer, paid
provider/accounting and composed/full verification remain separately owned.
The fixed91-file/823,523-byte closure and selected467 premises are unchanged;
only the reviewed script namespace adds the two diagnostic modules.

#### Refuse real TLS and reflected credentials through the same source

The fixed refusal diagnostic runs the positive plus five closed cases in
sequence, with a fresh protected key/work/source for each:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_source_refusal.py
```

| Case | Actual curl exit | HTTP requests | Source result |
| --- | --- | --- | --- |
| Different actual certificate outside the held trust | 60 | 0 | Refused |
| Fixture restricted to TLS1.2 | 35 | 0 | Refused |
| Raw key in response | 0 | 1 exact TLS1.3 POST | Refused at stream admission |
| Unicode-escaped key in JSON value | 0 | 1 exact TLS1.3 POST | Refused at stream admission |
| Unicode-escaped key in JSON key | 0 | 1 exact TLS1.3 POST | Refused at stream admission |

These are actual native exchanges under the same monitored guards and fixed
selector-free source entrypoint. Wrong trust generates a second real certificate
and retains its held directory through fixture/source joins. The source retains
the actual generated process row and private cause before semantic refusal;
completion is never reconstructed from a result dictionary. It checks actual
private capture for the controlled raw/escaped material and reports only boolean
observations. A private repository-local trace confirms stream admission refused
before completion. No key, raw response or exception text crosses its diagnostic
reply pipe. The source exits1, claims once, and creates no accepted response file.

The macOS27.2.1 suite passes all five refusals and the original full positive.
All25 native children are reaped and their owned pipes close, fixture threads
join, source stdin/header state/imports/inputs retire and parent key/request
files remain unchanged. Each refusal retains one private cause, zero key-file
opens and a current original input association through dispatch return. Retiring
the header state and descriptors is not a claim of memory zeroization. Three
refusal DATA/selector controls and three directly affected positive controls
pass; DATA grading itself cannot establish execution. The fixed91-file source
closure and467 selected premises remain unchanged; the reviewed namespace adds
this one diagnostic module.

Actual end-to-end source-main/Ready/dispatch/cancel qualification,
original Rust consumer/key/cut coupling, Node/VM/paid provider/accounting and
composed/full verification remain separately owned. A completed curl process
with a refused response supplies no completed call, refund or safe retry.

#### Cancel an active POST before releasing its source

Run the fixed cancellation diagnostic without selectors:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_source_cancel.py
```

The source starts its sole parent reader after all three-/eight-role descriptor
adoption and stdin preparation have finished. It uses the existing control-reader
custody code and the root's original cancellation event. Parent EOF, extra input
or the original deadline stops the root. The reader joins before root cleanup
drains any descriptor it borrowed. This diagnostic reader accepts no grant or
command; actual end-to-end source-main/Ready/dispatch/cancel qualification remains pending.

Both measured cases wait until the fixture receives the complete481,991-byte
POST and holds its response. One closes the original parent control publisher;
the other raises a controlled parent reply-read failure, whose cleanup closes
that publisher. Source EOF cancels the actual curl scope. An attempted root
finish while that scope remains active returns its actual pending root owner,
retaining stdin, header material and control reader. After native return, current
permission refuses, the once claim stays spent and no accepted response is saved.
The watcher joins, root and input scopes finish, then the actual source exits.
Only after its source/native joins does the parent release the fixture response
hold and retire its key. Cleanup retains the first parent error.

A P1 review found that the earlier parent helper signaled a still-live source
on reply timeout/interruption. Its monitored curl has a distinct session, so that
could destroy curl's cleanup owner without joining curl. A controlled disposable
child reproduced the premature signal; it had no descendants and was fully
reaped. The helper now revokes through original EOF, closes incomplete bootstrap/
bridge publication and retains the source/key/inputs until actual source exit.
Only then does it perform final source-group signals/direct reap. Bounded reply
draining during cleanup observes metadata and supplies no renewed use permission.
Cleanup can outlive the original use cut. The direct green control exits normally
before signals, and real source observations confirm the separate native sessions
and all nested joins. No historical runtime cause is attributed by this repair.

The macOS27.2.1 cancellation diagnostic passes both cases. Each observes one
exact held TLS1.3 POST, an actual `cancelled` curl row/exit-15 with zero captured
output, no complete-output/final-CPU claim, source exit1 and strict once refusal.
The root's active-scope pending result and held inputs are observed before their
later retirement. All eight native children, two parent watchers, fixture threads,
owned pipes and input/material scopes are consumed; key/request files stay
unchanged. The parent read-failure case preserves its original error through
source cleanup and receives the source's diagnostic metadata during that cleanup.
Seven focused controls check DATA/selector refusal, exit-before-signal ordering,
first-cause preservation and actual pipe close/canary reuse. Claimed pipe owners
close once even after close uncertainty, so reusing a number cannot close a new
descriptor. Source-copy retirement uses those actual owners, not stale numbers
while fixture threads may allocate descriptors.

The directly affected full positive plus five TLS/reflection controls also pass:
all25 native children and six watchers join with the repaired parent. The fixed
91-file/823,523-byte closure and467 selected premises remain unchanged; only one
reviewed diagnostic module is added to the namespace. Actual end-to-end source-main/Node/
consumer/grant/VM/paid provider/accounting and
composed/full verification remain separate. Cancellation after a POST establishes
neither known-unused accounting nor a refund, completed call or safe retry.

#### Retain an uncertain native child through real recovery

The final synthetic component diagnostic injects one cleanup refusal after a
real full mailbox POST, using a separate fixed child entrypoint:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_source_pending.py
```

No fault, command or descriptor selector is added to the source wire or CLI.
Only this diagnostic child's first monitored POST cleanup is refused, before
native reaping. Its source native scope catches the actual `CleanupPending`
object and retains that exact child, root, work and material. The real public
cleanup helper then receives the same child. Instrumentation checks actual
object identity, first cause, active native scope, still-held input/header/stdin
descriptors and a pending root finish that names this original pending child.
Diagnostic inspection errors cannot bypass native recovery or become a pass.

The measured result keeps two different observations:

| Observation | Original engine row | Later actual recovery |
| --- | --- | --- |
| Outcome | `cleanup_unknown` | Cleanup consumed; call still refused |
| Direct reap | `false` | Actual held child reaped |
| Group signals confirmed | `false` | Real helper completed its signals/wait |
| Child exit | `null` | Actual exit0 |
| Captured output | 1,181,602 bytes including footer | No accepted response file |

The original pending row is preserved exactly, including its unconfirmed reap
and group fields. Later cleanup does not rewrite it as completed. The original
pending object and child stay retained as private causes after the child is
reaped; root cleanup recognizes the actual joined state rather than dropping
the cause. The source returns an exception group containing the original pending
object and controlled first cleanup refusal. Once use stays spent, current
permission refuses and no completed response, known-unused result or refund is
created. Parent key/inputs remain held until the source and its native cleanup
finish; parent group signals still occur only after source exit.

On macOS27.2.1 this actual diagnostic passes: one exact TLS1.3 POST, one injected
refusal, one real recovery, all four children reaped/pipes closed, watcher and
fixture threads joined, source inputs/stdin/header state retired and key/request
files unchanged. Three DATA/selector controls verify the closed grader and
reject changed causes, missing custody or relabeled original rows. The directly
affected positive/five refusals and two cancellation cases pass with all33 native
children/eight watchers consumed. Fixed91 files/823,523 bytes and selected467
premises remain unchanged; the reviewed namespace adds two diagnostic modules.

This closes the bounded synthetic header/transport component. The cleanup fault
is controlled; it attributes no historical native failure. Actual end-to-end source-main/
Ready/dispatch/cancel proof, original Rust consumer/key/cut binding, producer/Node/VM/
paid/accounting/composed/full verification remain separate owners.

#### Pin response facts to the request admitted at creation

A controlled legacy counterexample found that replacing the public
`CredentialLease.request` with another valid request could pass its current check.
An older `AcceptedStream` retained only the lease identity, so newly created
completion facts then named the replacement request. The response bytes had
never been admitted for that request. Both different-body and equal-byte request
objects need original identity, rather than equivalence or later field lookup.

The lease now pins its original request at creation and refuses any replacement
before key/stdin/response use. The accepted stream also captures that actual
request at admission. Completion reads the stream's checked original request,
never a later mutable lease field. Existing completed facts keep their immutable
original request/body after later lease cleanup. A restored original request can
pass a current check under its unchanged cut; restoration creates no new call,
retry, grant or accounting permission.

The real-file/synthetic-DATA counterexample fails its expected-origin assertion
before repair. Ten response, nine completion and nine credential controls now
pass, including replacement before/after admission and attempted old-stream
rebinding. This proves the repaired primitive association; it does not establish
a historical provider/billing error or attribute any old runtime incident.
Evidence and history are recorded under R1352 in `docs/tasks/PEER-COLLAB.md`.

#### Retain the original per-call source endpoint

The validated original source-input owner adds a separate once-only factory:

```rust
let endpoint = inputs.prepare_source_endpoint().await?;
endpoint.check_local().await?;
assert_eq!(endpoint.monotonic_deadline(), inputs.monotonic_deadline());
let same = inputs.retained_source_endpoint().expect("complete original pair");
assert!(endpoint.is_same_source_endpoint(&same));
// Keep the original guards until the actual later consumer has been joined.
endpoint.finish_child_cleanup().await?;
```

This accepts no ordinal, descriptor, socket, copied Call, deadline, command or
Child. It derives the exact native channel and received Call ordinal/cut from
its original owners, and applies the tighter original budget-call cut. It
claims an actual retained endpoint slot before SQL waits. After current input/
source checks it moves that ordinal's actual producer pair from the original
pool, and retains it on the physical channel before any post-check can fail.
The actual input slot also retains the same terminal pair before later SQL
waits. Failed or canceled preparation cannot reissue the pair or fabricate a
complete alias.

`local_source_endpoint_phase()` reports Unclaimed, Claimed or Held as DATA.
`retained_source_endpoint()` aliases only a completed slot. Local current checks
revalidate the same original input-slot association, actual endpoint and original
cut around SQL waits. Terminal pair/slot state holds no Host/Startup/Node/Child
backreference. There is no raw descriptor getter, stdio conversion, source lease
receive, key read, native consumer launch or dispatch API at this stage.
An actual native pool failure retains its cause on the original channel.
A surviving terminal descriptor observation after root closure grants no new use.

Four focused physical controls pass with real source sockets and reply pipes:
two distinct pairs carry matching bytes both ways, the original pair survives
caller alias loss, repeated claims refuse, wrong/missing ordinals and changed/
widened/expired cuts refuse, a held channel lock returns WouldBlock, and channel
closure prevents new claims while retained physical scopes remain alive. Actual
unpublished-pool refusal preserves the first cause and unissued original pair;
expired terminal checks refuse. Their
fixture uses bounded labels solely to exercise resource retention; it does not
construct an original Ready/received-Call/input owner or fake bootstrap success.
The original Rust source/host custody control also passes and type-checks the
new factory. A successful original Call factory remains unqualified until the
producer and composed owner supply that actual Call. Actual received lease/FD/
request/key matching and the fixed consumer handoff remain separate prerequisites
before source use, fresh grant, provider dispatch or accounting.

#### Hold and close the private credential

Fixture startup uses `inputs.prepare_credential_inputs().await`. System startup
uses `inputs.prepare_system_credential_inputs().await` on its validated original
source inputs. The methods derive the exact path, version and cut from the same
held operator, input and budget. They share one claim and one private cell:

```rust
let credential = inputs.prepare_credential_inputs().await?;
credential.check_local().await?;
let version_label = credential.credential_version(); // nonsecret DATA
assert_eq!(credential.monotonic_deadline(), inputs.monotonic_deadline());
credential.close_credential_inputs()?;
credential.finish_child_cleanup().await?;
```

The selected private file contains a closed named JSON object, for example this
**synthetic fixture value**:

```json
{"version":"v1","kind":"api-key","value":"synthetic-mailbox-only"}
```

Its version must match the actual held provider configuration. The bounded read
accepts at most 1,024 bytes, with an 8–512 byte value from the fixed ASCII
alphabet of letters, digits, `_ . + = / -`. Unknown/duplicate fields, wrong types,
version/kind mismatch, positional arrays and unsafe characters refuse. Private file/final-parent
modes, regular single-link type, owner/ACL, repository volume and exact repeated
held/named identity/bytes use the shared protected reader. A key reflected in the
validated canonical request shadow refuses, including text originally hidden by
JSON ASCII escapes. The original raw request FD/hash/extent remain authoritative.

The actual once claim is stored before SQL waits; actual key guards are retained
before final current waits. Cancellation leaves the same cell, maximum and
immutable first cut retained, without retry/refund authority. The deadline is
the same original source/call minimum and must remain live within the 45-second
physical lease ceiling; a later factory/check never renews it. The sealed
`PreparedMailboxHostCredentialInputs` exposes no key content getter, Clone,
serde or constructor from DATA. Slots retain no strong Host backreference.

`inputs.retained_credential_inputs()` aliases only a complete actual lease,
including one later closed. `local_credential_inputs_phase()` reports
`Unclaimed`, `Claimed`, `Held`, `Closing` or `Closed` DATA. A closed/incomplete
observation constructs no current owner or permission. Explicit close needs no
live admission/cut: it stops continuing checks and new borrows, waits for any
active terminal borrowed scope, takes and drops actual retained key storage,
then reports Closed. Poisoned bookkeeping is recovered only to drop
that storage and still returns an error. Neither raw nor parsed key memory is
claimed to be zeroized.

A guarded native system test uses a synthetic protected key and verifies its
single thread-bound anonymous stdin loan, retained version and original cutoff.
Root cleanup joins the worker and closes the key cell. System consumer start
stays closed until the source preparation is wired. Four protected-file tests
pass, including refusal of the positional shape previously accepted by Rust.
The native fixture expiry case passes. The later fixture case reaches the
original startup cutoff before key acquisition, so fixture revalidation remains
in the integrated verification task.

The private key storage is a separate terminal cell shared with its original
slot. A native borrower acquires its checked, thread-bound scope inside its own
thread and retains the actual file Arc through key use. It holds no storage
mutex during that use. Independent current checks briefly lock stored file
custody and recheck actual file/name/bytes/first cut while the native loan remains
held. This avoids blocking the check needed by a consumer waiting for a grant.
The cell and loan retain no original slot, Host or native-job backreference.

`stop_credential_inputs()` first stops checked new/current key use with a
nonblocking atomic state change. It keeps the actual native loan, stdin and key
storage held. It performs no current SQL/admission check and remains available
for cleanup after expiry or current refusal. The separate close operation stops
admission too, waits on a condition variable for the active native loan, then
retires stored key custody. The native loan drops its actual
file Arc before clearing the active marker, so Closed does not precede that
release. Panic uncertainty stays sticky; actual storage-mutex poison is recovered
only for cleanup and still returns an error. Close from the borrowing thread
returns WouldBlock instead of waiting on itself. Drop that loan before retrying
close. This storage wait never replaces joining native consumer jobs.

The cleanup sequence for a registered original source consumer is explicit:

```rust
credential.stop_credential_inputs(); // Reject checked use; retain actual storage.
consumer.finish_child_cleanup().await?; // Actual root source/native joins and key drain.
// Direct close also refuses key retirement until registered source jobs have joined.
credential.close_credential_inputs()?;
```

Key stop alone does not signal or join a source or retire storage. Coordinated
root cleanup stops the registered source and consumes its actual source/native
handles before closing key storage, including incomplete claims. Successful
original Call/SQL/source-use qualification remains separately required.
An actual native-thread control retains its private key/stdin loan through stop:
current checks refuse, the held underlying key-file guard and stdin FD remain
live, and separate close waits until actual loan return. Both actual threads are
joined before assertions. All nine focused cell/loan controls pass, including the
earlier same-thread close, original expiry, private-slot loss and poison cases.
No timing bound, provider revocation, memory zeroization or original Call grant
is inferred. Those physical controls remain separate from the original native
qualification described next.

The original credential factory now also passes a native Node/fixed-main/pinned
VM/SDK control with a full65,536-byte body and a private synthetic envelope. Its
three cases cover concurrent once claims, complete aliases after handle loss,
policy revoke/restore, cancellation of a current SQLite check, and cancellation
of the initial factory. The incomplete factory retains its claim with no alias
or retry; actual original root cleanup drains that registered cell.

A native borrower holds the checked anonymous stdin and key through the first
cut while the current SQLite check waits. The earlier database-busy refusal
(SQLite code5) is retained when it wins; physical timeout/expiry remain valid
cut refusals. A fresh key check and the still-held loan independently refuse
physical expiry. The actual borrower joins before original root cleanup closes
key storage. A separate successful case checks same-thread close returning
`WouldBlock` while its loan remains live, followed by actual root drain after
loan return. Complete aliases remain historical observations after `Closed`.

Use the same explicit asset environment and canonical Cargo command above with
filter `original_mailbox_credential_factory_borrow_expiry_and_cancellation_keep_custody`.
The control declares30-second startup/15-second Call lifetimes before execution,
within the unchanged30-second startup ceiling. Its currentness faults run at
the credential owner; existing request/input controls retain their own checks.
Initial shorter-fixture and exact SQLite-refusal diagnoses are retained in
`PEER-COLLAB.4.4.6.4.3.4.3.2.2`. These are observed functional controls, not a
timing benchmark. Actual fixed source launch, received leases, per-call grant,
protected response/terminal/usage and full qualification remain separate. No
key-memory zeroization or real credential/provider qualification follows.

An actual held credential adds `prepare_credential_stdin()`, accepting no key,
descriptor, callback, command or replacement cut:

```rust
credential.check_local().await?;
{
    let loan = credential.prepare_credential_stdin()?; // One attempt per cell.
    loan.check()?; // Physical key/cut/closing and actual read-only pipe flags.
    // The later registered fixed consumer must retain this loan through cleanup.
} // Private reader closes before the native key loan returns.
credential.close_credential_inputs()?;
```

The sealed `PreparedMailboxHostCredentialStdin` has public checks only, with no
key bytes, FD getter, Clone, serialization or DATA constructor. Its fixed private
pipe contains the existing bounded curl header syntax for the already validated
8–512 byte ASCII key. Nonblocking writes refuse an unexpected full pipe; its
writer closes before return, and actual key/file/cut/closing checks run before
and after preparation. The private native factory can use the same terminal cell
without retaining an original slot. Preparation claims once before checks/I/O;
duplicate or failed attempts never reset it or cancel the first successful loan.
A surviving loan must end before final key retirement. No pipe, metadata check
or loan supplies original Node/source admission, consumer use or paid permission.

The original credential also owns a once-claimed consumer source closure:

```rust
let observed_count = credential.prepare_consumer_sources().await?;
credential.check_consumer_sources().await?;
// Count is DATA. No environment, Child, Ready, grant or dispatch is produced.
```

The no-argument factory derives its fixed main, repository root and tighter cut
from the actual original inputs. It registers its claim before SQL waits, keeps
opened native guards on the original credential slot before the final wait, and
rechecks credential/input/root/cut afterward. Losing or canceling a caller leaves
that same claim and any opened files retained; it cannot issue a second claim.
The independent check requires the completed original claim and rechecks after
its own await. No storage mutex spans a wait. Terminal source guards contain no
Host, key or native-job backreference.

The fixed Rust source-custody guard embeds the closed, build-generated
`mailbox_source_worker_sources.json` contract for the actual
`harness_mailbox_source_worker.py` import closure:50 files/370,527 bytes and the
same317-entry search namespace. At the static-review migration, the preparation
record contains107 files/995,899 bytes. Their49 shared files retain identical hashes; the source
main is its one distinct input, and58 preparation-only inputs fall outside its import
walk. Native fixed constructors reject substituting either record for the other;
they accept no caller record/entrypoint. Complete byte/hash checks, read-only/
CLOEXEC descriptors, same-volume/name/stamp/ACL checks and namespace pinning use
the existing physical guard. The required static checker now derives both
comparisons from authored review markers and Git sources, independently of the
JSON outputs. The build generator validates those same reviews before encoding
either fixed compiled contract under Cargo's ignored output directory. It keeps
the two entrypoints and scopes distinct, refuses unreviewed source/namespace or
selector drift, and requires complete Git provenance. The old `.doctrine/` JSON
paths are unnecessary for compilation. Static review and build generation grant
no runtime authority or new qualification.

Seven source-record controls and five focused native source-guard tests pass,
including actual installed main custody, expired cuts, record substitution and
the existing replacement/permissions/namespace/descriptor falsifiers. The
original-input methods now also pass the actual native credential control:
all50 files and the fixed untouched environment/builder prepare under that same
original key/input/cut. Repeated source and environment preparation refuse
without another claim; no source child is started. Profile, program and
qualification identifiers remain unchanged. Environment/builder,
registered source/native jobs and key retirement are described below. Clock/eight
leases/Ready and current grant/producer/VM/composed/full proof remain later.

The native source control now has a distinct fixed three-role bootstrap. Its
creator owns the original checked control read/write pair; the sealed key-stdin
loan publishes its actual anonymous reader as the third role, with checks before
and after. No public header/FD getter, configurable role list, callback or task
selector is added. Exact `RB-MAILBOX-SOURCE-PIPES-1` publication claims once,
sends rights only with the first successful byte and ends the bootstrap write
direction. The existing generic two-pipe prefix stays unchanged. Directional
reads/cancellation retain the original pinned descriptors through consumer join.

A focused native test launches the unchanged actual source main with its private
environment and50-file source guard. After receiving the three real roles it
emits exact `RB-MAILBOX-SOURCE-CLOCK-1` newline. The generic two-role bootstrap
produces no source clock and refuses; duplicate three-role publication refuses.
The original EOF/direct source wait completes before actual key loan/source file
retirement in both cases. Both source statuses are1 because no preparation frame/
Call/capsule follows; the private reply is empty. The existing reviewed spawn
helper puts the actual Child in its owner slot before dropping the builder or
performing later checks. This proves physical role/clock/refusal custody; it
supplies no original Node, current source grant, provider use or unused/refund
credit. Terminal source/native job registration and original cleanup are described
below.

The same source creator now derives an independent stop handle. It shares the
original open marker, writer syscall lock and bootstrap socket's once-only
write stop. It neither clones FDs nor creates a new pair, and holds no reader,
key, source object, Host or native job. Dropping a stop alias does not stop work.
Cancel marks that original channel closed, ends its original bootstrap write
direction and takes its original writer under the same brief syscall lock.
Reader ownership stays with the publisher through actual I/O/thread joins.

A native test pauses the publisher while it owns mutable source control and its
actual key/stdin loan. Original key stop and the independent channel stop cause
the real fixed source to exit1; its direct wait completes **before publisher
release**, with actual loan/header/file storage still held. Only then does the
test release and join the publisher and close key storage. The private reply is
empty. Both this test and the existing native clock/refusal proof pass, as do the
six existing pipe/cache controls. Stop is a signal, not a Child/reader/job join or
known-unused/refund proof. Original registry/root recovery and the terminal
process/native start-wait job are described below. Both source records and qualification identifiers stay
unchanged; five reviewed Rust hashes change in the470 selected premises.

The terminal source builder is now opaque. It retains its actual fixed environment
and command, and hands the original endpoint to source stdout/stderr exactly once
under the same immutable cut. The process retains the actual Child before dropping
the builder or performing publication checks. Its independent stop remains usable
while the native thread publishes control or waits for that Child. There is no
caller command, descriptor list, Child, PID or job constructor at this boundary.

The fixed native job acquires the actual key/stdin loan on its own thread and holds
it through source publication and direct wait. It retains the environment, original
endpoint and50-file source guard throughout. Closing registration prevents a late
start; cleanup stops original key admission and the channel, retains a native
process drain before awaiting, and consumes both actual native handles. First preparation/start/stop errors live on the retained
process before cleanup can suspend, preserving the same error object across repeated
cleanup. Terminal guards and the thread contain no original Host/root/slot backref.

For example, the focused physical fixture starts that fixed job, receives the
actual source clock once, and drops its caller alias while a retained owner keeps
the job alive. Original EOF then yields source status1 because no preparation frame
was sent. Only after direct source wait and native-thread join does key storage
close; releasing the retained owner leaves no ownership cycle. Other controls
reject a duplicate start/clock/endpoint handoff, a foreign cut, and a start after
cleanup. A stopped-before-start error remains the same original object after
confirmed no-child cleanup. All four controls pass. This fixture uses an actual
physical pair, not an original prepared Call. Original registry/root recovery
is described below; successful Call/Node/grant,
provider/VM/composed/full qualification remain separate. Both source records stay
unchanged; the selected premise set grows from470 to472 with two native modules
and eight reviewed Rust hash changes, without renewing qualification identifiers.

Cleanup now registers its fixed native drain before its first await. That thread
retains the same process/files/key guards, with no original root or job-registry
backreference. A canceled cleanup future leaves both actual native handles in
the same owner. Another cleanup consumes them; it cannot reopen key admission,
restart the source or replace the first cause. Final exclusive drop also stops
admission/EOF and consumes both handles before releasing terminal guards.

Two controlled pauses exercise this ordering. After actual source EOF/status1,
the first test keeps the native thread and actual key loan paused. Dropping the
cleanup future leaves key storage held and admission closed; recovery remains
pending until release, then consumes both handles before closing storage. The
second pauses before source start and poisons the original writer lock. The actual
stop error is retained before the first future suspends. After cancellation and
release, the later start refusal cannot replace that same error object; no Child
was created. The pause and poison hooks exist only in the test build.

An owned exceptional-path defect was also reproduced: a panic after actual source
publication returned the key loan before direct Child wait. The native operation
now catches that unwind inside its acquiring loan scope, retains the first
failure, stops/drains the actual source, then resumes the original panic payload
for the native job to retain. The same counterexample now observes source1 already
joined when the native loan returns. Credential bookkeeping remains conservatively
uncertain after panic: storage drains, but credential close reports failure. That
does not become a successful call or unused/refund proof. All seven source-job
controls pass, including the original four. Four Rust hashes change in the472
selected premises; both source records and qualification identifiers stay fixed.
This qualifies the physical native cleanup paths exercised here. Original root
recovery is described below; actual Call/Node integration remains later.

The original credential slot now allocates its source-job registry with the
**same actual key cell**, before credential preparation's first SQL wait. An opaque
nonclone claim marks that registry once before later waits. Losing an incomplete
claim cannot issue another. Only the claim can construct the fixed source jobs;
the registry retains their actual owner or first construction error before the
caller can start or wait. It has no operation for storing a supplied Child/job or
selecting another key. Native jobs still capture only terminal process/files/key
guards, with no registry/root/slot backreference.

Closing the registry stops key admission and original source registration/EOF
without waiting for a native loan. Cleanup clones the retained actual job owner
under a brief lock, drops that lock, then consumes its native handles. Canceled
cleanup leaves those same owners and first cause available. A failed construction
remains the same error object on duplicate claim and repeated cleanup. An
incomplete or late claim creates no Child; that is a cleanup fact and grants no
unused/refund permission. Registry destruction requests stop; the retained job
owner and any internal aliases continue to own their actual handles/guards.
Coordinated root cleanup now joins them before closing key storage, as described
below.

Four focused registry controls pass. The actual `CredentialSlot` fixture retains
its source job after caller alias loss, drops cleanup while the actual native
thread/key loan is paused after source1/direct wait, and recovers both joins before
storage closes. Final weak references show no slot/job cycle. Other cases cover
lost claims, actual foreign-cut construction failure with identical retained
error, and preparation arriving after registration closes. Seven affected native
job controls and the existing slot-loss/key-storage control also pass. This uses
real physical source resources with a test-constructed credential slot; it does
not establish original prepared Call/Node admission. Public consumer
binding/clock/leases/current grant/producer and composed/full proof remain later.
One registry module and three Rust hashes move the selected premise set from472
to473; both fixed source records and qualification identifiers remain unchanged.

Original attachment cleanup now reaches retained credentials directly through its
clock/input/Ready/Call/request/input slots. While closing child registration, it
stops **all** retained source registries and key admission and requests original
source EOF before the first native await. This also reaches incomplete claims;
it requires no live work cut, completed credential alias or newly prepared Call.

After existing Call readers join, cleanup drains every retained source job before
retiring any key cell. It checks actual native handle consumption and direct-source
wait status across the whole retained set first. An unconfirmed source join keeps
all key storage held. A stop flag, source exit alone or completed caller future
cannot stand in for these joins. Root Joined DATA now also requires source-handle
drain and key-cell closure. Errors remain errors after confirmed drain; Joined
does not grant successful preparation, Call output, unused credit or a refund.

Use the same original attachment to recover canceled cleanup:

```rust
host.finish_local_startup_cleanup().await?;
// The same method recovers retained handles after an earlier future was dropped.
// Cleanup outcome and Joined DATA do not grant source/provider use or credit.
```

Direct `credential.close_credential_inputs()` also requests source/key stop. If
actual source jobs are not yet joined, it returns `WouldBlock` with storage held.
The coordinated cleanup above consumes those jobs before key retirement. Manual
key/stdin borrowers must still return their actual loan; same-thread close keeps
its existing refusal. Cleanup never renews a cut or creates a new source claim.

Three focused controls pass at the credential interface used by root traversal.
An incomplete typed slot with an unstarted source builder cannot close storage
until its native no-child drain is consumed. An actual source exits1 while its
native thread/key loan stays paused; dropping the join future and attempting direct
close leaves storage held, then recovery joins both handles before closing it.
An actual publication panic retains the same underlying error object through
native drain, credential close and repeated cleanup; key uncertainty stays sticky
and storage drains without converting failure to success. The existing original
host control also passes, including canceled real startup/input writes, incomplete
SQL-blocked source claims and retained cuts/holds. These prove the exercised
physical interfaces and existing original-host recovery path. The successful
original source startup/clock is now exercised by the native control below;
preparation/lease Ready/grant/composed/full verification remains separately owned.
That component change reviewed ten Rust hashes in the then473 selected premises;
both fixed source records and qualification identifiers stayed unchanged.

The fixed native source job now retains a distinct startup outcome after actual
control publication and environment/endpoint rechecks, before direct source wait.
Its observer can return while the actual Child and acquiring native key/stdin loan
remain held. Waiting for startup therefore does not wait for the whole source
lifetime or release its guards. This event is physical DATA: it does not consume
the separate source clock or grant loaded-source/Call/provider permission.

Dropping that observer future leaves the same native handle and retained result.
Recovery observes the same publication; it cannot start a second job or renew a
cut. Waiting before native registration refuses without consuming a start. First
key-preparation/start failures remain the same original error object through
repeated observation and cleanup, even when no startup outcome could be written.
The existing cancellation-safe native wait preserves any actual early panic
payload. If the original cut expires first, observation records that timeout and
requests original admission/EOF stop; later native refusal cannot replace it.

Four focused startup controls pass. Actual publication is observed while the key
loan/source Child remain held, and the actual source clock is then read separately.
A canceled observer recovers after a paused native borrower is released. Stopped
key preparation and stopped source start preserve their first errors without a
Child. Expiry at the immutable first cut retains the actual native loan/storage
until release and join, creates no late Child, and keeps the same timeout object.
The seven affected source-job/cleanup/panic controls also pass. These are physical
native controls. The original bound credential/endpoint constructor and clock
now also pass the native control below; preparation/leases/Ready and original
grant/producer/composed/full proof remain separately owned. That startup component
change reviewed three Rust hashes in the then473 selected premises; both fixed
source records and qualification identifiers stayed unchanged.

The six directly affected two-pipe controls pass as well. An owned test-instrument
P2 was reproduced while checking that bank: its old `-I -B -S` probe could read
adjacent stale bytecode. A disposable timestamp-valid cache returned VALUE1 after
source changed to2 at the same length/mtime. The durable native counterexample
failed, then passed after the probe gained a fresh private empty `-X` lookup held
through the actual child join. The lookup remains empty; no existing/global cache
is deleted. The actual product source main already had a fresh prefix. This fix
attributes no historical runtime/incident cause. Both source records remain
unchanged; seven reviewed Rust hashes change in the470 selected premises without
renewing qualification identifiers.

The environment preparation stage retains the actual fixed environment
and untouched builder on that same original source claim:

```rust
credential.prepare_consumer_sources().await?; // Once per actual credential.
credential.prepare_consumer_environment().await?;
credential.check_consumer_environment().await?;
// Still no native Child, source clock, Ready, grant or dispatch.
```

The original credential now also has a no-argument consumer constructor. It
derives the endpoint from that **same original input slot** and consumes its
retained fixed builder. It accepts no supplied endpoint alias, key, descriptor,
Child, command or cut. The constructor claims its original registry before SQL
waits, retains actual jobs before start/startup observation, and rechecks original
inputs/current resources after waits before publishing a sealed consumer handle.
The handle keeps original custody; native threads still capture terminal guards
without original Host/root/slot references.

The constructor sequence below requires inputs from a real original received
Call. Native focused qualification now reaches actual preparation, the eight
received leases and Ready with optimized Rust. Fresh source admission/Dispatch
and composed completion remain pending; this is not a qualified end-to-end example:

```rust
let credential = inputs.prepare_credential_inputs().await?;
let _endpoint = inputs.prepare_source_endpoint().await?;
credential.prepare_consumer_sources().await?;
credential.prepare_consumer_environment().await?;
let consumer = credential.prepare_consumer().await?;
consumer.check_local().await?;
consumer.receive_clock().await?;
let _preparation_data = consumer.preparation_frame().await?; // Optional DATA inspection.
consumer.send_preparation().await?; // Derives fresh DATA; accepts no frame argument.
consumer.bind_work_certificate().await?; // Existing fixed work file, original selected bytes.
consumer.check_work_certificate().await?;
consumer.prepare_input_files().await?; // Original once claim before SQL waits.
consumer.check_input_files().await?;
// Requires the actual original publisher's export on its opposite endpoint.
consumer.receive_ready().await?; // Retains native reader/files before SQL waits.
consumer.check_ready().await?;
node.publish_mailbox_source_dispatch(&consumer).await?; // Same original Node; fresh CheckStart.
consumer.check_source_dispatch().await?; // As-of custody, no renewed server authorization.
// Selected original preparation/Ready/admission controls pass; response/terminal proof is separate.
```

An explicit native original-owner control now runs the first part of this
sequence with the actual pinned VM/SDK and fixed source main. It derives the
endpoint from the original received full-body Call, drops its caller handle,
and constructs the source from the retained endpoint, selected synthetic key,
all50 fixed source files and untouched builder. The actual native source takes
that credential's first stdin loan and publishes the three startup roles. The
completed consumer survives caller handle loss, receives its actual clock once,
and preserves the first effective cut; repeated endpoint/constructor/clock
claims refuse. No deadline is renewed.

A second original-owner case holds the SQLite writer while the consumer
constructor is pending, then drops the observer. The source registry stays
claimed, no native source job was constructed, no completed consumer alias is
available, and retry refuses. In both cases original root cleanup consumes its
registered native handles and direct waits before closing the key cell. The
positive source's actual native source/clock/drain handles are consumed and its
direct exit1 is retained; the worker's native cleanup and direct exit1 are also
observed. Exit1 follows stopping before source preparation and supplies no
successful work, usage or refund evidence.

Those startup-only cases qualify original startup/header/clock custody with
controlled central HTTP and real SQLite. They do not qualify source-key value
consumption, preparation or lease Ready; the subsequent control below exercises
those stages. Later sections record selected original admission and synthetic
TLS controls; protected response, terminal reception, real issuer/provider
accounting and full feature verification remain separate. The synthetic key remains private; no raw key,
descriptor, process or replacement owner is supplied to the constructor.

A subsequent original-owner control now passes actual preparation, selected work
certificate binding, all eight retained input files and the publisher-to-source
eight-lease handoff. The unchanged source main matches its actual received
capsule, consumes the original anonymous synthetic key header, qualifies its
retained provider executable through a joined version query, and publishes
Ready. The original Rust consumer receives that actual frame and rechecks its
current files/key/budget/cut. It supplies no frame, key, FD or replacement owner.

This complete control requires optimized Rust (`cargo test --release`) and fresh
RAM admission. The unoptimized attempts retain an exact `BrokenPipe` during
preparation with less than two seconds left on the first cut. The optimized
control keeps every production check, full65536-byte body, pinned VM/SDK,
startup30s/Call15s and source bootstrap5s; its positive Ready/current check has
12122ms remaining. The comparison establishes the exercised optimized path, not
the unobserved inner Python cause of either earlier refusal or a performance
benchmark. No clock or cap is renewed to obtain a pass.

A second case cancels `receive_ready()` while its current SQLite check is
blocked. Its actual native reader and complete input guards were registered
before that wait. The caller cannot retry the spent read or use received bytes
to complete original Ready custody; `check_ready()` refuses incomplete custody.
Original root cleanup consumes source/preparation/Ready/drain and worker jobs,
then closes key storage. Both prepared sources' direct waits return0 on parent
EOF; the workers return1 when stopped before an answer. The earlier startup-only
source still returns1. These stage-specific statuses supply no work completion,
usage, unused-spend or refund evidence.

Reproduce only after admitting one material job with adequate host headroom:

```bash
REASONBRAID_NATIVE_MAILBOX_ARTIFACTS=target/harness-gateway-probes/guest-composite/f7fa13e6ec564b42b6b6b700e6268427 \
REASONBRAID_NATIVE_GUEST_ASSETS=target/harness-gateway-probes/assets \
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=4 \
python3 -B scripts/project_env.py cargo test --release --locked -j1 \
  -p reasonbraid-node --lib \
  original_mailbox_source_preparation_ready_and_canceled_observer_keep_custody \
  -- --ignored --nocapture --test-threads=1
```

The final focused Ready run passes both cases and retains its original
`rust-objcopy` stripping-loader warnings. The subsequent repository-local repair
now adds the selected macOS toolchain's runtime library directory to Cargo's
loader fallback. A cold native build and actual debug-section removal pass;
the shared toolchain remains read-only and stripping remains enabled. Only the
unchanged `local_directory` helper is imported by the fixed worker/source paths;
reviewed source records update that shared module's hash/bytes without renewing
runtime qualification. Old artifacts/warnings remain evidence. This does not
turn either focused result into full verification. The certificate is synthetic header-only DATA, not
X.509/TLS qualification. Ready still grants no source use or provider POST.
Independent original Node/SQL/server admission and synthetic TLS controls are
described below; protected response and original completion agreement remain separate.

A terminal Rust file-set owner now retains the complete physical input set:
work directory, request, bound work certificate, original provider profile,
profile directory, credential directory, provider attempts and repository root.
It keeps the actual request, certificate and operator owners alive together,
checks the same configured attempts, and validates private named directories
against held descriptors. Equal-byte file replacements, replaced directories,
links, nested repositories, changed permissions and inheritable descriptors
refuse. Checked metadata follows that fixed order; it supplies no descriptors,
received-capsule custody, key material or permission.

Four focused physical controls pass, including an independent comparison with
each actual named object and retained-owner release after alias loss. The
no-argument `prepare_input_files()` now claims this set on the original bound
certificate before SQL waits. Constructed files and the selected certificate stay
retained before final waits; only current original checks complete the claim.
A canceled or failed claim cannot be reissued. `check_input_files()` requires that
completed original custody and rechecks current key, source, pair and first cut.
The terminal file owner has no reference back to the original Host or job registry.

Two new terminal controls and four affected certificate controls pass; both
original methods compile. These checks establish resource binding and retention,
including refusal of a same-byte replacement of the selected certificate. Those
component controls do not establish an original Call or canceled SQL factory
execution. The subsequent original-owner control above now covers the actual
producer-backed input-file and Ready association; canceled file construction
and broader composed faults remain separately owned.
The physical source control now has a bounded, once-only Ready reader. It reads
the four-byte length before allocating at most4096 bytes, requires the closed
protocol5 Ready shape, matches every original captured Call label and requires
the declared2MiB response ceiling. Failed and expired reads also consume the
attempt; another call cannot restart its cut. Both Ready and Call `kind` fields
require JSON strings with exact literal values. An object containing the same
variant name and null is refused, matching the Python producer's grammar.

Three native physical controls pass. The actual Python encoder sends a valid
frame one byte at a time; malformed/foreign frames, length bounds, truncation,
EOF, expiry and duplicate reads refuse. The test uses private generic control
pipes and joins every actual child with a fresh empty Python bytecode lookup.
It does not run the source main or the original Ready factory.

The original consumer now also has no-argument `receive_ready()` and
`check_ready()` methods. The receive method registers its native reader and
complete terminal file guards before SQL/caller waits. It derives Call labels
from the original received Call, checks actual completed preparation and input
custody, and publishes completion only after read/join and current original
checks. Dropping the observer keeps the same job and first outcome. No supplied
Ready, frame, key, descriptor, Call label or renewed cut can complete this stage.
Ready remains preparation DATA; it grants no source use or dispatch.

The private physical control can also derive and send a bounded protocol5
Dispatch from an actual parsed Ready. It preserves that Ready's complete Call
and exact2MiB response ceiling. The first write attempt is spent before checks;
expiry or a stopped pipe refuses without bytes and cannot be retried with a
later cut. Two native controls pass against the existing independent Python
parser, alongside the three affected Ready controls, with actual pipe peers
joined and their private bytecode lookup empty.

The Node's same-original publication method reaches this transport after fresh
central/local checks. Its retained native writer derives the exact input set
and Call from the same completed Ready job and
uses that source process's actual retained Ready and immutable cut. The actual
native handle is stored before registration releases I/O. Only terminal file,
source, key, pair and captured channel-lease guards enter the native closure;
it retains no original Host, slot or registry reference.

Current guards run after retry waits before each write and after publication.
The cut is checked again after guards and immediately before the syscall; a
guard cannot extend the write window. Full checks run outside the short pipe
writer lock. Actual pipe backpressure and cut-crossing controls pass: a changed
guard refuses before any Dispatch bytes, and a later attempt cannot retry.
A local completed-write flag still proves no non-delivery if a later check fails.

An actual original-owner admission control now passes three refusal/cancellation
cases after the pinned VM/SDK has produced its full-body Call and the original
source has reached producer-backed Ready. Each case first refuses a different
actual Node with the same visible node/token/epoch/command labels, before the
original source claim is spent. The correct Node still creates its own claim;
Ready and the earlier execution check supply no source permission.

Two cases make a fresh fourth controlled central check after original local
preparation, foreign preparation and execution admission. A fresh `not_found`
retains `SourceDispatchRefused`; a fresh `start_checked` followed by local policy
revocation retains the actual budget refusal. Neither constructs a native
Dispatch writer or writes Dispatch. Repeated publication returns
`SourceDispatchClaimed`; current inspection returns the same original failure.
This is a controlled central HTTP result with real SQLite, not real issuer/PG
authorization qualification.

The third case holds SQLite while the original publication's first current
check is pending, then drops the observer. The once claim remains spent, the
central-check count stays at three, and there is no source metadata, first
failure, native writer or Dispatch. `check_source_dispatch()` refuses incomplete
custody. Cancellation cannot turn received Ready or old execution metadata into
a new grant.

Actual root cleanup consumes source/clock/preparation/Ready/drain and worker
jobs before closing the original key cell. Refusal causes remain the same
original error objects afterward; the root reports their I/O failure while
still reaching Joined. The canceled claim stays incomplete without an invented
failure. Prepared source EOF returns0 and stopped workers return1 in all three
cases. Complete original/foreign holds and per-call maxima remain, with zero
reports; no unused work, settlement or refund follows.

Two more original-owner cases exercise the captured exchange's final lease
fence. The controlled server receives the fresh fourth CheckStart under the
original token and epoch, then changes either the same Node's token at epoch 7
or its epoch from 7 to 8 while keeping the token. Its successful response still
carries the captured labels. The actual exchange refuses `SessionChanged`;
no source metadata is accepted and no native Dispatch writer starts or writes.
Restoring the fixture lease preserves the same first original error and spent
claim. Cleanup still joins the source and worker jobs before key Closed, with
full original/foreign holds and zero reports. These are exchange-boundary
controls. The later native-write boundary is exercised separately below.

A further original-owner control keeps the same actual publication future
actively polled while a SQLite writer holds its first current check. Only this
case declares a valid five-second Call lifetime when creating the original
startup; other source cases retain fifteen seconds. The shorter initial value
lets the actual wait cross the first cutoff before SQLite's five-second busy
timeout. No received deadline is replaced or renewed.

The operation remains pending until 21 ms after that immutable cutoff. Only
then does the control release SQLite. Publication retains the physical Call's
`TimedOut` as its first failure; a fresh original request check reports
`Expired` without replacing that earlier error. The claim stays spent, the
central-check count stays at three, and no source metadata, native writer or
Dispatch is created. Root cleanup joins the actual source (exit1), worker
(exit1) and other original jobs before key Closed. Complete original/foreign
holds and maxima remain, with zero reports. This selected SQL-wait proof grants
no transport, completion, usage or refund authority.

Two additional original-owner cases accept the fresh fourth `StartChecked`
and retain the actual native writer before pausing it ahead of its first write
guards. Only then does the control replace the original token at epoch7, or
advance epoch7 to8 with the token unchanged. The actual native guard refuses
`PermissionDenied` with inner `SessionChanged`; the writer is joined without
Dispatch bytes. Accepted metadata remains inspection DATA. Restoring the
fixture lease cannot replace the first original error or recreate the spent
claim. Source exit0, worker exit1 and the other original native joins precede
key Closed; complete original/foreign holds and zero reports remain.

An original-owner pre-write observer-loss control also passes. It accepts the
fresh `StartChecked`, observes actual native registration, then drops the
publication future while the writer is paused before its guards. The claim
stays spent and incomplete, with no first failure yet. A subsequent fixture
lease replacement supplies this run's native `PermissionDenied` with inner
`SessionChanged`, retained even though the publication observer is gone.

The control then drops an actual original child-cleanup observer while the
source and drain are joined but the writer remains paused. The key loan has
returned, actual key storage remains held, and attempting the original slot's
close returns `WouldBlock`. Releasing the writer lets the same cleanup recover
its joins; the original root reaches Joined and key Closed with the same first
error, full holds and zero reports. No Dispatch is written. Cancellation alone
establishes no non-delivery or refund; the later lease replacement supplies
this refusal.

These selected controls exercise negative admission. A separate
original-owner positive control now passes:
`original_mailbox_source_fresh_dispatch_reaches_tls_and_cancels_before_response`.
It retains the real TLS child and fresh private empty lookup before startup,
uses the valid selected CA and OS port, and arms only after the original source
reaches Ready with its eight received leases. The actual received VM request
is copied solely as diagnostic expected DATA. A different actual Node refuses
before claim; the original Node makes the fresh fourth controlled CheckStart,
joins its actual native Dispatch writer, passes current inspection and refuses
another publication. One TLS1.3 POST carries the exact original request (489,416 bytes), including
the complete 65,536-byte body, synthetic authorization, Host, path and Content-Type.

Original root cleanup runs while the fixture response stays held. The test
observes the source's actual direct wait with exit code 1 before fixture EOF
releases that response; a 500 ms observation bound extends neither the product cut nor the
fixture's one-second hold. The root consumes all source/clock/preparation/Ready/
Dispatch/drain and worker jobs before key Closed. Complete original/foreign
holds and per-call maxima remain, with zero reports. The private source trace
records the closed original startup guard after native use. It does not report
successful response publication.

In this run the fixture writes one response after the source has exited and
EOF releases its hold. That socket-write counter establishes no client
acceptance, answer or completion. This selected proof covers actual original
synthetic transport and held stop, with controlled central HTTP and real
SQLite. It qualifies no real provider/issuer/PG, response/answer/terminal,
usage/refund or public selection. Detailed actual receipts and readback are in
`PEER-COLLAB.4.4.6.4.3.4.3.3.3.2.2.2`.

A separate original-owner post-write observer-loss control now passes. It owns
the same valid TLS fixture before startup/key creation, accepts the fresh fourth
`StartChecked`, then pauses the actual registered writer after Dispatch bytes
and its write guards. Dropping the publication future leaves the original
claim spent and incomplete, with no invented first error. The exact original
TLS1.3 POST still arrives; native bytes cannot finish the lost publication.

While the fixture holds its response, actual original child cleanup observes
source exit1 and joined drain, with the native writer still held. The key loan
has returned but storage remains; actual slot close refuses `WouldBlock`.
The cleanup observer is dropped, then the writer and fixture are released.
The same original jobs are recovered and joined before key Closed. After root
cleanup, `check_source_dispatch()` still returns `SourceDispatchIncomplete`;
full original/foreign holds and zero reports remain. In this run the fixture
writes one response after the source has joined and EOF releases its hold;
that counter establishes no client acceptance or completion.

| Observation in the post-write loss control | What it establishes |
| --- | --- |
| Native writer joined with Dispatch written | Actual native I/O occurred. |
| Exact TLS POST arrived | The original request reached the fixture. |
| Original publication remains incomplete | Written bytes do not reconstruct the lost publication. |
| All original jobs joined and key Closed | Cleanup completed; full holds still represent uncertainty. |

The required selected source startup, Ready and admission controls are now
complete. Protected response/agreement, terminal accounting, full verification
and public selection remain separately owned. No usage or refund follows from
these native transport and cleanup observations.

The positive-boundary fixture now has an owned isolated test CLI at
`scripts/tests/mailbox_source_tls_fixture.py`. It creates a private synthetic TLS
certificate and listener before the VM request exists, then reports the selected
port and repository-relative certificate. It uses only the fixed synthetic
server expectation `synthetic-mailbox-only`; it never reads the selected provider
credential file. Production credential validation/read/loan still belongs to
the original source path.

Its parent-side protocol is deliberately small:

1. Retain the actual child and a fresh private empty Python lookup until join.
   Launch with `-I -B -S` and explicit `-X pycache_prefix`; the CLI refuses an
   absent/nonempty lookup before importing project helpers.
2. Read `ready`, capture the actual VM request, and write that exact diagnostic
   DATA to private `expected-request.json` beneath the same fixture root.
3. Send one `A` and read `armed`. Fresh original Node admission remains a
   separate obligation; the fixture creates no request/source/grant owner.
4. The fixture independently checks the actual TLS1.3 POST, host/path/body/auth
   and reports `post_arrived`. Its existing one-second response hold stays in
   place until original stdin EOF releases it. Armed arrival has a three-second
   bound and also observes EOF.
5. Read the sanitized `stopped` observation and consume the actual child wait.
   The server joins its threads and closes the listener; raw expected bytes,
   TLS material and structured state stay private under the fixture root.

Six native fixture controls pass: full65536-byte diagnostic body over actual
TLS1.3 with a held response/EOF release, EOF before arm and during arrival,
wrong arm, mismatched actual body, and missing/nonempty lookup refusal. They
also check exact child statuses, empty lookup after joins, private certificate,
retained state and refusal of a new connection after listener closure. These
are fixture-client controls, not an original VM/Node source-grant pass.

```bash
python3 -B scripts/project_env.py python3 -B scripts/check_script_controls.py \
  --run test_mailbox_source_tls_fixture.py
```

The separate existing Rust `TlsFixture` launcher now also passes an explicit
`-X pycache_prefix` with `-I -B -S`. Each invocation owns a newly created private
empty directory under `target/tls-fixture-python-lookup/`, with the directory
guard held until the exact child has joined on explicit finish or Drop. Normal
successful cleanup then removes that invocation's lookup; existing caches stay
intact. The same fixed helper and all its existing mode arguments are preserved.

A retained native counterexample confirms why `-B` alone is insufficient: after
same-length source/mtime restoration, the old flags read adjacent stale bytecode;
a fresh private `-X` lookup reads the new source and remains empty. No historical
TLS outcome is attributed to this risk. The selected Rust fixture control passes with
two real synthetic listeners without a VM or POST, checks distinct private empty
lookups before/after readiness and through explicit finish, then checks lookup
removal and listener closure after explicit finish and Drop. Its native runtime
result is recorded in `PEER-COLLAB.4.4.6.4.3.4.3.3.3.2.3`; this repair does not
qualify legacy TLS modes anew. Original positive Dispatch integration remains
required under sibling2.

Root cleanup now consumes the actual Dispatch handle along with all other
source/reader jobs before key storage retires. Dropping a writer observer or
cleanup future keeps the same native job and first cause. Closed registration
starts no writer; missing Ready spends the claim and retains its first refusal.

Three focused native-job controls pass. The unchanged fixed source receives the
actual physical eight-file capsule and anonymous header, validates the complete
typed mailbox request and emits Ready after its runtime version query. One
control publishes Dispatch and joins the actual source, publisher and native
jobs before key close. A second replaces the captured channel lease after job
registration, cancels the observer and observes PermissionDenied before any
write. Source EOF/direct wait and key-loan release finish while the writer is
still paused; direct close keeps storage held until that actual writer joins.
The exact first cause survives repeated observation and cleanup. The third
control covers missing Ready and closed registration. The seven affected
pipe/Ready controls and two existing Ready-reader cleanup controls pass too.

The two controls needing the pinned provider runtime are explicit native opt-in.
On an admitted host with curl8.22.0/OpenSSL3.6.4, run:

```bash
python3 -B scripts/project_env.py cargo test -p reasonbraid-node --lib mailbox_dispatch_job_ --jobs 1 -- --include-ignored --test-threads=1
```

These controls use physical typed input/key/source slots and a controlled channel
lease. They issue no central admission request and qualify no original Node/SQL
grant. A reserved non-listening loopback port admits no HTTP peer; consumed
source exit1 after publication/cleanup and source exit0 after revoked/no-write
EOF supply no completion or known-unused proof. Every actual child and native
handle is joined. Each child uses a fresh private Python lookup, and the publisher
lookup stays empty through its join. Parsed Ready, physical bytes and local
flags grant no provider, VM, paid, accounting or refund authority. Original
producer/execution, composed and full proof remain separate.

The original admission/publication API is now implemented and typechecked.
`node.publish_mailbox_source_dispatch(&consumer)` accepts only that same
original consumer. Another Node refuses before consuming its claim. The actual
original input slot retains the once claim before SQL or network waits. It
derives command, tenant and recipient from the original command, captures the
current channel pin, sends a fresh CheckStart and retains the actual reply.
Caller-supplied metadata, Ready, labels, channel, key, descriptors or a new cut
cannot enter this API.

Current original Ready/input/key/budget/pair/source/cut checks surround waits
and native publication. The registered writer and its resources stay retained
if the observer is dropped. A successful return describes one completed local
publication after actual writer join and final current checks; it is not a
portable permit for another source or later use. An operation failure freezes
its exact first cause and stops further key/source admission without retiring
storage before actual jobs join.

The consumer exposes retained inspection and an as-of check:

```rust
let check_data = consumer.source_dispatch_server_check_data(); // Actual reply DATA, including refusal.
let first_failure = consumer.source_dispatch_failure();       // Same retained Arc, if any.
consumer.check_source_dispatch().await?;                      // Requires completed original publication.
consumer.finish_child_cleanup().await?;                      // Recovery uses the same root-owned jobs.
```

The check does not renew server authorization, and a later closing refusal does
not rewrite the original publication's history. Failed operations return
`MailboxHostError::SourceDispatchFailed`; its error source and the retained
failure accessor preserve the original cause through cleanup. A spent claim
returns `SourceDispatchClaimed`; incomplete prerequisites and a refused fresh
check remain distinct causes. Metadata inspection cannot complete the claim.

Three focused terminal claim/resource controls pass, and the five affected
file/certificate controls remain green. Lost aliases retain the same actual job
owner without a cycle, foreign jobs refuse, and the exact first refusal survives
later errors and native cleanup. Copied StartChecked DATA plus a current
controlled channel pin still cannot produce missing native Ready: the writer
refuses, no Child or publication appears, and the claim remains spent.
These controls do not execute an original Node/SQL admission or network
CheckStart request. Successful producer-backed original grant, revoked/canceled/
expired/SQL-wait paths and full qualification remain separately owned. The next
implementation prerequisite is actual producer execution; the default mailbox
worker still performs preparation and EOF cleanup.

Root cleanup stops the original source and consumes the Ready reader along with
its other actual handles before retiring key storage. A focused control runs the
actual fixed source through three-role header, clock and preparation, then closes
the original publisher bridge without eight input leases. Ready reads real EOF.
The source and key loan join while the Ready actor stays paused; canceled cleanup
and direct root close keep key storage held until that reader actually joins.
The exact first EOF cause survives repeats, and terminal files survive alias loss
without an ownership cycle. A closed-registry control and the affected two input
custody controls also pass. These checks establish the exercised refusal and
lifetime path. Successful original Call/SQL/Ready and complete publisher/source
composition remain separately required before source use.

The source process independently owns and matches its received eight leases;
actual handoff/receiver agreement, Ready and source-use admission remain separate.

The focused publisher-to-source test declares a 15-second fixture startup window.
It checks complete handoff through Ready and partial handoff through refusal.
Both cases keep the original deadline and join the actual source before closing
its key and header.

Before handoff, `credential.check_consumer_environment()` checks an untouched
builder. Handoff consumes that builder; use `consumer.check_local()` afterward.
Those checks require the same actual key cell, registry job, environment, physical
endpoint and source-file guard, plus original input/current-cut checks after SQL.
An identical path, key value/version, source hash or cut cannot substitute another
actual guard. Startup observation alone does not certify continued source life;
stopped/joined sources refuse current checks. No source clock or dispatch is
accepted by this constructor.

`credential.retained_consumer()` aliases only a completed original constructor,
including later closed custody. It cannot complete a canceled constructor or
grant current use. An incomplete claim or constructed jobs remain on the original
slot if the caller is canceled; original attachment cleanup reaches them without
that handle. Neither a retained handle nor identity comparison grants provider
access, completion or unused/refund credit.

The public constructor and exports compile. One focused actual-resource binding
control passes: equal path/bytes/version/cut with another real key cell refuses,
as do another environment, pair, file guard and job. Original bindings/current
startup checks pass while the actual native key loan remains held; actual clock,
source1/EOF/direct wait and native joins precede key closure, then current checks
refuse. The existing original-host preparation/cancellation control also passes.
Successful original constructor, canceled-factory SQL/current checks and composed
proof still require the producer and their scheduled verification tasks. The
default preparation launch is unchanged; no source/provider activation is
qualified. One consumer module and22 reviewed Rust hashes move the selected
premise set from473 to474; both fixed source records and qualification identifiers
remain unchanged.

The sealed consumer's no-argument `receive_clock()` now registers a fixed native
reader before SQL/caller waits. That reader consumes exactly the literal source
clock on the original pipe once and retains its actual receipt on the terminal
process. Completion requires the actual reader join plus current original checks
after waits; a caller flag, timestamp or copied phase cannot complete it. A
canceled constructor leaves its claim/reader on the original owner for cleanup.
No preparation frame, leases, runtime query or provider dispatch is sent here.

Root cleanup now joins the source/start and native drain handles, then any actual
clock-reader handle before key storage can close. A source exit or returned key
loan alone is insufficient. Final job drop also stops admission/EOF and joins
retained native readers before releasing terminal guards. Read failures/panics
retain the first error before requesting source stop; the actual panic payload
stays with the native job. Later stop failures cannot replace that first cause.
Clock receipt remains DATA and does not establish continuing source life or use
permission. Lifetime flooring and preparation writing follow this receipt; lease
publication remains separate. The source's lifetime stays anchored before
bootstrap, not at parent observation.

Three focused controls pass. The real literal event is read once, duplicate/late
actors refuse, and source1/EOF/native joins precede key close. In the cancellation
case, the actual clock reader pauses after reading while its observer is dropped.
Source Child/start/drain handles join and the actual key loan returns, but that
remaining reader still makes direct key close return `WouldBlock` with storage
held. Release and exact reader join then permit storage closure. The panic case
retains the same first error through a later actual writer-lock poison and
cleanup; this reader never borrowed the key, so it does not set key-loan panic
uncertainty. The seven existing source-job controls pass as well. These qualify
the exercised physical reader/storage paths; original Call/clock receiver SQL
integration and composed/full proof remain scheduled with the producer. Five
Rust hashes change in the474 selected premises; Python/source-record inputs and
qualification identifiers stay unchanged.

`consumer.preparation_frame()` now derives bounded protocol5 DATA with no caller
arguments. It requires completed original clock receipt and the actual joined
native reader, checks current original resources, and floors whole milliseconds
remaining at the same immutable cut into1–30,000ms. It never starts a new timer.
The source's own origin precedes bootstrap, so a parent deriving this duration
after actual clock receipt cannot extend that original cut. Waiting for metadata
checks can only consume the available time; expired or sub-millisecond lifetime
refuses. Cleanup remains available afterward.

Provider-profile reference and fixture port come from the original protected
startup profile, while nested scope/ordinal/work/extents/output cap/digests come
from its actual retained Call. The bounded label copier preserves protocol/kind
and rejects invalid fields rather than normalizing them. Profile/work paths must
remain separate. The result has a four-byte big-endian length and1–4,096 byte JSON
payload. It contains no key bytes, source owner or use grant. This method sends
nothing; a fixed sender must derive fresh DATA and keep enforcing the same cut.
Returning these bytes does not authorize a caller-selected frame.

Three focused controls pass: real source-clock read/join is required before
duration derivation; the floor lies within its observed original-cut interval,
shrinks after waiting, caps at30,000ms, and refuses expiry without changing that
cut. After expiry, actual source/native cleanup still succeeds and closes key
storage. Rust's495-byte synthetic DATA frame (491-byte payload) is accepted by
the existing independent Python source parser with exact nested labels, including
the2MiB request-extent label and2,048 output-token cap. That label test is not a
material request transfer or original Call proof. Invalid protocol, bounds,
paths, digests and overlap refuse. Original Call/SQL integration, actual
leases/Ready/grant/producer/composed/full proof remain separate. One module and four Rust hashes move the selected premise
set from474 to475; source-record inputs and qualification identifiers stay fixed.

`consumer.send_preparation()` now sends the original preparation once. It takes
no frame, profile, port, path, clock, cut or role argument. Under original startup
and child gates it claims the stage before the first SQL wait. It rechecks current
original inputs/resources after that wait and captures only immutable labels
from the retained original profile and Call. Dropping that claim during a wait
cannot reissue the stage.

The fixed native writer captures terminal source/file/key guards and those
labels. Its actual handle is stored before a registration signal allows resource
inspection or writing. In that native thread it derives a fresh whole-millisecond
lifetime at the same original cut, constructs the bounded protocol5 frame and
writes through the original private control pipe. Earlier bytes returned by
`preparation_frame()` cannot select this write. Completion requires the actual
writer join and original current checks after waits; it does not establish a
source receive, leases, Ready, source-use grant or provider dispatch.

Root cleanup closes registration, stops admission/EOF and consumes the actual
source/start, drain, clock-reader and preparation-writer handles before key
storage can close. Canceling an observer leaves that same handle and result
retained. First write errors and panics are retained before stop; a later stop
fault cannot replace them. Final job drop also joins the writer before releasing
its terminal guards. After receiving preparation the real source waits for leases
on its separate input socket; absent leases, that receive remains bounded by its
existing startup/source cut. Closing the control pipe alone is not a receive or
join observation.

Focused physical controls cover the once write after a real clock, abandoned and
duplicate claims, cancellation with the writer as the last unjoined handle,
expiry before writing and the same first panic through a later stop fault.
Original successful Call/preparation SQL integration, actual eight-lease custody,
Ready, grants and composed/full qualification remain with their scheduled owners.
The default launch remains unchanged. One new native-writer module and eight
reviewed Rust hashes move the selected premise set from475 to476; Python source
records and qualification identifiers are unchanged.

Before input-lease handoff, `consumer.bind_work_certificate()` now binds the
existing fixed `certificate.pem` in the actual retained Call work to the original
selected certificate. These are distinct held files: the selected certificate
remains outside provider attempts, while the source's received-input contract
requires a work-local certificate. The method derives both original owners and
the fixed name; it takes no path, bytes, FD, role, profile or cut argument. The
producer must already have populated that work file. A missing file refuses;
this binding does not create or copy one.

The original stage claims before SQL waits, then opens through the actual held
work directory and retains its selected certificate, original request guard and
actual work file before final waits. Both files must remain private, bounded and
unchanged, and their complete bytes must match. Fresh named-file checks prevent
equal-byte replacement of either file from substituting custody. Original current
checks after waits precede completion. `consumer.check_work_certificate()` checks
that completed binding and the same original owners; an as-of match grants no
source use, TLS qualification, credential access or provider dispatch. Canceled
or failed preparation remains claimed on the original slot for cleanup.

Four focused physical binding controls pass. They cover repeated checks and
retained custody after caller aliases drop, foreign source/request guard refusal,
same-byte replacement of either original, absent or different work content,
symlink/hardlink/mode/nested-Git/request changes, and the existing4,096-byte file
bound. Missing files remain absent. These tests use real selected/work/request
file guards and do not construct an original received Call. The no-argument
original API typechecks; successful original Call/SQL/cancellation integration,
all eight terminal leases, native handoff, Ready, grants and composed/full proof
remain separately owned. Three new Rust modules and13 reviewed Rust inputs move
the selected premise set from476 to479; Python/source records and qualification
identifiers remain unchanged.

The eight input leases travel **from the original guest publisher to the source
child**. Rust creates the pair and retains its actual association: the guest gets
the publisher end, and the source inherits the opposite end on stdio1. Source
input written at the guest end is read by the source; private replies use the
separate reply pipe back to the guest. Sending an input capsule from Rust's
source endpoint would reach the guest rather than the source child sharing that
endpoint.

The source's existing receiver retains its actual received capsule. The original
mailbox producer retains its Call/input files and exact publisher slot while
performing the once export described below. Consumer lease coupling uses that
original interface. The legacy
`GuestInputSender` requires its exact legacy `GuestBrokerCall`; protocol5 mailbox
labels cannot substitute an original owner. Producer preparation may precede
consumer continuation, while actual execution still requires completed consumer,
original endpoint/received-lease coupling and a fresh per-call grant. The native
pair control passes physical bidirectional association; it establishes no
original mailbox Call, received leases, Ready, key coupling or spending authority.

The original mailbox profile-source owner now offers producer input preparation:

```python
# startup is the actual MailboxStartup after receive_input(), with files prepared.
source = startup.retained_profile_sources()
producer = source.prepare_producer_inputs()
producer.check_preparation()
retained = startup.retained_profile_sources().retained_producer_inputs()
assert producer.is_same_inputs(retained)
# Keep the original startup/source owners through all later consumers.
# No request has been read and no Call or leases have been published here.
```

`prepare_producer_inputs()` takes no arguments. It requires that same original
startup's prepared profiles, full mailbox input, work and VM file guards. The
original source state claims the factory before inspection or opening and retains
failed factories too. It acquires a native FileIO read interface for the actual
still-held `inference.out` request FIFO through its `/dev/fd` alias, before
publishing the numeric descriptor. This necessary read-only OS alias opens no
new project store. The reader remains private, nonblocking and noninheritable.
Its actual kernel object is compared with the original VM FIFO and current
fixed name; original work/input/profile guards are rechecked before completion.
No request bytes are consumed. A failed or canceled claim cannot be retried.
`inference.out` carries guest requests; `inference.in` carries responses. The
FileIO interface is read-only. On this macOS host its OS alias preserves the
original FIFO's read/write descriptor access; this private host reader is not FD
confinement. The eight exported regular-file leases retain their separate
read-only descriptor requirements.

`retained_producer_inputs()` returns the actual completed owner, including closed
custody, without reconstructing it from labels or a phase. Losing a caller handle
does not drop the root-retained reader. Metadata checks can inspect still-open
files after cancellation; `check_preparation()` additionally requires the original
current cut. A closed reader permits no check or new use. Source cleanup retires
this reader before its outer VM/work/profile scopes. Each close is attempted
once, with the original close error preserved; an ambiguously closed number is
never retried after reuse.

Seven isolated controls pass with actual native startup pipes, full413,136-byte
mailbox input and real protected work/FIFO guards. Small controlled boot/runtime
pins make these file-only tests: runtime query or product child start would fail
them. They cover alias loss, unread request bytes, duplicate/failed claim, original
cut/cancellation checks, changed reader flags/FIFO name, interruption before numeric bookkeeping, and native close failure
followed by FD reuse. Their child interpreters use fresh private empty bytecode
lookups and retain no descriptors or native test threads after cleanup. The
process-wide bootstrap claim remains once-only.

The same retained producer can now read its first original request frame:

```python
raw = producer.read_request()  # No arguments; may wait until the original cut.
assert raw == producer.request_data
# raw is untrusted DATA. It is not yet a validated or staged mailbox Call.
```

`read_request()` claims once before inspection or native I/O. It uses the existing
RBINF1 framing with a positive length bounded at2,097,152 bytes, the inherited
absolute deadline and original cancellation. It reads only that frame. A final
current-source check precedes publication of complete bytes; a partial frame,
malformed/oversize header, cancellation or expiry publishes no data and spends
the claim. No caller supplies bytes, descriptors, deadline, scope or sequence.
`request_data` is `None` until success and retains complete bytes after close.
Those bytes are an observation, not a constructor for original Call custody.
Subsequent frames require separate ordered readers described below; this
first-request operation cannot be reset or retried. The fixed coordinator now
services those readers through the ordered entry; aggregate completion remains
separate integration work.

The caller owns and joins any thread it starts for this read. Close cancels
without waiting under root locks. While a read is active, producer/source close
raises `MailboxProducerReadPending`, retaining the actual reader and all outer
VM/work/profile/import scopes. Startup finish also remains pending. After the
reading thread returns and is joined, call the retained pending owner's
`finish_cleanup()` (or source close again), then startup finish. Pending state
is not saved as a permanent cleanup failure. The first read failure and actual
native close failures remain separately inspectable; closed numeric descriptors
are never retried. This also works when close is called from the reading thread.

Eleven focused controls pass with native original startup, full413,136-byte input
and protected file/FIFO guards. The normal case reads an exact481,888-byte raw
frame containing that complete input, preserves a following frame unread and
survives caller alias loss. Other cases exercise actual original-cut expiry,
partial/canceled receive, cancellation after frame receipt but before final
publication, failed headers, duplicate claims, interrupted read setup, and
same-thread/concurrent close with all outer descriptors held until read return,
and combined frame/close failure with exact first cause and no close retry.
All test threads join and no descriptors remain. The raw payload deliberately
has no validated provider schema; these controls establish framing and custody.
Controlled small boot/runtime pins prohibit product child/query activation.

After that actual first read, the producer offers original request staging:

```python
request = producer.prepare_request()  # Uses only the retained original frame.
request.check_preparation()
assert producer.retained_request() is request
encoded = request.canonical_data  # Canonical body DATA, including after close.
work_name = request.work_relative  # Path DATA; not file or source custody.
```

The no-argument factory is once-claimed and retained before validation or file
creation, including failed attempts. It uses the existing fixed POST/route/model,
streaming/nonstored typed-body and local-tool rules. The final user text must be
exactly the complete original mailbox input, including its original whitespace;
only that one value receives the wider mailbox bound. Equivalent JSON escapes
are decoded before comparison and canonical encoding. The request remains
bounded at2MiB with a default/max2,048 output tokens. A malformed route, duplicate
JSON field, remote tool, changed input, missing read or cancellation refuses
before new attempt work. Provider keys remain unopened.

Successful staging creates exclusive private `mailbox-call-*` work under the
original provider profile's attempts directory and holds the exact `request.json`.
Fixture startup also writes and holds `certificate.pem`, copied from the original
selected certificate. For system startup, the guest still sends
`reasonbraid-probe-model`. After validating that field, the producer puts the
held protected profile's configured model into `request.json` and then computes
the Call's request digest. The final user text and its input digest retain the
complete original bytes. System staging creates no certificate and opens no key.
Current source, input, profile and held staged-file guards run before completion.
Every attempt uses a new directory. Files remain retained when guards close.
`retained_request()` exposes only completed actual staging and remains available
after close; it cannot reconstruct an owner from `canonical_data` or a path.
Closing the producer/root retires staged guards before reader and outer scopes.
A same-thread close during staging raises `MailboxProducerStagePending` and
preserves all outer scopes until that factory returns and cleanup is retried.
First preparation and cleanup errors remain retained, and failed factories
cannot reissue. Metadata inspection after cancellation supplies no new use.

Twelve focused native startup/full-input/file controls pass. A complete
413,136-byte original input survives exact canonical482,192-byte request staging
and selected-certificate copy, alias loss and cleanup. Refusal controls cover
changed text, duplicate JSON, foreign route/remote tools, missing/canceled read,
equal-byte replaced original input or staged request, partial copy failure and
same-thread active staging close with actual descriptors retained. No original
Call/source slot is claimed, no key is opened, all native writer threads join
and no descriptors remain. Small controlled boot/runtime pins prohibit product
runtime/query activation. Shared file-holder acquisition/registration interruption
qualification is separately owned in `PEER-COLLAB.4.4.9.4`; these ordinary
constructor controls make no universal exception-atomic acquisition claim.

The first original Call now binds and publishes through the retained request:

```python
# Actual startup clock/input/Ready/receive_execution and first staging completed.
call = request.prepare_call()
metadata = call.offer_frame()  # Checked DATA; this sends nothing.
call.publish()                # Once, on the actual original control pipe.
assert call.data.sequence == 1
# call.published describes a completed local write, not Node admission or usage.
```

`prepare_call()` takes no arguments and retains the claim before checks. It
requires the original clock, readiness and execution receive, claims the actual
first startup source slot, freezes that slot's actual reply reader, and constructs
the physical Call-bound request from the held staged body/profile. Scope, work,
size, output ceiling and request/input digests derive from those original owners.
The original slot cannot be re-created or skipped if another actor already
claimed it. `retained_call()` returns completed actual binding after caller alias
loss or close; `data` remains untrusted immutable labels.

`publish()` accepts no channel, frame, ordinal or deadline. It sends the exact
closed protocol5 metadata under the inherited root cut, retaining native I/O and
all outer files before publication. The Node receiver separately fixes its
per-call deadline at actual header receipt and performs current admission.
Duplicate publication refuses without canceling the active original operation.
Partial/failed writes spend the claim and preserve the first cause. Active
binding/publication close raises `MailboxProducerCallPending`; actual root,
slot/reply/control and outer file scopes remain held until the operation returns,
the caller joins its thread and cleanup is retried. Pending exceptions retain
the actual startup owner as `startup` for recovery, including earlier reader and
staging pending types. The actual startup still needs its explicit final finish.
No background thread is created by these methods.

Thirteen focused controls pass through actual original clock/full input/Ready/
execution pipes, request FIFO/staging, first source slot and metadata pipe.
The normal and fragmented cases send an exact407-byte Call frame in this fixture.
Controls cover alias loss, an already-claimed actual slot, missing execution,
canceled/changed original sources, zero/partial/failing writes, actual inherited
cut expiry and same-thread/concurrent close with every outer descriptor held.
All native test threads join and no descriptors remain. A deliberate cancellation
after all407 native bytes are written leaves `published` false while the parent
has the complete frame: that flag cannot prove non-receipt or known unused work.
These are file/native custody controls with small controlled runtime pins, not
actual original Node/SQL admission, provider dispatch or accounting qualification.

The interruption control also found and repaired an existing shared slot guard.
It used to wrap the root's already-held socket FD in a temporary socket for
inspection. An interruption before the detach cleanup could leave that wrapper
in a failed frame; releasing the frame closed the original descriptor while its
root still held the stale number. Current checks inspect the retained socket
object directly. The quiescent bootstrap probe retains its original blocked-mask
contract. The unchanged original-factory control proves actual descriptor closure
before the repair and preserved ownership afterward. The directly affected
startup bank also passes its16 native cases, including1/8 slots, refusal, failed
claim and close/reuse controls. No historical incident cause is attributed to
this reproduction, and actual foreign-FD closure is not claimed.

After the actual first Call publication, its no-argument exporter transfers the
original opened sources on that same slot's bridge:

```python
lease_export = call.export_inputs()
assert call.retained_input_export() is lease_export
# Local send completion only. The source independently adopts the transferred leases.
```

The system order is work directory, request, provider profile, profile directory,
credential directory, attempts directory and repository root. The fixture order
inserts its certificate between the request and provider profile. Both exclude
the credential file. Every descriptor must be read-only and noninheritable, and
captured pins must match the original held-file stamps. The original slot's
bounded transfer sends exactly seven system rights or eight fixture rights with
the first successful byte, followed by ordinary writes. The exporter derives the
bridge, descriptor roles, labels and cut from the retained Call. Each receiver
adopts its matching wire family.

The root retains the export claim before guards or native I/O. Early refusal
stops the canonical original bridge; a failed attempt cannot be retried. Active
send close raises `MailboxInputExportPending`, preserving actual startup, Call,
slot, reader and all outer file/VM scopes until the sender returns and its caller
joins. The exporter stops both bridge directions without closing its borrowed
FD; startup owns the final native close. Source stop errors remain exact across
cleanup retries, while staged files and outer guards still retire. The caller
keeps original owners through the independent recipient's consumer cleanup.

Ten focused controls pass through the original clock/full input/Ready/execution,
first request/Call and actual eight-rights transfer. Quiescent recipient adoption
checks every original kernel identity/pin and the mailbox-specific physical input
comparison. A one-byte rights write plus ordinary remainder transfers the leases
once. Received native copies remain inspectable after originals retire; that
metadata permits no further original use. Other cases cover zero/partial writes,
cancellation, equal-byte source replacement, version change between guard and
pin capture, active close with all descriptors held, and an interrupted bridge
stop that still closes staged files once. Partial/failed adoption drains all
actual imports. Cancellation can leave eight rights observed while the local
export flag is false; the flag proves no non-delivery or known-unused work.
All test threads join and no descriptors remain. Controlled small runtime pins
exclude product execution, keys remain unopened, and actual Node/source-use/
provider/accounting qualification is still separate.

The composed first-interface control also uses the source main's exact terminal
`GuestInputReceiver.receive()` mode. That mode ends both bridge directions;
the original frozen reply reader is a separate pipe and remains held. Two native
controls pass: complete original preparation/request/Call/eight-lease adoption
with actual mailbox input matching, and partial export failure with all eight
imports drained. Parent/sender threads join before quiescent adoption and all
source/reply owners remain tracked through cleanup. This exercises the interface
used by the source, without launching that source main or qualifying Node/SQL/
source-use/provider behavior.

Two further native component controls now launch the unchanged fixed source main
with that actual first publisher's original bridge and separate reply counterpart.
The source receives the original eight leases, consumes the synthetic anonymous
header and validates the complete original input, then emits matching Ready.
Closing its control without Dispatch yields source exit0. A one-byte eight-rights
transfer followed by the original EIO yields source exit1 without Ready, retaining
the same first publisher cause. The actual child is observed and joined while
independent key/header descriptors retain their original identities, then those
descriptors close. The frozen reply reader remains physically held on both paths;
all original producer/controller threads join and final descriptors drain.

Each source and parent interpreter uses a fresh empty bytecode lookup. This
assembly runs the actual source runtime version query, with small controlled
producer boot pins and synthetic credentials. No VM or provider POST runs and no
Dispatch is sent. It supplies native component evidence; original Node/SQL/file/
key/Ready association and fresh source-use grants remain separately owned. The
fixed mailbox main now dispatches matched Execute to the original coordinator;
EOF still performs preparation only. Actual producer qualification remains separate.

Only the first Call is supported here. Ordered later calls require actual
predecessor completion and original execution under `PEER-COLLAB.4.4.6.4.2.3.2`;
a publication phase grants no next-call permission. Original source coupling/
fresh grant, actual-key reflection, provider execution,
accounting and complete qualification remain separate. The fixed mailbox main
now receives original Execute before its coordinator. The original worker review contains
107 sources/993,970 bytes; the separate source main remains50 sources/369,906 bytes.
Both records include the317-entry local module namespace. The
selected review contains496 inputs. Runtime qualification identifiers stay
unchanged; these static records
confer no source-origin, Node, VM, provider or spending authority.

The original profile-source owner also exposes a synchronous execution bridge:

```python
# Actual startup has received the full input; the same source prepared its work.
# The parent has received Ready and published the matched Execute frame.
startup.receive_execution()
source = startup.retained_profile_sources()
observed = source.execute()  # No arguments; one original invocation only.
assert source.execution_result is observed
answer_data = observed.answer_data()  # Bounded observation DATA.
```

`source.execute()` claims the original attempt before checks or runtime query. It
requires the actual startup's clock/Ready publications, received execution DATA,
complete prepared work and same retained VM. It derives the host control port
from that original offer and calls that VM under its inherited first cut and
cancellation. No caller can supply command, port, files, result, pause mode or a
replacement cut. Missing Execute, cancellation, expiry or changed original files
refuses without starting a runtime query or child. A failed attempt stays spent;
a duplicate cannot cancel or restart the original active invocation.

The source retains the active invoking thread before checks. Source `close()`
sets stop and raises `MailboxProducerExecutionPending` while that invocation is
active, preserving all outer file and startup import scopes. It does not wait
under the source lock. The pending object holds the same original source/startup;
`finish_cleanup()` only retries cleanup after invocation return. Startup
`finish()` likewise remains pending while those scopes are held. The caller must
retain and join any thread it uses to invoke this synchronous API before retiring
its borrowed owners; the source's invocation barrier does not perform that join.

The actual VM consumes pending child cleanup before returning or raising. Source
`private_causes` preserves the first actual exception and the VM's exact private
causes. `execution_result` retains an actual returned `MailboxVmResult`, including
observation DATA arriving after cancellation or the cut, and remains readable
after source close. This cannot establish a fresh grant, known usage, completion
or refundable work.

Nine focused controls pass with original native startup pipes, complete413,136-byte
input and real held work/FIFO files. Small controlled boot/runtime pins and
metrics use actual diagnostic children to exercise normal execution, derived argv,
once use, missing Execute, cut, cancellation, same-byte replacement, query error,
same-thread close, active-child close and pending reaper recovery. Children and
parent/caller threads are joined, with no descriptor leftovers. These controls
execute no actual VM, firmware/SDK, Node/SQL admission or provider POST. The fixed
main now composes its retained first-Call/VM/parent and bounded publications,
described below. Actual pinned runtime and original Node/source producer-backed
qualification remain separate.

The same original Call can now consume its private reply and write it to the
guest response FIFO:

```python
# call is the actual published first Call, after its completed source export.
# Keep original startup/source owners and join every caller-owned I/O thread.
reply = call.receive_response()   # No FD, body, labels, or deadline arguments.
delivery = call.deliver_response()  # Derives this reply and original inference.in.
assert call.response_delivery is delivery
delivery.require_original(call, reply)  # Object comparison, usable after close too.

assert call.retained_response() is reply
body_data = reply.body_for(call)
labels_data = reply.metadata_data
assert labels_data.call == call.data
# Neither receipt nor delivery permits another Call or establishes accounting.
```

`receive_response()` claims once before guards or native reads and consumes only
the actual Call's frozen `GuestReplyReader`. The Call must have completed its
original metadata publication and its matching source export. The strict protocol5
response decoder checks the complete nested Call, a1–2,097,152-byte body extent
and lowercase SHA-256 label. Receipt requires all body bytes, their matching
SHA-256, and EOF; truncated, foreign, malformed or extra bytes refuse. A source
writer still held open prevents receipt even after the complete body arrives.
No caller can construct a `MailboxProducerReply` from copied labels or bytes.
`body_for()` accepts only its exact original Call, not equivalent Call DATA.

The first positive pipe read freezes the lesser of the original cut and five
seconds from that read. The same cut governs remaining metadata/body/EOF checks
and guest delivery; delivery cannot renew it. Immutable request semantics are
fully validated at the boundaries. Each actual native read/write is preceded by
current original file/byte/name, slot, reply and exported-source pin checks;
root/Call/cancellation/cut guards also run before waits and after byte progress.
Final full checks precede publication. A consumed source bridge is checked by
its retained object/identity and flags, without requiring the unused slot's
original socket mode after directional shutdown.

On macOS, the private-storage checker reuses the native ACL function bindings
within a process. Each check still queries the current ACL on the held descriptor.

`deliver_response()` claims once and derives the retained reply and actual held
`inference.in` FIFO. It takes no body, status, descriptor, channel or cut argument.
It writes exactly `RBOUT1 200 <body-length>\n` followed by the same raw body, using
bounded nonblocking progress and the original FIFO identity/name/flags. The
`MailboxProducerDelivery` binding records a completed local write. Full bytes
may reach the FIFO before a later cancellation refuses local completion; an
unset delivery binding therefore proves no non-delivery. It establishes no guest
consumption, VM result, provider acceptance, usage, next-call permission or refund.
Separate original source completion/native joins and accounting remain required.

An active receipt or delivery makes source close return the existing
`MailboxProducerCallPending` with the same actual Call/startup. Stop is set, while
all borrowed reply/FIFO and outer source scopes stay held until the I/O scope
returns. No source lock spans a native wait. The caller retains and joins its
actual invoking threads before finishing startup. Retrying pending cleanup only
retires the same owners; it cannot retry the spent I/O operation. Exact first
operation failures remain private, with cleanup failures retained separately.
Complete reply DATA and any actual delivery binding remain inspectable after
close, without granting further use.

The example delivers before inspecting the retained response. This keeps local
inspection outside the shared receive and delivery deadline. In a contended
macOS test run the two-MiB response reached delivery, then expired while writing
to the local FIFO. The cold checkpoint reproduced the expiry with inspection
after delivery. A paired run with a 2.65-second delay after receipt reproduced
the failure and completed the same response with reused ACL function bindings.
All 18 native response tests passed with the change, including the full response,
expired first-byte cutoff, backpressure, and cleanup. Requalification in the
full checkpoint remains under `PEER-COLLAB.4.6.2.7.6.8`, with higher-contention
production verification tracked in `.4.6.2.7.6.8.12.2.4`.

A local system-path control stages an original 413,136-byte mailbox input with
the protected test model `operator-model`, sends seven actual descriptors on the
original slot, receives a matching 22-byte binary reply and delivers its exact
frame to the guest FIFO despite fragmented reads and writes. All control threads
join and no descriptors remain. This uses controlled runtime pins and a local
source peer. Rust Node wiring covers system startup, source preparation and
source Ready. The complete native path, normal Worker and CLI selection, and
live verification remain pending.

Seventeen focused native controls pass with original startup, full413,136-byte
input, original first request/Call, actual eight received leases, private pipes
and independent guest-side FIFO readers. They cover exact2MiB binary transport,
fragmentation/EAGAIN/EINTR, digest/full-Call/truncation/extra/oversize refusal,
retained writers, missing export, actual close races, seven-byte write then EIO,
full bytes before cancellation, original cut/backpressure, replaced FIFO, and
same-byte request replacement after a selector wait. Threads join and descriptors
drain. Small controlled producer boot/runtime pins and synthetic reply bytes run
no VM/firmware/SDK, Node/SQL grant, source POST or paid call. The default fixed
main now uses the fixed coordinator below; original runtime/Node qualification
and public selection remain separately owned.

#### Prepare the next original request

After the actual original Call has consumed its complete private reply and
finished the local guest FIFO write, its no-argument factory can retain the next
request reader:

```python
reply = call.receive_response()
call.deliver_response()
next_producer = call.prepare_next_inputs()  # No ordinal, bytes, path or deadline.
raw_data = next_producer.read_request()     # Reads the next actual guest frame.
next_request = next_producer.prepare_request()
next_call = next_request.prepare_call()
assert next_call.data.sequence == call.data.sequence + 1
next_call.publish()
next_call.export_inputs()
# The actual Node still performs its own current per-Call admission and cleanup.
# Retain the original startup and join every caller-owned I/O thread.
```

The factory holds the original source lock and requires the actual last retained
producer, staged request and Call. It checks live original profiles/files/slot,
first cutoff, coordinator ownership and absence of active prior I/O. Its private
reply and delivery must belong to that exact Call and the original VM/FIFO.
Historical delivery DATA, a published flag or copied labels alone supplies no
next request. The original pool supplies the next slot; the caller cannot skip,
reuse or choose an ordinal. Capacity is bounded by the actual pool, at most eight.
An earlier alias cannot create another reader after its successor is retained.

Each reader has separate immutable read/stage/Call claims. The root retains every
completed or failed predecessor; the original source's
`retained_producer_inputs()` still returns its first owner. A new factory is
retained before native reader acquisition. A failure after that claim stops work
and remains spent; it cannot reset an earlier reader or replace an original
request. Each request gets separate exclusive private work, exact request and
certificate guards, source-slot/reply binding and unchanged inherited cutoff.

Closing any earlier reader, staged request, Call or source export cancels before
waiting for the root lock and follows root order. A later active scope reports
its actual pending owner before predecessor files retire. The caller joins that
scope, then retries cleanup of the same owners. Root cleanup visits successors
first and never waits for native joins under its locks. All prior replies and
bindings remain historical DATA, supplying no renewed work or accounting credit.

The focused controls cover two distinct requests, the actual eight-slot limit,
wrong delivery, current-file/cut refusal, a failed next factory, canceled reads
and direct predecessor close through all four interfaces. They use native pipes,
received eight-file capsules and small controlled runtime pins, with no actual
VM/SDK/Node/provider qualification. The original full-input first-Call flow has
its separate compatibility control. PEER-COLLAB.4.4.6.4.2.3.2.1 owns this custody
slice. The fixed worker now selects the ordered controller described below;
answer and lifecycle publication now inspect the complete retained chain and
use its last actual Call for terminal labels. Node known aggregation remains
separate work, with selected Native multi-Call verification after implementation.
No new ledger charge, release or producer permission comes from these Python
objects or their published DATA.

#### Retain the original VM job

The profile-source owner now provides a retained VM thread job for the original
coordinator:

```python
# Same original source, after actual input/work/Ready and received Execute.
job = source.prepare_execution_job()  # No arguments; constructs but starts nothing.
assert source.retained_execution_job().is_same_job(job)
job.start()                         # Only its fixed source.execute() target.
# The original Call controller must service the VM's requests concurrently.
observed = job.join()                # Actual native join before returning DATA.
assert job.joined and job.result is observed
```

`prepare_execution_job()` claims and installs its ledger on the actual source
before preparation checks or `Thread` construction. The completed job retains
the actual standard thread before any native start, and that thread's arguments
retain the original startup through target entry. Failed factories remain
inspectable through `retained_execution_job()`; losing a caller job alias cannot
replace the original job or its thread. No API accepts a callback, target, command,
body, descriptor, result, port, thread name or new cut. Once a job is prepared,
the source's synchronous `execute()` is reserved for that job's actual thread.
Caller reentry refuses before consuming the execution or canceling the job.

`start()` claims once before current checks and marks the native attempt before
calling the actual thread's start. The target repeats the original execution
checks and uses the same retained VM, original port, cut and cancellation. A
constructor or preflight failure before the native attempt proves no native
borrower; such an unused job can retire without a join. Once the native call has
been attempted, a raised exception with no identity is uncertain, including a
`RuntimeError`. Neither a missing identity nor an entry/exit flag, retained result
or nonliving-thread observation substitutes the actual join. There is no start
retry or detached reaper.

Source `close()` sets stop and returns `MailboxVmJobPending` while native thread
custody remains unresolved, including before target entry and after its body
returns. It retains every outer file and startup import. It never joins under
the source lock. `join()` uses the original thread's uninterrupted native join;
a join failure records the exact cause, stops admission and returns pending
custody. Concurrent or same-thread cleanup also remains pending. A successful
join retires only this job's thread borrow. `joined`/`retired` are observation
DATA, with no source-use, completion, known-unused or refund permission.

The pending object retains the same actual job/startup. Its `finish_cleanup()`
sets stop, consumes that original join and then closes the same source scopes;
it cannot start or renew work. Unknown startup may require a later native
acknowledgement or the original outer process owner; cleanup has no new work
allowance or hard completion bound. Actual returned VM observations and the
exact private first error remain retained, including when a start/join fault
accompanies later VM DATA. Additional causes remain private and ordered on the
job. Cleanup does not rewrite them or upgrade the original uncertainty.

Fourteen focused controls pass with original native startup/full413,136-byte
input/file scopes and actual diagnostic children/threads under small controlled
boot/runtime/metric inputs. They cover alias loss, unused jobs, constructor and
preflight failures, actual cut, close during construction/before entry/during an
actual child, delayed uncertain start with no identity, an exception after a real
child starts, same-thread cleanup and interrupted join after retained results.
Every native thread/child is joined and descriptors drain. No actual VM/SDK,
Node/SQL grant, source POST, paid call or accounting is qualified. The first-Call
controller, sole parent reader and bounded answer/lifecycle publishers are
described below, followed by their fixed coordinator. The main now dispatches
matched Execute to that coordinator; actual runtime proof and public selection remain separate.

The original source now composes its first Call and VM job synchronously:

```python
# Actual original startup has completed input/work/Ready and received Execute.
# This composed path derives its own producer and job; do not preclaim them.
observed = source.run_first_call()  # No arguments.
flow = source.retained_first_call()
assert flow.result is observed
assert flow.completed and flow.retired  # Historical local DATA, not permission.
call = flow.call                       # Actual retained first Call, not copied labels.
reply = call.retained_response()
call.response_delivery.require_original(call, reply)
```

`run_first_call()` installs the once controller and retains its actual invoking
thread before guards or any derived factory. That claim reserves producer/job
preparation and synchronous execution: another caller refuses before consuming
those factories or canceling the active flow. An already claimed component
refuses rather than resetting or adopting its phase. The controller derives the
original request reader and retained fixed VM job, starts that job, then reads
the actual guest request, stages its complete canonical body/certificate, binds
the original first Call, publishes its metadata, exports the eight sources,
receives the full private response and writes its exact guest FIFO frame. The
original VM thread joins before final current-source and original delivery/
result checks. No caller supplies a callback, command, body, response, descriptor,
port, sequence, result or replacement cut.

The source retains every incomplete factory and actual Call through their
existing root-owned interfaces. `retained_first_call()` returns that same
controller, including failed and pending states; alias loss cannot reconstruct
or restart it. `call` returns only the original completed Call binding, and
`result` retains actual VM observation DATA even when a later fault prevents
normal completion. `completed` records the local ordinary flow as of its final
checks; it proves no source completion, successful guest outcome, usage,
next-call permission or refund. `retired` means this synchronous scope ended
and its actual VM job borrow was consumed. A preflight refusal can retire with
no VM start and still proves no outer known-unused work.

Source close sets stop and raises `MailboxFirstCallPending` while the controller
is active or its VM start/join remains unresolved. It preserves all outer
source/work/FIFO/startup imports. No source lock spans native waits or joins.
The pending object retains the same actual controller/startup. Its
`finish_cleanup()` stops admission, consumes only that original VM join and
closes the same source scopes after the invocation ends; it cannot resume a
Call or create a new allowance. If the library caller uses another thread for
this synchronous API, it must retain and join that caller before finishing
startup. The fixed coordinator below owns that additional native caller thread;
public Node selection is still separately owned.

Faults retain their actual first cause on the shared root before publishing
stop to sibling readers. A controlled interleaving exposed the earlier ordering:
a VM query `OSError` set stop before recording itself, allowing its canceled
request read to become primary. The affected VM/job/controller/request/Call/
export/reply paths now record the cause before stop becomes visible. Exact
original exception identity survives; independent subsequent causes remain
private. Same-root pending-cleanup markers describe already retained custody,
not an additional native cleanup failure. Cleanup success and later VM DATA
cannot turn an interrupted flow into ordinary completion or rewrite uncertainty.

Twelve focused native controls pass with full413,136-byte original input and
real startup/file/FIFO/Call interfaces. A diagnostic guest child writes the
request and reads the exact private reply before emitting controlled answer
observations. A separate quiescent process adopts all eight actual leases,
checks the original request length/hash and returns synthetic body bytes through
the fixed reply-writer role; its actual exit is required for EOF. Both children
and every controller/launcher thread join, and descriptors drain. Controls cover
component-claim races, duplicate invocation, malformed requests, wrong response
digest, actual cut, original query failure and forced cause/stop interleaving,
active close, uncertain native start and interrupted join with retained DATA.
Each interpreter uses its own fresh empty bytecode lookup. These are component
controls with small controlled boot/runtime/metrics: no actual VM/firmware/SDK,
Node/SQL admission, source provider POST, paid call or accounting is qualified.
This legacy entry coordinates only the first Call. The fixed coordinator now
selects the ordered entry below. The original parent watcher and bounded
answer/lifecycle publishers retain their separate ownership contracts.

#### Run ordered original Calls

The no-argument ordered entry keeps one actual VM job and services each original
request through its retained reader, staging, Call, eight-source export and
private reply/delivery:

```python
# Same original prepared source, after Ready and received Execute.
observed = source.run_calls()
flow = source.retained_first_call()  # Existing getter name; same original ledger.
assert flow.result is observed
assert flow.call is flow.calls[0]   # The original first getter stays compatible.
for call in flow.calls:
    reply = call.retained_response()
    call.response_delivery.require_original(call, reply)
# completed/retired and these bindings are observations, not Node usage credit.
```

`run_calls()` and `run_first_call()` share the same once claim, retained invoking
thread and original VM job. A duplicate through either entry refuses without
canceling the active invocation. The fixed coordinator selects `run_calls()`;
there is no caller count, callback, command, request, result or replacement cut.
`flow.calls` returns the actual completed bindings in retained order, including
after cleanup. It cannot reconstruct an owner from labels.

After each actual private reply is delivered, the controller waits on the
original VM's `inference.out` FIFO. It retains that original flow/VM/file custody,
rechecks current original files/slot/cut around waits and bounds each wait by the
remaining first cutoff. It creates a successor only when the actual FIFO is
ready. This is the VM request pipe, not a second reader of the Node control pipe.

A live guest with an empty FIFO does not finish the flow. The VM body-exit event
prompts an actual join of its retained job; the event itself is insufficient.
Only after that join does a final original FIFO check establish the local stream
end. Queued request bytes after a joined VM refuse further dispatch. A ninth
request refuses before another reader or source is created. An early final with
a larger pool creates no unused successor reader and does not renew the cutoff.

Success retains each exact private reply/delivery and the same joined VM result,
then runs final original checks. Failure or cancellation keeps the original
first cause and actual historical result, consumes native joins and preserves
pending custody until that same invocation returns. Closing during a gap between
requests remains `MailboxFirstCallPending`; no new thread is created per request.

Nine focused controls pass with diagnostic native guests and quiescent private
peers: two and eight distinct requests, early final at capacity8, a delayed next
request, cancellation and original-cut expiry between Calls, a bad second reply,
queued post-join work and a ninth request. All original guest/peer/controller
threads and children join, with no descriptors left. Existing full-input library
and fixed-coordinator first-Call controls also pass. PEER-COLLAB.4.4.6.4.2.3.2.2.1
owns this loop implementation. These use controlled tiny runtime pins, not actual
VM/SDK/Node/provider qualification.

The bounded answer/lifecycle publishers now inspect every retained original
Call and use the actual last Call's terminal labels. Two requests produce
source sequence2; eight produce8; an early final after two requests in an
eight-slot pool still produces2. No supplied count or unused capacity changes
that sequence. The fixed coordinator uses these same publishers.

The Node now has a bounded [all-original consumer entry](#retain-a-known-ordered-host-outcome)
for known aggregation. Its single-Call entry still requires exactly one Call
before a first known choice. Local flow/terminal DATA alone cannot establish
known completion or release a reservation. The selected actual Native two-Call
positive and aggregate settlement now pass under child3.2.1. Nullable usage,
registry/cutoff refusal and fault/retry composition remain children3.2.2/3.2.3,
followed later by full9.

Seven aggregate controls extend the nine ordered-loop controls. They exercise
the fixed coordinator with two and eight distinct Calls, a complete65,536-byte
answer, early final, and a failed second reply. Mutating an earlier request's
bytes or typed labels after the first7 answer bytes refuses before another
fragment. The closed-source control forbids file opens during lifecycle
publication. All diagnostic guests, peers and original threads join and leave
no descriptors. PEER-COLLAB.4.4.6.4.2.3.2.2.2.1 owns these focused results;
they provide no actual VM/Node/provider qualification.

After actual Ready and received Execute, the original startup can start its
sole parent reader, before the producer, VM job or first-Call factory is claimed:

```python
watch = startup.start_parent_watch()  # No supplied pipe, target or cut.
retained = startup.retained_parent_watch()
assert retained.is_same_watch(watch)
```

The factory claims its original read token and retains failed/active custody
before guards or native Thread construction. It captures only the original
typed control pair and stores the actual standard thread before attempting
start. An existing Execute reader or duplicate watcher refuses before taking
that reader's claim or canceling it. No second reader is created. The current
protocol5 parent sends no post-Execute work message: actual EOF stops admission;
one extra byte refuses, retaining no supplied byte in its private error. The
reader checks the original pipe identities and unchanged first cut around
selector waits, and rechecks stop/deadline after physical checks before receive.
These are cooperative guards, not a hard real-time syscall guarantee.

`watch.close()` stops admission and consumes the actual original native join
outside source/startup/reader state locks. A body-exit flag, observed identity,
or `reason` cannot retire the read token. Every exception after a native start
attempt remains uncertain, including RuntimeError with no thread identity.
Source close raises `MailboxParentPending` and preserves original work, FIFO,
profile and startup imports while construction or actual join is unresolved.
The pending object retains the same watch/startup; its `finish_cleanup()` only
stops and joins that original watcher. The caller separately closes source and
finishes startup after all other borrowers end. It also joins any caller thread
used for synchronous APIs. A known preflight/constructor failure before any
native attempt retires without claiming a join occurred.

`retained_parent_watch()` recovers that same record after alias loss, including
failed and retired states. `private_causes` preserves actual errors; the first
cause reaches the shared root before sibling cancellation becomes visible.
`reason`, `joined` and `retired` are historical local DATA and issue no work,
completion, known-unused or accounting permission. Cleanup interruption after
join but before token release retains the token; repeat cleanup releases it
without repeating the completed native join. Startup finish remains pending
until token release. Closing the watcher does not publish an answer or lifecycle
frame, nor does it perform the outer source/root cleanup implicitly.

Eighteen focused controls pass using original native pipes, full413,136-byte
input and actual threads, without a runtime query or VM child. They cover the
active Execute reader, missing Execute, original expiry, EOF, one-byte extra
input, actual read failure, external stop, construction/pre-entry/uncertain
start, same-thread close, interrupted join/token release and alias loss. A
controlled physical-check delay first reproduced a receive after the original
cut; the post-check guard now leaves both actual queued bytes unread and records
deadline termination. All threads join and descriptors return to baseline.
These controls qualify this reader component only. Bounded answer/lifecycle
publication is described next. Full watcher/first-Call/cleanup
composition, default-main activation and actual VM/SDK/Node/SQL/source/paid/
accounting proof retain their separate owners.

After the original first Call completes and its actual VM job joins, the same
source can publish its bounded answer DATA:

```python
# Original startup's parent watcher started before run_first_call().
publication = source.publish_answer()  # No supplied result, body, frame or cut.
retained = source.retained_answer_publication()
assert retained.is_same_publication(publication)
assert publication.result is source.execution_result
assert publication.published and publication.retired  # Local historical DATA.
```

The source retains a once publisher and its invoking thread before guards,
serialization or any answer byte. An active duplicate refuses without canceling
the original or taking its token. The publisher derives only the same original
completed Call flow, every delivered private response, joined VM job and
retained result. It requires the original active parent watcher as sole reader and the
original typed control pair as sole writer. Current source/Call/file/control
checks surround selector waits, followed by stop/deadline guards immediately
before send. Full source and request semantic validation runs before the first
frame and after the complete stream. Each intervening write checks current
profiles, original file bytes, source/export and descriptor pins, reply/slot
bindings for every retained Call, typed original Call fields, retained
flow/VM/result identity, parent watcher, channel, cancellation and the same cutoff.
A flat list of actual flow/job/Call/reply/delivery/result objects and its complete
length is pinned across writes. Typed-label snapshots cover every Call, so changing
an earlier Call's fields refuses before the next fragment even when the last
Call remains unchanged. It reuses the current private
response guards without recursively decoding the immutable request for every
fragment. No source/startup/publisher state lock spans native waits or sends.
The first cut is unchanged. These remain cooperative checks.

The existing strict protocol5 answer codec carries scope/source labels from the
actual last Call and complete final text from the actual result. The legacy
one-Call entry therefore retains sequence1. A valid65,536-byte
answer is emitted in bounded chunks; genuine empty or NUL-containing final text
becomes its named nonpublishable record. Malformed or incomplete CLI capture
refuses rather than inventing a named outcome. No caller supplies the body or
an outcome dictionary. `bytes_sent` records actual local positive writes, and
`published` becomes true only after every frame and final current checks pass.
All bytes may have crossed before cancellation while `published` remains false.
Neither value proves original Node receipt, successful work, source completion,
usage or known-unused accounting.

Active publication makes source close raise `MailboxAnswerPending`, retaining
original files and startup imports. That pending object keeps the actual
publication/startup. `finish_cleanup()` stops admission and only releases an
ended publisher's logical token; it sends no replacement frame and closes no
outer scope. A still-active body remains pending. An interrupted token release
retains its private first cause and can be retried after body exit without
repeating send. A completed local send can remain historical `published` DATA
while such cleanup is pending. The caller joins any invoking thread, separately
stops/joins the watcher, closes source scopes and finishes startup. Actual first
errors reach the shared source before stop, remain private across alias loss,
and cannot be erased by later cleanup or the retained result.

Sixteen native controls cover an actual diagnostic guest first Call and a
separate quiescent eight-lease peer. They cover the full65,536-byte answer,
original empty/NUL output, short writes/EAGAIN/EINTR, zero/partial native error,
full bytes before cancel, active close, duplicate invocation, original cut
crossing after a wait, changed pipe privacy, absent parent watcher, and
interrupted token release. Two between-fragment mutation controls alter actual
request bytes or original Call scope after the first frame: each refuses before
the next write, retains its first cause and never marks publication successful.
The maximum-answer control also refuses any recursive semantic request parse
between its first and final writes. Positive maximum output sends138,313 actual
framed bytes; partial EIO preserves its original first error after exactly7 bytes.
Every diagnostic guest/peer child and caller/reader thread joins, and descriptors
drain. No actual VM/SDK, Node/SQL/source/provider/paid/accounting behavior is
qualified. The original Node terminal receiver and current source/worker
agreement are described below. Outer terminal publication and accounting remain
owned under `PEER-COLLAB.4.4.6.5`; the strict codec alone supplies neither. The closed
protocol5 lifecycle DATA codec and original publisher are described next; the
fixed coordinator is described after them. Legacy protocol3 notices are not reused.

The lifecycle codec encodes a historical snapshot in exactly one protocol5
`guest_mailbox_lifecycle` frame. Its payload is at most1,024 bytes, plus the
four-byte big-endian length prefix. The Rust crate root exports
`GuestMailboxLifecycleData::frame()` and `decode_mailbox_lifecycle_frame(scope,
stream)`; Python supplies `lifecycle_frame(value)` and
`parse_lifecycle_frame(scope, stream)`. Both readers require the entire frame,
including its exact length and matching scope label. Neither performs I/O,
observes a native owner, or publishes a terminal outcome.

For example, this caller-created DATA represents a stopped snapshot without a
capture. It is not evidence that a real VM thread was absent:

```python
from harness_mailbox_lifecycle_wire import lifecycle_frame, parse_lifecycle_frame

row = {
    'protocol': 5, 'kind': 'guest_mailbox_lifecycle', 'scope_id': 'scope',
    'source_sequence': None, 'vm_thread': 'not_created',
    'call_flow_completed': False, 'answer_published': False,
    'failure_observed': True, 'work_stopped': True, 'capture': None,
}
frame = lifecycle_frame(row)
snapshot = parse_lifecycle_frame('scope', frame)
assert snapshot.as_value() == row
```

All fields are required, including explicit nullable `source_sequence` and
`capture`. Missing fields, unknown fields and duplicate fields refuse. Scope
uses1–256 ASCII letters, digits, underscores or hyphens. An actual represented
source sequence is an integer1–8; booleans, floats, zero and larger values refuse.
Thread and monitor states must be literal strings; tagged enum objects such as
`{'joined': None}` refuse. The snapshot fields remain distinct:

| Field | Historical DATA meaning |
| --- | --- |
| `vm_thread` | `not_created`, `not_attempted` or `joined`, never an original custody or known-unused proof |
| `call_flow_completed` | The local Call/VM coordination completed; this says nothing about successful guest output or source consumption |
| `answer_published` | A complete prior local answer send, with no proof of Node receipt or later cleanup |
| `failure_observed` | Private failure was present as of the snapshot; no raw cause, message or credential is carried |
| `work_stopped` | Logical work admission was stopped as of the snapshot; this neither replaces failure nor grants cleanup credit |
| `capture` | Explicit null for no represented capture, or a closed body-free observation object |

A capture has signed32-bit `child_exit`, a closed monitor `outcome`, and exact
boolean `direct_child_reaped`, `group_signals_confirmed`, `output_complete`,
`final_cpu_observed` and `input_and_boot_reverified` fields. Its monitor vocabulary
is `completed`, `child_failed`, `cancelled`, `deadline`, `cpu_guard`,
`footprint_guard`, `output_limit`, `output_io_unknown`, `observation_unknown`,
`interrupted`, `cleanup_unknown` and `input_or_output_identity_unknown`.
These are monitor observations, not provider or outer mailbox outcomes.

A represented capture requires `vm_thread: 'joined'` and
`direct_child_reaped: True`. Local completed-flow DATA requires a represented
Call sequence and capture. A published answer additionally requires completed
flow, capture exit0/outcome `completed` and all five capture flags true.
Partial capture observations can coexist with completed local-flow DATA when
no answer is claimed. A full prior answer can coexist with later stop/failure:
`answer_published`, `failure_observed` and `work_stopped` may all be true. The
reader never overwrites one fact with another or invents a successful empty
answer from null capture.

The original publisher described below derives observations from actual retained
owners after required native/body retirement. Unknown or active native custody
remains held, with only the original physical control/cut used for publication.
Cleanup DATA inspection after logical stop cannot admit new work or renew the
cut. No snapshot represents all source/parent/caller jobs joined, nor can a
copied `joined` label establish that proof. Actual Node terminal reception and
conservative accounting remain under `PEER-COLLAB.4.4.6.5`.

Three selected Rust and three Python controls pass. Nineteen independent
Rust/Python canonical byte-interchange cases cover all three thread states, twelve
monitor outcomes, signed exit bounds, nullable observations and a prior answer
with later fault/stop. Controls reject malformed/missing/duplicate/open fields,
wrong scalar representations, impossible answer claims, wrong context, partial
and extra frames. Valid JSON padded to1,024 payload bytes passes; the same valid
record at1,025 refuses. Errors have fixed text without supplied values;
snapshot debug output omits labels. The Rust controls use the public crate-root
API and consume the actual independent Python child's exit/output. These are
DATA codec checks, with no original publisher/receiver/VM/SDK/Node/source/paid/
accounting qualification.

The original source now publishes that lifecycle snapshot without supplied DATA:

```python
# Complete original flow and actual VM join; publish any answer before this call.
publication = source.publish_lifecycle()  # No body, result, pipe, target or cut.
snapshot = publication.snapshot
assert publication.published and publication.retired  # Local send/loan DATA only.
assert snapshot.work_stopped
assert source.retained_lifecycle_publication().is_same_publication(publication)
```

The once ledger and actual invoking thread are retained before guards or any
byte. Entry ends work admission. Snapshot derivation requires retired original
Call flow, fixed VM job and answer publisher, plus quiescent read/stage/Call/
export operations for every retained producer, including partial preparations. A proved unattempted VM job may retire without a native
join; an attempted job requires its actual consumed join. Unknown VM/parent
start, active body or unresolved loan raises the original pending custody before
emitting. Calling too early consumes this once attempt with no frame; the fixed
coordinator must finish the original custody before invoking it. This method
does not perform native joins or retry a refused lifecycle publication.

Only the actual retained Call/VM/job/answer/stop/error owners supply fields.
The complete original predecessor chain, each staged/Call/export binding and its
length are checked and pinned across selector waits. Source sequence comes from
the last actual completed Call binding, never pool capacity or a supplied count.
A partial later preparation supplies no invented Call. Capture metadata comes from
the actual retained immutable VM result; incomplete raw failure capture stays
available privately through the original VM's `captured_data()`, without an
invented reaped/verified result. A failed query can yield a joined-thread
snapshot with null Call/capture. A join fault can retain real completed capture
while the local flow remains incomplete. Neither yields usage or completion
credit. Snapshot flags describe their derivation time; a later send or cleanup
fault stays private without rewriting bytes already sent.

Logical work stop and closed source files permit only bounded cleanup DATA
inspection. The publisher rechecks the original live typed control, Ready and
received Execute, sole writer/read roles and unchanged first cut. It reopens no
input, profile or work file and admits no command or source use. Both normal
stopped work and already-closed source scopes can report through the still-held
original control. Physical failure or original expiry refuses; no replacement
cut is introduced. Checks remain cooperative, without a hard real-time syscall
guarantee. An existing original parent reader can remain active; this snapshot
claims no parent, caller, source or all-jobs join.

While the lifecycle body or logical token is active, source close raises
`MailboxLifecyclePending` and preserves still-open outer scopes. Startup finish
also preserves the control. This pending type belongs to the existing producer
pending family, so original coordinator error handling recognizes same-root
custody. Its `finish_cleanup()` stops admission and releases only an ended
original token. It sends nothing, performs no join and closes no outer scope.
An interrupted post-send token release can leave historical `published: True`
with pending cleanup; retry releases the token without sending again. The
caller joins any invoking thread and separately stops/joins the parent, closes
source scopes and finishes startup.

The publisher retains the actual first/private causes across alias loss. A
focused control found an error-list defect: promoting an earlier source-close
exception to primary before a later partial-send error listed the same first
object twice. Initial source-cause aggregation now deduplicates by identity,
preserving the original close exception once and the distinct later send
exception. No error is erased, replaced by its text, or turned into success.

Twenty-two focused native controls pass with full413,136-byte original input,
actual original pipes/threads and diagnostic first-Call guest/quiescent peer
children. They cover prior answer, stopped/closed files with reopening disabled,
query/join faults, unknown VM/parent starts, premature publication with no bytes,
known absent/unattempted/constructor-failed jobs, short writes/EAGAIN/EINTR,
zero/partial writes, privacy change, original cut crossing after wait, active
close, duplicate invocation, interrupted token release and the actual consumed
source-close/partial-send cause sequence. All actual children and caller/reader/
launcher threads join, and descriptors drain. Metadata-only cases query/spawn
no runtime child. Fresh private lookups remain empty and synthetic credentials
remain unopened. These controls qualify the publisher component. Its coordinator
is described next and now used by the fixed main. Actual VM/SDK/Node/SQL/source/
provider/paid/accounting, public selection and full verification retain separate owners.

The fixed coordinator consumes an original prepared startup after Ready and
actual received Execute. Its API accepts no source, callback, body, command,
descriptor, target, result or deadline:

```python
# Original preparation/Ready/received Execute are already complete.
# Leave parent, producer, first Call, VM job and publishers unclaimed.
coordinator = startup.run_coordinator()
assert coordinator.caller_joined and coordinator.retired
assert coordinator.completed  # Local flow/send/cleanup DATA only.
assert coordinator.result is source.execution_result
assert startup.retained_coordinator().is_same_coordinator(coordinator)
```

Startup retains the coordinator before guards or Thread construction. It retains
a fixed actual first-Call caller thread before native start, distinct from the
VM job and sole parent reader. Only that caller may claim the first-Call/producer/
VM-job factories; only the active coordinator may claim its parent or answer/
lifecycle publishers. Concurrent duplicates refuse without stopping or changing
the original operation. Already-claimed components refuse before adoption or
cancellation. Source close and startup finish preserve all scopes while the
coordinator owns active or unresolved custody.

The normal order is original parent start, fixed caller start, actual caller
join, original Call-flow/VM retirement, answer publication, once lifecycle,
actual parent join, source close and physical startup finish. Native joins occur
without holding source, startup or coordinator state locks. A caller exit event,
retained result or previous interrupted join does not replace its consumed native
join. Known caller-constructor failure proves no native attempt; a start exception
after native attempt remains uncertain even while the thread has no identity.
Uncertain caller, parent or VM custody returns before consuming the lifecycle
attempt. No outer files or control descriptors are closed on that branch.

`MailboxCoordinatorPending` retains the actual coordinator/startup across alias
loss. Its `finish_cleanup()` stops work and consumes only original native joins,
ended publisher loans, the first lifecycle attempt when retirement finally
permits it, and outer closes. It never starts a caller, VM, Call or answer and
never renews the original cut. A late actual native start can acknowledge the
held thread; its original work guards still reject canceled work. Cleanup before
acknowledgement stays pending. Interrupted parent join after a full lifecycle
send resumes the join and closes without sending again. Repeated completed
cleanup preserves and reports errors without another native start, send or close.

Actual first causes precede shared stop, remain first by identity, and retain
distinct later query/send/join/close failures. Same-root pending markers describe
custody rather than extra native failures. A completed send remains historical
DATA when a later loan release, parent join or native close fails. The earlier
lifecycle snapshot then describes its earlier observation time; it is not
rewritten to claim a later failure. `retired` means this coordinator's actual
custody and closes were consumed, including consumed closes that reported errors.
`completed` additionally requires no retained failures and complete local flow,
answer and lifecycle sends. Neither establishes Node receipt, source completion,
successful provider work, usage, known-unused accounting or a refund.

Twenty-two focused native controls pass with full413,136-byte original input,
actual original pipes, the diagnostic first-Call guest and separate quiescent
eight-lease peer. They cover complete ordered output, active duplicates and
close, missing Execute, original expiry, preclaimed components, parent EOF/extra
input, caller constructor failure, delayed uncertain caller/parent/VM starts,
interrupted caller/VM/parent joins, actual query and answer faults, partial
lifecycle failure, first-query/later-send ordering, interrupted lifecycle loan
release, and consumed source/control close errors. All native threads and
children join; descriptors drain, private lookups remain empty and credentials
remain unopened. The two native close-error cases preserve distinct actual
exceptions once while closing each original scope once. The fixed main now
dispatches matched Execute to this coordinator. Its actual pinned VM/SDK diagnostic
positive is described next; original Node producer/source proof remains under
`PEER-COLLAB.4.4.6.4.3.4`; Node terminal reception remains under
`PEER-COLLAB.4.4.6.5`, with post-feature full verification separately owned.

The fixed-main expiry control uses the standard five-second fixture window.
It observes Ready, keeps the parent channel open and lets the original deadline
elapse before any Execute. It checks refusal and cleanup with no runtime start.

#### Exercise the unchanged fixed main with the pinned VM and SDK

`scripts/probe_harness_mailbox_worker.py` now drives the literal no-argument
`harness_mailbox_worker.py` in its own native process with the actual isolated
interpreter, null stdout/stderr and fresh empty private lookup. It sends the
physical bootstrap, full opaque input and matching Execute under one original
30-second startup cut. It substitutes no runtime, VM image, metrics or main
wrapper. The existing pinned HVF VM uses its actual firmware and SDK to issue
the first request through the original producer and eight-descriptor export.

A separate quiescent diagnostic peer receives those actual eight leases, reads
the held request FD, checks the Call's length/digest and independently compares
the SDK's final user text with all original input bytes. Its fixed SSE response
returns on the private reply pipe. The actual main delivers that response to
the VM, joins the VM job, publishes the bounded answer followed by lifecycle,
and consumes its native cleanup. The driver waits for both worker and peer;
it also checks fixture-thread, socket and parent-descriptor closure. The
lifecycle fields remain snapshot DATA; the retained actual process waits and
independent input/request/answer observations are separate evidence.

After checking actual host RAM headroom and admitting one monitored VM job,
run with the current qualified mailbox boot-artifact directory, for example:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_worker.py \
  target/harness-gateway-probes/guest-composite/f7fa13e6ec564b42b6b6b700e6268427
```

The probe retains its report, full original input, received Call, SDK request,
peer observations and answer under a fresh private
`target/harness-gateway-probes/mailbox-fixed-main/<id>`. Nonzero exit or
`diagnostic_qualified: false` refuses the diagnostic. The current actual positive
has 413,136 input bytes, a 511,115-byte SDK request, all eight source leases,
1,181,558 fixed SSE bytes and the complete 65,536-byte answer. Worker and peer
exit0; the lifecycle reports joined/reaped completed VM observations. Host
network canaries pass before and after; the fixture receives zero provider
POSTs, and no credential file is installed. Thirty-six focused controls cover the
report judge, foreign/mismatched labels, false cleanup/authority claims, strict
integer types, bounded/partial/expired pipe reads, the actual bootstrap roles
and refusal of invalid peer paths before even an error-log write. They also
falsify the parent-stop, source-refusal and current-request claims below.

This is one pinned native diagnostic positive, not an original Rust Node/source
grant or a TLS/provider/paid/accounting qualification. Parent stop is covered
next, followed by private-response and current-request refusal. Original Node/SQL/source
coupling and fresh grants remain under child3, terminal reception under
`PEER-COLLAB.4.4.6.5`, and post-feature full verification under `.4.4.9`.

#### Stop the actual VM through the original parent pipe

The same diagnostic now accepts two driver scenarios, while its fixed worker
main remains unchanged. After fresh RAM admission for each native job, use:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_worker.py \
  --parent-stop parent-eof \
  target/harness-gateway-probes/guest-composite/f7fa13e6ec564b42b6b6b700e6268427
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_worker.py \
  --parent-stop parent-extra \
  target/harness-gateway-probes/guest-composite/f7fa13e6ec564b42b6b6b700e6268427
```

Both scenarios first receive the real SDK request and eight actual source
leases and independently match the full original input. The peer keeps its
reply writer and leases open without sending any response. The driver then
closes the original parent input or writes one unexpected `!` byte. It reads
the complete terminal stream and consumes the actual worker wait before
releasing the peer with a cleanup-only command. This ordering excludes source
EOF as the stop stimulus. Cleanup closes all eight leases and waits for the
peer; fixture-thread/socket and parent-descriptor checks also pass.

The two current native controls pass with one 434-byte lifecycle frame, zero
answer bytes, worker exit1 and peer exit0. The VM thread is joined, its direct
child is reaped and group signals are confirmed; its outcome is `cancelled`.
The VM's own exit status is0 in both observations. That status alone cannot
establish a completed answer, successful work or known-unused accounting.

The lifecycle honestly retains `output_complete: false` and
`final_cpu_observed: false`. The monitor checks cancellation before its next
sample/drain, then signals and reaps; it does not invent completion observations
after cancellation. The positive judge still requires completed output and a
final CPU observation, while these stop controls require their actual false
values. Both require the actual native joins and independent request/lease
observations. The raw `terminal.frames`, input, request and report remain in
the private diagnostic directory. Copied lifecycle fields cannot grant source
use, successful Node receipt, budget credit or a refund. Original source and
full qualification remain under the separate owners above.

#### Refuse private source responses through the actual VM

The same driver has three source-refusal scenarios. After fresh RAM admission,
run one case at a time against the current qualified artifact directory:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_worker.py \
  --source-refusal source-foreign \
  target/harness-gateway-probes/guest-composite/f7fa13e6ec564b42b6b6b700e6268427
```

| Case | Private response offered after the actual SDK request and eight leases |
| --- | --- |
| `source-eof` | Close the reply without sending metadata or body. |
| `source-foreign` | Change only the metadata's Call request digest; offer the same complete valid SSE body as the positive. |
| `source-truncated` | Send all of that valid SSE with its correct digest, while declaring one additional body byte. |

The driver keeps the original parent input open through the actual worker wait
and sends no post-Execute bytes. Parent EOF or unexpected parent input therefore
cannot explain these refusals. The main remains the literal no-argument worker;
runtime, firmware, metrics and the original 30-second cut stay unchanged.
Each peer independently reads the actual request FD and matches the SDK's final
user text to all 413,136 original bytes before it sends the selected stimulus.

All three current native cases pass with one 434-byte canceled lifecycle frame,
no answer, joined/reaped VM, worker exit1 and peer exit0. Input/boot verification
and group-signal confirmation remain present; output-complete/final-CPU fields
remain false. Eight leases, worker/peer waits, fixture-thread/socket and parent
descriptors are consumed. The separate native positive still returns its full
65,536-byte answer. These results qualify only these diagnostic paths; original
Rust/source grants and full feature qualification retain their separate owners.
Two current-request file controls are described next.

The foreign case offers all 643 metadata bytes and records 66,179 total bytes
written before the reader closes. Among these three private-response scenarios,
expected `EPIPE` is accepted only for the foreign case and only after complete
metadata was written; its exact partial
write count is retained. The incomplete-body case writes all 1,181,558 valid SSE
bytes, with metadata declaring 1,181,559. Its refusal cannot be explained by
invalid or shortened SSE supplied to the SDK: the producer first requires the
complete declared private body. The raw metadata, intended body, actual write
count and terminal transcript are retained beside each report. Intended bytes
and partial writes establish no full response delivery or source completion.

#### Refuse changed current request files

`harness_provider_fixture.HeldBytes` holds each bounded private regular file
through a native owner. The owner is allocated before the descriptor-relative
`openat` and takes the result before Python can publish a field or receive the
returned object. It keeps fixed read-only, nonblocking, no-follow and close-on-exec
flags. Existing private-directory, same-volume, single-link, ACL, current-name,
metadata, extent and exact-byte checks still apply. `fd` exposes a borrowed number
for inspection and I/O; it does not transfer custody. For example:

```python
with HeldBytes(work, 'request', expected, maximum=limit) as held:
    held.check()
    held.rewind()
    # The retained native owner keeps held.fd alive through this scope.
```

Native member cleanup also covers loss of the returned object before normal
`ExitStack.enter_context` registration. Explicit close claims the native slot
before the syscall and never retries an ambiguously closed number. If constructor
validation fails and explicit cleanup also fails, `BaseExceptionGroup` preserves
both original exception objects in that order. Automatic destruction preserves
an exception already unwinding and reports a native close error separately.
References, including retained exception tracebacks, can prolong an owner's
lifetime; this is not prompt collection while those references remain live.

Five focused controls pass: actual interruption before field publication and
before context registration, live file flags/lifetime, native close error with
descriptor reuse, and combined constructor/cleanup error. The interruption
controls independently census only their own native file descriptors, release
their trace references, and preserve an unrelated canary. Both interruption
cases reproduced real leaks before the repair. The existing file/directory
close-reuse control also passes. These establish the named `HeldBytes`
boundaries, not every private-store constructor, simultaneous OS close failure,
whole VM cleanup or full Native qualification. See the native build prerequisites
in [the building annex](annex-building.md#native-ownership-for-private-harness-files).

The helper's source/cache validation directories now have native ownership too.
Two additional controls reproduced actual directory leaks through the original
`HeldBytes` invocation, during directory publication and before context
registration. All four repaired directory controls pass: both interruptions,
live acquisition, and preservation of the exact primary plus two distinct cleanup
errors while draining both directory owners. Independent directory-inode censuses
exclude existing handles and preserve an unrelated canary. Five native/cache
controls also pass, including a cold interpreter refusing an extended parent ACL
before usable file acquisition. The verified library image remains owned until
interpreter shutdown; full directory/ACL/source/ABI checks precede usable
acquisition. These establish the helper validation scope, not general
private-store constructor/reader interruption safety. The selected known normal
Worker Native refresh for this directory repair now passes in 13.88 seconds:
two ordered TLS Calls, the full 65,536-byte answer, once accounting, retained
canceled observers, joined native roots, report acceptance/retirement, collection
and fresh Empty all retain their original assertions. The earlier 6.44 GiB RAM
refusal started no build/test; this later run was freshly admitted at 12.89 GiB
against the unchanged 8 GiB floor. One selected synthetic integration result
does not establish full runtime qualification or a historical EOF cause.

The preceding regular-file repair also passes the selected actual known normal Worker Native
control through the original isolated preparation and source mains. Both ordered
TLS calls and the full 65,536-byte answer complete, with original root joins,
once accounting, retained canceled observers, report acceptance, retirement and
collection. The selected test passes in 14.78 seconds with the original profiles
and cuts; no runtime or fixture source changes were needed. This is one synthetic
loopback integration result, not full Native qualification or an explanation of
the separately owned historical EOF failures.

The corresponding normal Worker refusal control passes in 11.02 seconds. After
the first actual TLS Call completes, the second Call's current-state gate refuses.
The original not-schedulable cause survives cleanup and repeated Offline ticks;
the retained unknown report has unknown usage, full resource holds, no charges
and its original slot. Cleanup reaches `Joined`. That same report is accepted
and retired, its Original is collected, and the next poll observes fresh Empty.
Those native-owner and fixture sources were unchanged during that check. This qualifies the named
current refusal path; the historical EOF cause remains open.

After the actual SDK request and eight leases have been received and all input
bytes independently matched, two more driver scenarios fault only that fresh
private request file. After fresh RAM admission for each job, run one at a time:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_worker.py \
  --current-source request-replaced \
  target/harness-gateway-probes/guest-composite/f7fa13e6ec564b42b6b6b700e6268427
```

| Case | Change to the actual staged request |
| --- | --- |
| `request-replaced` | Atomically replace the named file with identical bytes in a fresh inode; the held old inode becomes unlinked. |
| `request-mutated` | Rewrite the same inode with equal-length JSON that differs only in top-level field order; its decoded values stay equal. |

The helper first verifies the actual received work/request FDs, read-only lease,
same-volume private directory and preserved original raw copy. It writes only
within this diagnostic's own request work. A separately retained `HeldBytes`
guard refuses afterward: `single-link regular file required` for replacement,
and `held private fixture bytes changed` for rewrite. These are that independent
guard's observations; the fixed main's result is observed through its actual
exit and lifecycle. The old and named bytes, inode identities and helper-scope
closure observations remain in the report's `mutation` field and raw artifacts.

Both cases offer the same valid SSE and matching Call metadata as the positive.
The parent input remains open through actual worker wait, with no post-Execute
bytes. Early reader-close is allowed here because the current-file guard can
refuse before accepting reply bytes. The actual current controls each write
65,536 bytes before reader-close, publish one 434-byte canceled lifecycle with
no answer, and finish worker exit1/peer exit0 with the VM joined/reaped. All eight
leases and mutation/fixture/parent descriptor scopes are consumed. The separate
native positive still returns the complete 65,536-byte answer.

The lease snapshot reports false currentness after these deliberate faults;
that DATA grants no use or cleanup authority. Actual leases still close, and
output-complete/final-CPU-observed flags stay false after cancellation. The original main, firmware,
runtime and 30-second cut are unchanged. This qualifies these two request-file
diagnostic refusals. Original Rust/source admission, usage, accounting and full
feature verification remain under their separate owners.

Environment preparation claims before SQL waits and retains the installed program,
private work/cache and actual `Command` before the final wait. Canceled or failed
preparation cannot issue another environment; any constructed resources remain on
the original claim. Completion and independent checks recheck actual source files,
credential/input/root/cut and environment after awaits. No command mutex spans a
wait. The terminal builder retains no original slot, Host, key or native job.
Neither the command nor a stdio/argument/path/deadline setter is publicly exposed.

The separate `target/mailbox-source-workers/worker-*` family is private700 on the
repository volume, with a new empty Python lookup. Its command uses the actual
installed program, isolated `-I -B -S -X` flags, that lookup prefix and the literal
source main. It clears inherited environment and supplies exactly PATH, LANG,
LC_ALL, HOME, TMPDIR, XDG_CACHE_HOME and PYTHONNOUSERSITE; writable locations derive
from its private work. Stdio is null until the later fixed role handoff, and an
independent process group is configured. Checks retain and recheck the original
cut; no replacement cut enters the builder/check API. The preparation worker's
existing environment stays unchanged.

Three focused physical tests pass: exact native program/arguments/main/cwd/
environment and distinct same-volume private resources, cache contamination
refusing both check and builder while another environment remains valid, expired
construction, and the existing preparation environment. Original-input APIs
type-check. Both source records remain unchanged; only five reviewed Rust hashes
change in the470 selected premises, preserving qualification identifiers. Source/
native jobs and key retirement are described above; clock/eight leases/Ready,
current grant/producer/VM/composed/full proof remain later.

Original child cleanup joins the actual registered native readers before
traversing every actual request/input credential cell, including incomplete
factories; it fabricates no complete alias. Other file guards can remain held
until owner drop. The fixed terminal native key consumer and its original registry
now exist; the original source path remains unselected. Actual source use still
requires its own original admission/custody/join
before any completion or known-unused proof. Key closure or `Joined` DATA never
refunds a maximum, establishes unused work or grants provider/paid access.

The real-key liveness control first fails with the long mutex-held borrow,
then passes with independent current checks while the native loan is still held.
Eight focused cell/loan controls pass, including exact512-byte-key header/EOF,
once/duplicate preparation, same-thread close refusal, other-thread close wait,
original expiry, private-slot loss/file retention, panic and actual mutex poison.
The directly affected actual private-key FD/name/first-cut control also passes.
Earlier schema/privacy/reflection controls retain their recorded scope; no full
verification or successful original Call factory is implied. All native test
threads join. These private fixtures construct no original Node/Call owner and
establish no provider use. Decision and evidence:
`docs/decisions/2026-11-10_key-custody-allows-current-metadata-checks.md`.
The provider Unicode negative now
uses a valid accepted body with one asserted malformed metadata string, and the
real pinned Ready/pending-reader cleanup regression passes. The actual original
credential factory and registered-key drain compile but still await a successful
native Call for their positive/foreign/current/cancellation/alias/cleanup proof.
The fixed main now has diagnostic-child first-Call controls, while the route
stays publicly unselected. Those controls do not qualify this original Rust
credential factory, actual source/provider dispatch or full runtime behavior.

#### Validate raw mailbox requests for a private source consumer

The Python `harness_mailbox_request_inputs.MailboxValidatedRequest` prepares
physical request validation for the future fixed source consumer. It accepts
an actual held `QualifiedProviderProfile`, bounded raw request bytes and closed
`MailboxCallData` labels. It creates no original Node or received-Call owner:
actual source FD matching, current Node admission and once dispatch still belong
to the original host path.

```python
request = MailboxValidatedRequest(profile, raw_request, call_data)
request.check(profile)
assert request.encoded is raw_request  # original JSON bytes, no re-encoding
with CredentialLease(profile, request, deadline=original_cut, cancel=original_event) as lease:
    # Physical private key preparation only; no provider dispatch occurs here.
    lease.check()
```

The request must match the Call's exact byte count, raw SHA-256 and output-token
declaration, with a maximum of 2,097,152 request bytes and 2,048 output tokens.
The fixture constructor requires the held model `reasonbraid-probe-model`.
The fixed system source uses
`MailboxValidatedRequest.for_system_profile(profile, raw_request, call_data)`
and requires the body model to equal the held operator model. Each physical
source matcher checks the request's validation family. The sole wider final user text
must contain a valid complete mailbox envelope whose unchanged UTF-8 bytes match
the Call's whole-input digest. Every other field retains the closed bounded
text/local-function subset, including remote-input/tool/reference refusal.
Unknown/duplicate fields and wrong types refuse. Accepted whitespace and JSON
escape spellings remain byte-for-byte intact. The Call's work label is validated
as DATA; this constructor does not open that path or establish its source origin.

A separate canonical decoded shadow serves credential-reflection checks only.
The existing private `CredentialLease` accepts this exact request family after
checking it, and refuses reflected keys even when their ASCII characters were
escaped in the raw JSON. The request retains the same protected profile identity
and captured Call labels; its current check refuses a foreign equivalent profile,
changed labels, bytes or shadow. It is read-only, noncopyable and nonserializable.
Neither validation nor a later check chooses or renews a clock. The generic
`ValidatedRequest` keeps its existing input limits and canonical behavior.

Eight focused physical controls pass full raw input/noncanonical spelling,
Call/schema/extent/digest/final-user/reflection refusal, profile/label identity,
actual private key and anonymous header-pipe custody, precancel/tamper refusal
before key open, key-name/first-cut checks, and exact operator-model binding.
Nine existing credential controls
also pass. No provider child, source worker, original received Call, paid use or
full native consumer qualification is established by these fixtures.

#### Preserve full mailbox responses in the private fixture transport

The physical `MailboxPreparedFixtureCall` binds the actual validated raw request,
private key lease/header pipe, runtime, body FD, certificate FD, private work and
fixed loopback TLS fixture port. Its consuming method accepts no result, Child,
replacement deadline or command from the caller:

```python
call = MailboxPreparedFixtureCall(lease, stdin, runtime, body, ca, port, work)
result = call.dispatch_completed()  # trusted physical fixture operation
response = result.response_body_for(request)  # exact same request instance
```

This primitive supplies no original Node permission. The future fixed consumer
must receive its original once grant before invoking it. The call consumes its
private once state before checks or I/O, retains original errors, and joins any
pending actual child cleanup before unwinding its borrowed inputs. It uses the
earlier of the existing key-lease deadline and a six-second native operation cut.
The actual key still goes only through anonymous stdin; fixed TLS1.3/no-redirect/
loopback/synthetic-key restrictions and held source checks remain in force.

The validated mailbox request family admits up to 2,097,152 SSE body bytes.
Metadata stays bounded at 1,024 bytes and stderr at 8,192 bytes with an empty
diagnostic required for acceptance. The fixed combined capture ceiling is
2,106,368 bytes. Other monitored admission rules still apply, with sampled direct
process guards and unknown peak/whole-tree usage. Generic request/response and
ordinary monitored-output limits retain their earlier ceilings; the public
legacy metadata parser also keeps its one-MiB response limit.

SSE framing, UTF-8, bounded event structure, key reflection and actual originating
lease checks still precede completion. Completed response DATA retains the
original admitted body and request identity after key cleanup. It proves neither
billing nor a completed agent turn. A maximum valid escaped 65,536-byte answer
uses 1,181,558 SSE bytes in the existing fixture, which fits the mailbox family.

Eight focused controls pass family bounds, exact two-MiB/+1, legacy refusal,
decoded reflection, once consumption/first cause, fixed FD/argv/current callback,
closed capture admission and incompatible fixture-selector refusal. Three more
diagnostic DATA/selector controls pass. These use controlled process DATA and
establish no native child success. The dedicated native command is:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_transport.py
```

Its first actual run refused before material child creation on uncalibrated
macOS27.2.1. Public-counter and eight-case monitoring proof now passes for that
exact host, and production support includes it. The unchanged diagnostic then
passes on the actual qualified host in0.982s:413136-byte input,481991-byte raw
JSON request,1181558-byte complete SSE response for the65536-byte escaped answer.
The fixture observes one matching POST over TLS1.3; the key is absent from the
request body and passed through anonymous stdin. All three actual native children
exit0 and are reaped with closed pipes; fixture threads, held descriptor numbers,
credential lease and stdin close, with no private cause. Raw request/key files
remain unchanged, and a second dispatch refuses. This is a fixed synthetic
physical transport diagnostic; its report grants no original Node or spending
authority. Diagnostic-child execution in the fixed mailbox main does not qualify actual
received Call/source FD matching, fixed source main, original consumer/grant,
VM/paid/accounting/composed/full qualification remain separately owned.

#### Retain the local call allocation

The source adds `MailboxHostLocalIntent::reserve_local_call(maximum)`. The
pure maximum check uses the same finite one-call, positive-wall and2MiB byte
bounds as the Journal API. Before a local/SQL check can wait, the actual host
chooses a typed key and retains its private call slot and maximum. All unresolved
allocations count toward the original held call budget and an additional1,024
retained-slot ceiling. Checked totals include every retained maximum in the
original resource and byte envelope; known oversized requests refuse before
registration. This is a practical object-count ceiling, not a measured
physical RAM or throughput guarantee. No extra root reservation is made.
The invocation also captures the first monotonic call origin before its registry
wait. Checked addition of that maximum's wall duration, capped by the original
root cut, produces the immutable call deadline; later SQL/source waits cannot
start a fresh lifetime.

```rust
let pending_call = intent.reserve_local_call(maximum).await?;
let call_intent = pending_call.record_local_intent().await?;
call_intent.check_local().await?; // local as-of check, no source-start permit
let held_data = call_intent.hold();
```

The pending handle is returned once after the exact original data write and
post-wait checks. Its consuming intent method claims that slot before the next
wait. Returned hold/marker data is retained in the actual slot before another
await can lose the caller. A copied data snapshot, phase, count or row cannot
construct either handle. Slots have no strong Host/Node backreference, so retained
handles do not create a registry ownership cycle.

Allocating, Held, IntentClaimed and IntentRecorded describe local call lifecycle
only. `retained_call_count()` includes canceled or uncertain allocations even
when no data row was written. No failed allocation, handle drop or marker receipt
implicitly releases capacity, refunds a maximum or authorizes retry. Separate
original known-unused/completion proof must resolve it. Actual source/profile/
credential/current server checks, native producer/Child/join, usage and accounting
remain separate gates before opt-in.

The changed source compiles and its original lifecycle control passes:
competing allocations produce one call, known oversized requests create no slot,
and canceled allocation retains capacity despite zero DATA rows. The directly
affected original DATA/maxima control also passes from that restored-source
binary. Focused compatibility now also passes the Core identifier controls,
the actual schema17 journal inspection CLI and the exact older-writer event
INSERT/replay shape. The retained earlier Node binary opens the current migrated
journal and explicitly permits the one mailbox-call expansion before reaching
an intentionally unavailable server. Its exact source revision is unknown;
this proves that binary's journal-open compatibility, not enrollment. Actual
source/opaque-carrier/producer and full qualification remain separate gates.

`MailboxHostCallLocalIntent::prepare_source_binding().await` now claims one
source-preparation binding on that actual original call before current/SQL waits:

```rust
let source_binding = call_intent.prepare_source_binding().await?;
source_binding.check_local().await?;
let first_call_cut = source_binding.monotonic_deadline();
let alias = call_intent.retained_source_binding().expect("complete binding");
assert!(alias.is_same_source_binding(&source_binding));
```

The sealed `PreparedMailboxHostCallSource` is a local budget association. It
accepts no copied receipt, path, credential, clock, root or replacement hold.
The actual Call retains its slot without a Host backreference. Its check verifies
original registry/slot membership, recorded intent, whole hold and current local/
SQL state, then checks the same call cut after the last wait. Canceling a check
preserves the complete binding. Canceling an incomplete factory preserves
`Claimed`, creates no complete alias and permits no retry. `Held`, hold DATA and
a retained alias remain observations even after expiry; `check_local()` refuses
when SQL returns beyond the first cut. Nothing releases capacity or authorizes
source use, credential reads, provider work or accounting.

The focused original HTTP/SQLite control passes simultaneous claims, complete
aliases/handle loss, canceled current checks, SQL held across the first call cut,
and canceled factory custody on another actual original. It also retains its
existing lifecycle/cleanup checks. Its expanded debug test polling stack was
diagnosed from native crash/disassembly and repaired by joining independently
polled control tasks with the same actual owners and assertions. Stack settings
remain unchanged. Actual received Call/private credential association and
producer/source-use/full qualification remain separate work.

### Close an actual original before dispatch

`Node::close_mailbox_original_before_dispatch` freezes a local named refusal on
that Node's actual retained original. It accepts `MailboxBeforeDispatchReason`
with LocalAdmissionRefused, InputUnsupported or RuntimeUnavailable; an execution
failure is not a pre-dispatch reason.

```rust
let closed = node.close_mailbox_original_before_dispatch(
    &retained,
    MailboxBeforeDispatchReason::InputUnsupported,
).await?;
let saved_data = closed.saved_report();
// Actual closure already committed any known-unused local release.
// saved_data grants no additional credit, report RPC or input ACK.
```

The actual live slot fixes one attempt ID, event ID, reason, report and first
recording instant before its first closure write. The report uses Ordinary
disposition and explicit zero counts in every dimension because no producer has
started through this slot. Closure shares preparation's lock and blocks further
preparation as soon as that intent is chosen, including while storage is pending.
An earlier prepared alias cannot bypass that live closing state.

The full original still requires its existing immutable claim intent. An Offline
Node can persist local closure without a receipt RPC, fresh local policy or a
server CheckStart. A new unprepared original needs no budget reservation merely
to be refused. For an already reserved original, actual never-hosted closure
records explicit zero charge and releases local held resources and its concurrency
slot. Its full hold row, first deadline and cumulative root admission remain
immutable history. Closure grants no execution or continuing authority.

The actual Node supplies a private borrow of its retained first choice and
expected optional hold under the original mutex. Its journal mode freezes the
terminal transition, event binding, full report and any zero settlement/immutable
marker in one write transaction. Exact replay verifies the same first timestamp
and complete settlement; it cannot promote an older DATA report. The public
`Journal::record_mailbox_before_dispatch_report` remains a DATA-only writer.
Both paths check Prepared or FailedBeforeDispatch inside their own transaction,
including on replay.
A caller's earlier Prepared read cannot bypass a Dispatch that wins before the
write. The general `record_mailbox_report` DATA API still supports known
post-dispatch outcomes; using it alone supplies no original completion proof.

Cancellation or an SQL failure leaves the first closing intent on Node's actual
slot. Retrying the same reason persists that same intent; a changed reason
refuses. Report- or settlement-insert failure rolls back terminal, binding, report and
accounting together. An uncommitted or rolled-back transaction retains the full
reservation. After an uncertain commit, retry verifies the same first settlement.
Once confirmed, missing marked history refuses without recreating it from the
live report copy. Possible dispatch or recovery unknown refuses pre-dispatch
closure and retains full applicable holds. Opening the same journal in a new
Node creates no live original or closure owner.

`ClosedMailboxOriginal` has private fields, no Clone/serde/public constructor,
and exposes only its actual live original and saved report DATA. Once its exact
report is accepted, [controller retirement](#retire-a-completed-durable-controller-cycle)
removes its scheduling and live registry aliases using that same actual closure.
Retirement does not repeat unused settlement. Outer errors
have fixed diagnostics and separately retained native causes. This entry sends
no report, ACKs no input and changes no central reservation. Saved report and
receipt DATA never grant additional local credit. Public/legacy before-dispatch
reports keep full holds; absent or conflicting settlement history is not repaired.
A no-hold closure checks that no hold or accounting marker appeared behind it.

This known-unused path requires that the actual original never acquired a host.
Any attached host still returns HostOwned; use the separate actual-host
`record_mailbox_host_unused` operation described earlier while it remains eligible. Possible dispatch and recovery unknown retain all
applicable holds. Actual joined known completion and fixed report delivery have
their separate interfaces described earlier.

Five focused controls pass: actual Node HTTP/SQLite closure plus four ledger
controls. They cover blocked cancellation/Offline exact retry, report/settlement
fault rollback, zero charge/hold/slot release, immutable history/reopen, no-hold
refusal, public DATA refusal and newly available competing admission. These
before-dispatch checks start no VM/provider; complete feature qualification is
still separate. PEER-COLLAB.4.4.6.3.3.1 owns the result.

### Observe live custody separately from recovery history

`Node::inspect_mailbox_original(command_id)` returns body-free local DATA with
separate `live` and `history` fields. It reads checked command/attempt/report
history in one SQLite read transaction. When an actual live slot exists, it
also compares the original request/full command and any confirmed attempt,
report and full hold with that slot. It waits for the same preparation/closing
lock; it does not interrupt an operation to guess its result.

```rust
let observed = node.inspect_mailbox_original(command_id).await?;
match observed.live {
    Some(MailboxLiveStage::Closing) => {
        // The actual slot retains an intent; its writer has not confirmed it.
    }
    Some(MailboxLiveStage::ClosedLocally) => {
        // Confirmed local closure; saved report DATA still grants no credit.
    }
    None => {
        // History alone cannot supply a live original or another paid attempt.
    }
    _ => { /* Read-only retained/attempt facts. */ }
}
```

| Live stage | As-of fact |
| --- | --- |
| Retained | The actual receive remains in this Node; its slot has chosen no attempt. |
| AttemptChosen | The live slot fixed an attempt ID; its journal writer has not confirmed it. |
| AttemptRecorded | That same live slot confirmed its attempt; historical state remains separate. |
| Closing | The live slot fixed a closing intent; it remains unconfirmed, even if a matching row is already visible. |
| ClosedLocally | The original writer confirmed local closure and the stored first report matches its retained intent. |
| HostAttached | The actual original slot retains its one host context; this grants no producer permission. |
| HostTerminalPending | The host fixed its first terminal report and closed startup; its writer has not confirmed the report. |
| HostOutcomeUnknown | The original host writer confirmed its immutable unknown report; full holds remain reserved. |
| HostClosedBeforeDispatch | Actual retained host's unused writer confirmed its first named refusal and zero local settlement; no Native join is implied. |
| HostCompleted | Original completion and native root joins preceded the confirmed known report and local settlement; unknown dimensions remain held, measured dimensions are charged, and the local slot is released. |

`history` is Unrecorded or Command with the original request ID and optional
checked `MailboxAttemptSnapshot`. It includes boundary/history facts and any
report event ID, without command body or report payload. A live AttemptRecorded
stage can coexist with historical Dispatched; a pending Closing stage can
coexist with OutcomeUnknown. Neither supplies current eligibility. If the Node
is reopened, history can show a Prepared or terminal attempt while `live` remains
None. Reading it never registers an original or changes the recovery state.

An unknown command returns no live stage and Unrecorded. Unrecorded is an
observation, not permission for a new Claim. Missing marked original/report or
confirmed history refuses rather than becoming a fresh command or repaired row.
Outer diagnostics are fixed and native causes remain separately available.
The observation is cloneable DATA with no execution-owner constructor. No policy,
current lease or schedulability is required for this local read; no transport,
provider, ACK, recovery transition or accounting write occurs. These as-of facts
pin no future authority and release no hold. Historical CLI/remote inspection
and actual host integration remain separate work.

### Full-bound mailbox run and answer data

`GuestMailboxRun` describes a separate mailbox run with the complete validated
original `MailboxCommandData`. Its closed payload has only kind=guest_mailbox,
profile=darwin_arm64_serial_mailbox, version=1 and command. The profile string is
an internal run-spec name; no installed runtime, selected adapter or capacity
qualification follows from it. This preserves the full valid 64 KiB input,
original routing/root/reservation data and exact participant strings. Authority
and budget references in the command remain untrusted correlation DATA.

```rust
let run = GuestMailboxRun::from_command(retained.data().command(), original_cut)?;
let sdk_request_data = run.request();
let same_data = GuestMailboxRun::try_from(&sdk_request_data)?;
let outcome_data = GuestMailboxAnswer::from_bytes(&complete_output).into_outcome();
// No runtime/producer/current admission or accounting proof is created.
```

The distinct envelope has these finite encoded allowances:

| Mailbox run component | Bytes |
| --- | --- |
| Complete command allowance | 413049 |
| Fixed mailbox run wrapper | 87 |
| Complete payload, `MAX_MAILBOX_RUN_JSON_BYTES` | 413136 |

The wrapper adds its fixed JSON prefix and closing brace. A serializer witness
with maximum count/date/reference widths and sixfold-escaped full input measures
413126 bytes, ten below that analytical allowance because its Reply kind is
shorter than the longest budgeted kind. This is the run payload allowance;
transport/source/profile wrappers must budget their own framing separately.

`from_json_slice(bytes, cut)` checks the entire encoded size before decoding,
then strict fields, kinds/version and core command relationships. Extra selectors,
duplicate fields and incompatible shapes refuse with fixed diagnostics.
The cutoff is a `UtcTimestamp` in the original server clock domain. For a
reservation issued at `2026-12-04T20:51:00Z` and expiring at
`2026-12-04T20:52:00Z`, the expiry itself is an admissible cutoff.
The issuance instant is outside that interval. Reading historical run data
preserves its original cutoff.

The SDK conversion supplies only this payload, the same deadline and no budget
hint. It accepts no runtime/provider/path/credential/usage selector. The SDK exposes
an already allocated Value: conversion first uses an iterative borrowed traversal
with at most eight container layers and a finite node count, then an exact
byte-counting sink, before cloning/decoding it. The valid closed shape uses at
most five object layers. Byte counting alone does not bound nesting before
recursive serialization; this guard closes that latent risk without allocating
a traversal stack proportional to an arbitrary array's width. Raw malformed or
oversized data and SDK values refuse without echoing participant fields.

`GuestMailboxAnswer::from_bytes` classifies complete observed output DATA.
Nonempty storage-compatible UTF-8 up to 65536 bytes becomes an exact Answer,
including Unicode, whitespace and CRLF. Empty output becomes Empty, more than
65536 bytes becomes TooLarge, invalid UTF-8 becomes InvalidUtf8 and NUL becomes
ContainsNul. Oversize is checked before decoding. Invalid output is never trimmed,
normalized or copied into a fabricated answer. `into_outcome` produces only the
corresponding core Answer/Nonpublishable DATA, with no assertion of completion or
measured usage. Debug output omits valid participant text.

The contribution task's 16 KiB objective and 32 KiB payload/answer limits remain
unchanged. There is no conversion through a thread WorkItem. This data slice
opens no profile/file/VM, implements no SDK adapter, starts no provider and grants
no source ownership, acknowledgement or resource credit. Independent protected
mailbox input/answer transport, actual profile capacity, original host/Child/join,
current final gates and private completion/accounting proof remain later steps
before operator opt-in. The focused control qualifies the data contract only.

### Independently validate and hold mailbox input bytes

`scripts/harness_mailbox_input.py` supplies an independent closed reader for the
canonical Rust mailbox run payload and `MailboxInput`, its private read-only file
owner. The reader caps the complete bytes at 413136 before JSON decode, rejects
duplicates/unknown fields and checks exact kinds/version, canonical typed IDs,
nonempty UTF-8 body/reference bounds, finite integer counts and coherent
input/root/reservation relationships. It checks data chronology without sampling
current time or treating counts/references as actual authority or held resources.

UTC producer dates support signed extended years and nanoseconds. The reader
accepts calendar years from `-262143` through `+262142`, including
`-262143-01-01T00:00:00Z` and `+262142-12-31T23:59:59.999999999Z`.
The mailbox command and transport size checks use that upper endpoint and
the preceding nanoseconds to exercise the full date width.
Calendar tuples keep that range in Python. The reader accepts canonical producer
values. JSON whitespace and escape spellings can vary within the byte cap. Original
bytes are retained, without re-serialization or participant text normalization.

```python
with MailboxInput(work, original_bytes,
                  deadline=original_cut, cancel=original_cancel) as input_file:
    input_file.check_preparation()
    path_data = input_file.checked_path()
    # Keep this same owner and its borrowed directory through any consumer.
```

Construction requires the actual private directory and validates the input
before file creation. It creates only the fixed mailbox-input.json name, then
holds the exact read-only, non-inheritable descriptor and original named-file
metadata. Checks compare the still-named same file, complete extent, bytes and
metadata; they are independent of the descriptor cursor. Changed bytes, extent,
mode, replacement inode or symlink refuse. An existing file is never adopted,
overwritten or deleted, even when its bytes happen to match.

The owner retains its original cut and cancellation callback. Preparation checks
surround integrity checks; an expired cut or cancellation refuses new use. Cleanup
inspection can still check bytes after the work cut, without renewing it. Explicit
close/context exit claims closure once, closes only its held descriptor and
leaves the file in its caller-owned directory. No native close retry occurs.
The owner cannot be reinitialized, copied, pickled, subclassed or mutated.
Fixed validation errors and repr omit participant data; native file failures
remain separately observable to the caller.

Focused controls prove full-bound/alternate JSON preservation, validation before
mutation, actual name/byte/extent/mode changes, expiry/cancel and one close. The
cross-reader control feeds actual Rust-produced 413126- and 413106-byte envelopes
through this independent reader and actual private file/descriptor, including
maximum and minimum UTC years. All fixtures stay on the repository volume and
the fixed Python control child is consumed. No mailbox runtime, VM, source,
provider, original Node owner, current permission, completion or accounting proof
follows. Input/answer framing, protected profile and actual host integration are
still separately owned work before opt-in.

### Bounded mailbox input records

`encode_mailbox_input_frames(scope, bytes)` and
`decode_mailbox_input_frames(scope, stream)` provide pure Rust data codecs for
the complete mailbox run bytes. The independent Python equivalents live in
`scripts/harness_mailbox_input_wire.py`. They preserve exact accepted JSON bytes,
including whitespace/escapes, and validate the entire input before returning it.
They perform no file/socket read or write and claim no startup or execution.

| Mailbox input framing component | Bound |
| --- | --- |
| Complete input | 413136 bytes |
| Decoded chunk | 1500 bytes |
| Records per complete input | 276 |
| JSON payload per record | 4096 bytes |
| Big-endian payload length prefix | 4 bytes |
| Complete framed stream allowance | 1131600 bytes |

Each record has protocol=5, kind=guest_mailbox_input, scope_id, sequence,
offset, total_bytes and lower-case data_hex. The scope label is 1..256 ASCII
letters/digits/underscore/hyphen. Sequence starts at one, offset is exactly
(sequence−1)×1500, every full intermediate chunk has 1500 bytes and the final
chunk has the exact remaining extent. All records carry the same finite total.
The complete stream contains exactly those records, without partial or trailing
records. Protocol5 here is a private mailbox record family, separate from the
public node channel and contribution task protocol4.

```rust
let frames = encode_mailbox_input_frames(scope_data, run.encoded_payload())?;
let stream_data = frames.concat();
let exact_original = decode_mailbox_input_frames(scope_data, &stream_data)?;
// Labels and data roundtrips grant no original scope or producer permission.
```

The readers cap the entire supplied stream, prefix length and each payload
before decoding. They check strict fields/duplicates/types, scope/family/order,
totals/offsets and exact lower-hex extent before extending the bounded complete
buffer. Complete envelope validation precedes return. Rust allocates that buffer
only after its bounded total is checked. Actual transport must independently
bound receive buffers before calling these data codecs and retain its original
cut/cancel/source/Node owner through each real read or send.

Records use the producer's complete value vocabulary: explicit optional defaults,
canonical typed IDs and UTC seconds/milliseconds/microseconds/nanoseconds spelling.
Object key order, whitespace and equivalent JSON escapes may vary. The general
run/input readers can accept additional metadata spellings/default omissions;
record codecs refuse them without rewriting the original bytes. The independent
readers enforce that same record contract. Participant text remains exact.

Focused Python controls check full extent and malformed family/scope/type/order/
length/hex/duplicate/extra/partial/complete-input refusals. The native bidirectional
control carries actual Rust records for413136 bytes through Python reconstruction
and the actual held private file, then Python encoding back through the Rust
reader. It exercises all four producer time precisions in the same command and
preserves every original byte. Contribution4, ordinary8 and existing runtime/
worker selection stay unchanged. Answer records, actual transport/profile/source
and original host integration remain separately owned; no parsed label or
successful codec grants current admission, completion, usage or accounting proof.

### Complete mailbox answer and nonpublishable records

`GuestMailboxAnswer::frames(scope, source_sequence)` encodes complete outcome
DATA; `decode_mailbox_answer_frames` reconstructs it. The independent Python
codec is `scripts/harness_mailbox_answer_wire.py`, with `classify_output`,
`answer_frames` and `decode_answer_frames`. Classifying a caller's complete bytes
still proves no actual producer completion or measured usage.

```rust
let outcome_data = GuestMailboxAnswer::from_bytes(&complete_output);
let records = outcome_data.frames(scope_data, source_sequence)?;
let restored_data = decode_mailbox_answer_frames(
    scope_data, source_sequence, &records.concat(),
)?;
```

A valid Answer uses protocol5/kind=guest_mailbox_answer, scope_id,
source_sequence, chunk_sequence, offset, total_bytes and lower-case data_hex.
The same scope label and source sequence appear in every record. Source sequence
is 1..=i64::MAX; scope uses the input record's 1..256 ASCII label vocabulary.
Chunks are ordered exact extents; text is checked after complete assembly, so a
multi-byte UTF-8 scalar may span records without truncation.

| Mailbox answer framing component | Bound |
| --- | --- |
| Complete valid answer | 65536 bytes |
| Decoded chunk | 1500 bytes |
| Records per complete valid answer | 44 |
| JSON payload per record | 4096 bytes |
| Big-endian payload length prefix | 4 bytes |
| Complete framed stream allowance | 180400 bytes |

A named nonpublishable outcome uses exactly one separate record, without raw
invalid content, chunk fields or an invented replacement answer:

```json
{"protocol":5,"kind":"guest_mailbox_nonpublishable","scope_id":"mailbox-scope","source_sequence":1,"reason":"too_large"}
```

The closed reasons are empty, too_large, contains_nul and invalid_utf8. Encoding
complete output DATA preserves a full valid answer exactly, including whitespace
and CRLF, or emits the named result. It does not copy invalid content into the
record. A caller can construct these DATA labels; only the actual host owner can
establish that they describe its original finished producer.

Both readers bound the aggregate stream/prefix/payload before decode, enforce
closed fields/types/duplicates/family/context/source/order/total/hex and reject
partial or trailing records. Answer records must reconstruct a nonempty valid
storage-compatible body. An Answer claim that reconstructs NUL or invalid UTF-8
is malformed wire data and refuses. It does not silently become a named outcome.
A missing/empty stream refuses too: an absent frame cannot establish Empty or
any other known result. Nonpublishable is permitted only as the single complete
separate record.

The native bidirectional control carries an actual full64KiB answer that splits
a UTF-8 scalar, then each of the four named outcomes through Rust->Python->Rust.
Python controls verify context/schema/extent/refusal and exact small CRLF text.
All control children/statuses are consumed, with project-local fixtures. These
are codec DATA facts. Actual transport still needs bounded receive buffers,
original cut/cancel/source custody and current gates; actual joined producer/
private completion and accounting proof remain separate. No frame/label releases
a hold, supplies usage, ACKs input or activates a runtime/profile. Contribution4,
input5 and ordinary8 retain their contracts.

The Rust host also has a bounded physical terminal-stream assembler. It reads
zero or more answer records, exactly one lifecycle record and terminal EOF
under one supplied cutoff. Every payload is bounded to 4,096 bytes before
allocation; answer record count and aggregate growth use the canonical limits
above. The existing strict answer and lifecycle decoders remain the content
validators. A JSON kind lookup only routes records and grants no acceptance.
Lifecycle decoding retains its separate 1,024-byte payload ceiling.

An explicit failure-only lifecycle can return no answer. Missing/truncated
records cannot turn into an empty answer or a known nonpublishable outcome.
A published-answer lifecycle without received answer records refuses, as do
foreign scope/source labels, unknown families, duplicates, extra fields,
trailing bytes and an EOF withheld through the cutoff. Received answer DATA
may remain alongside a later failure snapshot; it supplies no success proof.

Three focused actual Python/private-pipe controls pass: complete 65,536-byte
UTF-8 answer reconstruction, named empty/nonpublishable and failure-only
lifecycle, strict framing/context/schema/EOF refusals, stopped transport and a
witnessed final-EOF wait under the first cutoff. Every peer child is consumed
with its private empty Python lookup retained. These use the generic physical
two-pipe probe and establish no original worker receipt.

The internal original Call stage derives a terminal reader from its actual
serial worker channel and the last complete received Call. The sequence must
be nonempty, fully received and bounded by the actual channel capacity. The
last Call supplies its immutable original cutoff; an earlier accepted source
cutoff is not renewed. The factory claims that direction before I/O, without
accepting caller frames, an ordinal, a reader,
source labels, exit status or replacement cutoff. The original Call retains
the native job before caller waits; dropping its observer leaves the same
job, received DATA and first error in custody. Another terminal receive or
subsequent Call receive cannot reissue that stream.

For example, a reader can have received the complete answer, lifecycle and EOF
while its native thread still awaits retirement. Losing the async observer
does not join that thread. Root cleanup stops the original pipes and consumes
the actual worker wait and every registered reader/source job before closing
credential storage. Losing a cleanup observer likewise leaves those same jobs
available for recovery. Terminal DATA remains historical after cleanup.

The source handoff moves its sole private reply writer into the retained
source command, while preserving the original input guard. A parent writer
copy would withhold final EOF after a successful source exit, preventing the
worker from accepting the complete private response. The command retains
stdio until actual spawn/transfer or cleanup; no endpoint label can recreate
that custody.

Three focused controls pass for the original custody stage: missing-Call claim
refusal, exact reply and EOF after source exit with the original input guard
still held, and actual TLS/source0/worker0 completion through canceled receive
and cleanup observers. The last control compares the complete synthetic answer
and successful lifecycle/capture observations, witnesses credential close
refusing while the native reader is unjoined, then recovers the same jobs and
closed key storage under the unchanged cutoff.

This internal stage adds no outer completion, current grant, usage or refund
authority. The original Node/source/worker agreement stage follows below;
protected response/private reply/FIFO/full-answer integration is described after
the original agreement stage.

### Agree with the original mailbox worker completion

After accepting the same original source completion, the Node can receive its
original worker completion:

```rust,ignore
node.receive_mailbox_source_completion(&consumer).await?;
node.receive_mailbox_worker_completion(&consumer).await?;
consumer.check_worker_completion().await?;
let outcome_labels = consumer.worker_completion_answer_data();
```

A foreign Node refuses before claiming anything. Missing accepted source
completion likewise leaves the worker-completion claim available. The factory
retains its original claim before caller waits and starts the same Call's fixed
native terminal reader. That job receives strict answer/lifecycle/EOF DATA and
consumes the actual worker wait; a supplied exit status or copied lifecycle
cannot replace it. Root cleanup can consume that same direct wait first, and
the native reader still retires through its original retained job.

Current resource checks can retain a successful terminal wait instead of an
unwaited Child only when it belongs to this same physical read. This describes
custody, not process liveness or permission for more work. Current SQL checks
run after the native join so they cannot confuse its Child-wait mutex with a
lost resource. The original Node, request, budget, accepted source completion,
Dispatch/pin, held files and immutable cutoff are rechecked before acceptance.
No allowance or source authorization is renewed.

The received answer may be valid text or a named nonpublishable result. It must
have the same scope/source as the complete original Call, alongside a completed
flow, published answer, stopped work, joined VM and successful complete capture
observations. Failure or missing answer DATA cannot establish agreement. Those
flags participate only alongside the actual original read, source and worker
owners and joins; they cannot construct a receipt.

For example, canceling the original receive after its native reader stores DATA
leaves the claim spent and the original agreement incomplete. Another receive
cannot finish it, and the public answer getter stays absent. Root cleanup still
retains the key while the reader is unjoined, then consumes the same jobs before
storage closes. Successful native DATA does not silently finish a canceled
original agreement. Its first actual failure, if any, remains available through
`worker_completion_failure`; cancellation alone invents no failure or success.

Four focused controls pass for this stage, including actual source0/worker0
acceptance and original receive/cleanup observer loss. Foreign Node and missing
accepted source refuse before the worker claim. A final selected positive also
checks the accepted answer after root cleanup: key Closed and all jobs joined,
current completion refuses, exact historical answer remains and no first
failure is invented. Focused local-policy, physical-input/Call and Node/session
controls are described below, followed by native-first/later-current faults.
Selected cut/observer controls follow below; other guard branches remain
separately owned.

The answer getter is historical after actual acceptance. A later current check
may refuse without rewriting those already accepted bytes. This local worker
agreement supplies no outer terminal publication, usage settlement, unused-work
or refund proof, and does not select a runtime. Selected protected-response
integration follows below; composed faults and full verification remain separately
owned.

#### Recheck local policy after native completion

One focused original-host control now accepts the actual source0 report and
worker0 answer after both original native paths join, then changes only `enabled`
to `false` in the same complete local policy. Both current completion checks
return exact `Budget Refused(InputMismatch)`. The retained response extent/digest,
reported counts and answer remain byte-identical, with no invented first failure.

| Same original state | Current source/worker agreement | Historical report and answer |
| --- | --- | --- |
| Source0/worker0 joined; policy enabled | Both checks pass | Retained |
| That policy disabled | Both refuse `InputMismatch` | Unchanged |
| Original policy restored before original cutoff | Both checks pass again | Unchanged |

For example, reading the accepted answer remains a separate operation from
checking current agreement:

```rust,ignore
let historical = consumer.worker_completion_answer_data();
consumer.check_source_completion().await?;
consumer.check_worker_completion().await?;
```

The control restores the policy before assertions and verifies recovery through
those same original checks. It renews no cutoff, claim, Dispatch, work or hold.
Independent fixture/journal readback confirms the restored bytes match the
immutable founding policy. Root cleanup still consumes all actual jobs before
key closure; current worker agreement then refuses while its accepted answer
remains historical. Full root/call holds and zero outgoing reports remain.
This selected local-policy scope establishes no physical-input/Node/session fault
qualification, outer terminal/accounting/refund proof or runtime selection.

#### Recheck request identity after native completion

A focused original-host control now starts from accepted source0/worker0
agreement and replaces only the actual private `request.json` name. It retains
the old file as evidence, creates a new private file on the same volume and
verifies that every request byte and its SHA match the original TLS POST, while
the replacement has a different inode.

Both current completion checks refuse `Source InvalidData` with the original
request identity cause. The accepted response extent/digest, usage and answer
remain exact, with no invented first failure. Both original completion claims
stay spent under the same first cutoff. Equal content does not supply the held
original file identity/version.

The original and replacement files remain available for independent readback.
Actual root cleanup joins source0/worker0 and every registered reader/drain job
before key closure; the exact historical answer remains, with full holds and
zero outgoing reports. This qualifies the combined request replacement/version
fault after native success. Individual stamp versus named-reopen branches,
remaining input/Call/Node/session faults, outer accounting and full verification
retain their separate owners; selected certificate outcomes follow below. No new file or copied labels can reissue the
original owner or grant work/refund permission.

#### Recheck selected and work certificates after native completion

Two focused original-host controls now pass for the selected certificate and
its bound work copy. Each accepts the actual original source0 report and worker0
answer, retains the old certificate file and creates a byte-identical private
replacement on the same volume with a different inode.

| Replaced file | Observed current source and worker refusal |
| --- | --- |
| Selected `certificate.pem` | `Source InvalidInput`: invalid protected operator configuration source |
| Actual work `certificate.pem` | `Source InvalidData`: bound private mailbox work certificate required |

The accepted response extent/digest, usage and answer remain unchanged, with
absent first failures, the same first cutoff and spent completion claims. Actual
root cleanup consumes source0/worker0 and every registered reader/drain job before
key closure; current worker agreement then refuses while its answer remains
historical. Both journals retain their full holds and zero outgoing reports.

Independent readback verifies each 1,135-byte certificate against the selected,
work and original TLS fixture content, with private0600 single-link files on the
repository volume and distinct old/new inodes. Saved relative paths, byte extent,
SHA and actual identities are recorded in `certificate-current-guard.json`.
Equal content cannot replace the held original file identity/version.

These qualify two combined file replacement/version faults after native success.
Selected original input and Call/Node/session controls are described below.
Selected cut/observer controls also follow below. Individual held-stamp versus
named-reopen branches, other associations, outer accounting and full verification
retain separate owners. Neither a new file nor accepted historical
DATA reissues an owner, cutoff, work grant or refund permission.

#### Recheck the received Call index after native completion

One focused original-host control now accepts actual source0/worker0 first,
then probes a private alias of that same completed consumer. The alias retains
the actual Call slot, decoded sequence1 DATA, source jobs and original cutoff.
Only its received Call index changes from1 to absent2; it creates no new slot or
owner and changes no registry or original handle.

| Handle after native completion | Current source and worker checks | Accepted history |
| --- | --- | --- |
| Actual original received index1 | Pass | Retained |
| Private probe index2, same actual slot/DATA/jobs | Both refuse `CallReceiveIncomplete` | Unchanged |
| Untouched original after the probe | Still pass under the same cutoff | Unchanged |

The control verifies identical response extent/digest, usage and answer, with no
invented first failure and both completion claims still spent. Root cleanup
joins actual source0/worker0 and all registered jobs before key closure. Its
accepted answer remains historical, with full holds and zero outgoing reports.

This qualifies the mismatched received-index branch after native success. The
private test probe accepts no supplied owner, index, path or callback and exposes
no production constructor. Selected original input and Node/session controls
follow below, along with selected cut/observer faults. Other binding branches,
outer accounting and full verification remain separately owned. Copying a label or reading accepted history
cannot substitute the original association or renew permission.

#### Recheck actual input ownership after native completion

One focused original-host control now prepares a second actual sent-input/Ready
owner through the other original host's public startup APIs, without Execute or
a second provider request. It then accepts original source0/worker0 and probes a
private alias that substitutes only that other actual sent-input slot. The
original clock, Call, source jobs and first cutoff remain unchanged.

| Checked object | Observed result |
| --- | --- |
| Other actual sent input under its own clock | Current check passes |
| Mixed input under the original clock | Direct check refuses `InputIncomplete` |
| Completed consumer containing that mixed input | Both current completion APIs refuse `ReadyIncomplete` at the earlier Ready/input association guard |
| Untouched original consumer after the probe | Both current checks still pass |

Historical response extent/digest, usage and answer remain exact, with no
invented first failure and both completion claims still spent. Actual original
root cleanup consumes source0/worker0, reader/drain jobs and key closure. The
second actual root also joins worker0 while Execute remains unclaimed. Both
journals retain full holds and zero outgoing reports.

Independent readback confirms distinct actual runtime scopes and private input
files on the repository volume. Their complete 394,410-byte input envelopes are
byte-identical, with the same SHA and different inodes. This is expected: the
shared command is serialized into the envelope, while the local deadline is
retained separately. Equal input data cannot substitute the clock/input/Ready
association. Saved scopes, relative work paths, byte extents and SHA are recorded
in `input-association-current-guard.json`.

This qualifies the selected actual input association branches after native
success, alongside the request, certificate and Call-index controls above.
Selected Node/session and native-first/current/cut/observer controls are described
below. Other guard branches, outer accounting and full verification remain
separately owned.
Neither input bytes nor accepted historical DATA constructs an original owner or renews permission.

#### Recheck Node schedulability and foreign ownership after native completion

One focused original-host control now accepts source0/worker0 and their report/
answer, then changes only the original shared in-memory Node state to `Offline`.
Both current completion checks return `NotSchedulable`. The accepted response,
usage and answer remain exact, with no invented first failure.

| Original state after native joins | Current source and worker checks | Historical data |
| --- | --- | --- |
| Schedulable | Pass | Retained |
| Offline | Both refuse `NotSchedulable` | Unchanged |
| Original state restored before the original cutoff | Both pass again | Unchanged |

The control restores the original state before assertions. Both actual foreign-
Node completion factories also refuse `ForeignOriginal` before claim despite
matching node/session labels. The original factories remain spent under the
same first cutoff. Neither restored state nor matching labels create another
owner, receive, Dispatch, hold or provider request.

Actual root cleanup joins source0/worker0 and all registered reader/drain jobs
before key closure. Its accepted answer remains historical, with full holds and
zero outgoing reports. Independent source/TLS/policy/journal readback passes.

This qualifies the controlled in-memory state and foreign-runtime branches.
Signed reconciliation and session re-handshakes, other guard branches, outer
accounting and full verification retain separate owners. Selected native-first
controls follow below.
Restoring the test flag establishes no signed-state or new spending authority.

#### Recheck the captured session pair after native completion

Two focused original-host controls accept source0/worker0 and their report and
answer before changing the channel pair. One replaces only the token at epoch7;
the other keeps the original token and advances the epoch to8. Both current
completion APIs refuse `Source` with `PermissionDenied` and a typed
`SessionChanged` cause.

| Pair observed after native joins | Current source and worker checks | Accepted history |
| --- | --- | --- |
| Original token and epoch7, before mutation | Pass | Retained |
| Different token at epoch7 | Both refuse the retained session guard error | Unchanged |
| Original token at epoch8 | Both refuse the retained session guard error | Unchanged |
| Original pair restored after refusal | Both still refuse the same retained error | Unchanged |

The original process retains the first guard error. Restoring the old pair before
assertions does not clear it or recover current validation. The source response,
usage and worker answer remain exact, and their already accepted historical
completion slots acquire no new first failure. Both original receive claims stay
spent under the same cutoff.

Root cleanup returns the same retained error while joining the actual source0,
worker0 and registered reader/drain jobs, then closing the key. Both journals
retain full holds and zero outgoing reports. Independent frozen-source, TLS,
policy and journal readback passes for both cases.

These controls qualify atomic test changes to the actual captured token/epoch
pair. They do not exercise a signed re-handshake or live session reconciliation.
Selected native-I/O priority and cut/observer controls follow below. Outer
accounting, other fault combinations and full verification retain separate
owners.

### Preserve a complete protected mailbox answer

The fixed held TLS fixture has a closed `mailbox-ceiling` response case. It sends
one synthetic response containing exactly 65,536 UTF-8 answer bytes:

```rust,ignore
let expected = format!("\r\n{}\t x\r\n", "€".repeat(21_843));
assert_eq!(expected.len(), 65_536);
```

The leading CRLF, trailing tab/space/text/CRLF and a multibyte scalar crossing a
1,500-byte answer chunk boundary must survive unchanged. This fixture keeps the
generic provider capture ceiling unchanged and uses the existing mailbox response
allowance. Its saved response packet is comparison DATA: it cannot create source,
Call, private-response, VM or original Node provenance.

Selected actual original-host controls now exercise the complete chain: exact
original request over TLS1.3, held response release and fixture join, source0
completion with matching response extent/digest, full private reply metadata/
body/digest/final EOF, same original VM FIFO delivery and joined VM result, then
original worker answer/lifecycle/final EOF and worker0. The accepted path compares
every answer byte and checks current agreement. After root cleanup and key close,
current agreement refuses while the exact accepted answer remains historical.

A second full-answer control drops the original completion observer after native
DATA arrives. The original claim stays spent and incomplete, with no accepted
answer. The same native reader and key storage remain retained until recovered
root cleanup consumes every join; the actual worker exits0. A partial protected
TLS response instead produces the source's redacted refusal, source1 and the
original retained UnexpectedEof. No source report or worker answer is accepted;
the same first cause survives root cleanup and the actual worker exits1.

Both full controls pass in one focused three-case run; that run's partial case
then exposed a test cleanup assertion. After correcting only that expected
refusal branch, the selected partial control passes through all root joins.
Request/Call mutation controls separately preserve current guards between answer
fragments. These results establish selected synthetic integration under unchanged
startup30s/Call15s cuts. Original holds remain full and no outgoing report is
created. They do not qualify outer terminal publication, nullable usage settlement,
refunds, live providers, runtime selection, composed faults or full verification.

#### Preserve an earlier native source error through later current faults

The selected partial-TLS control now separately disables local policy, sets the
original Node Offline, replaces its token at epoch7, and advances its epoch to8
with the original token. These changes occur after the actual source EOF, and
each is restored before assertions.

Current source validation and the original worker-completion factory return
`SourceCompletionFailed` with the same original failure object throughout.
The source receive remains `SourceCompletionClaimed`; the worker stays unclaimed
and its current check returns `WorkerCompletionIncomplete`. No response, usage
or worker answer is accepted. The already successful Dispatch remains historical,
and the original cutoff is unchanged.

Root cleanup returns the same actual native `UnexpectedEof` object while joining
source1, worker1 and every registered native job before key closure. Independent
readback verifies the exact partial TLS response, redacted source refusal,
restored policy and both journals' full holds and zero outgoing reports.
This qualifies the selected later-current faults after a physical source error.
Selected natural Call-cut expiry and lost-observer recovery are described next.
Other cutoff branches and fault combinations, outer accounting and full
verification remain separately owned.

#### Let the original Call cutoff expire after a source error

The same actual partial-response control now captures its original source EOF
while the request and consumer share a still-future Call cutoff. It waits for
real monotonic time to cross that exact cutoff, then checks the original request:
`check_local()` refuses `Expired`.

The already failed completion keeps its first `UnexpectedEof`. Current source
validation and the original worker factory return the same completion failure
object and native error. The source receive stays spent, and the worker remains
unclaimed/incomplete with no accepted answer, response or usage. Both original
cutoff values stay unchanged.

Root cleanup runs after that Call cutoff has expired. It returns the same native
error while joining source1, worker1 and every registered job before key closure.
Independent frozen-source, partial-TLS, policy and journal readback passes; full
holds and zero outgoing reports remain. Expiry creates no retry, automatic
release or refund.

This qualifies the selected request/consumer Call-cut branch using real time.
Lost-observer recovery is described next. Other startup or budget cutoffs,
outer accounting and full verification retain separate owners.

#### Recover original observers after a native source error

A second actual partial-response control registers the original completion
reader, then holds its real SQLite check pending. The reader stores the physical
`UnexpectedEof` before the completion caller disappears. Reading the first failure
after caller loss imports that same native cause; it does not accept metadata or
restart the original receive.

| Observed boundary | Retained custody and result |
| --- | --- |
| Completion caller dropped after native EOF | Same reader/error; source claim spent, worker still unclaimed/incomplete; no accepted response, usage or answer |
| Original host cleanup caller dropped | Source and drain joined, completed reader still unjoined; key close refuses `WouldBlock` and storage remains held |
| Same host cleanup recovered after reader release | Source1/worker1/all registered jobs joined, key Closed, same native error returned |

The host alias comes from the original intent's public attachment method and
retains that same physical owner. It creates no new host or cleanup scope. Root
cleanup remains Closing while its observer is absent; recovering it consumes the
same handles. A repeated original root cleanup still returns the same EOF error.
Historical Dispatch success remains intact, with unchanged cutoff, full holds
and zero outgoing reports. Independent source/TLS/policy/journal readback passes
for this case and the directly affected original partial/expiry case.

The observer control uses the existing five-second reader test pause, without a
deliberate expiry wait. The separate control above qualifies natural Call expiry.
These selected controls close original first-call producer/source agreement and
its current/cut/first-error/observer branches. Original terminal publication,
report/local accounting, later ordered calls, whole-host composition, other fault
combinations and full verification remain pending before runtime selection.

### Match the complete original mailbox source input

`GuestMailboxRun::matches_source_request(request_bytes)` compares the source
request's final user message with the entire canonical mailbox envelope. It
accepts at most2097152 bytes (`MAX_MAILBOX_SOURCE_REQUEST_BYTES`) of strict JSON,
checking the byte ceiling before parsing. The expected text comes from that
run's complete encoded payload; the message body alone is insufficient.

```rust
let matches_data = run.matches_source_request(&source_request_bytes);
// Pure data association; actual Call/file/source/current gates remain required.
```

The final user message must have one input_text part containing exactly the
canonical envelope text. Earlier CLI environment messages and later assistant,
function-call/output or reasoning history may be present. A later replacement
user message, changed command/routing/body, leading/trailing whitespace in the
embedded text, pretty-printed inner JSON, alternate string content or multipart
content refuses. Outer request JSON escaping may vary because its decoded user
text is what is compared; participant strings inside the envelope stay exact.

Duplicate keys anywhere, including ignored metadata and escaped duplicate names,
malformed UTF-8/JSON, nonfinite numbers, invalid Unicode or excessive nesting
refuse. Task and mailbox wrappers share the same bounded exact final-user parser;
mailbox data remains a distinct full-command run. Existing contribution matching
keeps its behavior and its directly affected five controls pass.

The focused mailbox control measures a413126-byte worst-escaped run embedded in
a482108-byte source request, accepts exact2MiB including trailing request JSON
whitespace and refuses one byte more. It also checks opaque Unicode/CRLF, history,
exact full input and malformed/changed/ambiguous requests. The2MiB data allowance
is independent of actual protected policy, original Call extent and installed
profile capacity; matching it does not install or qualify a mailbox profile.

This method opens no request file and verifies no original Call/digest/FD/current
source permission. The actual source path must retain and check the original
request under its actual mailbox host owner, including after waits and through
credential/source preparation. Current Node/session/local policy/full hold/server
and source/join/private completion/accounting gates remain independently required.
Protected mailbox profile/startup/held-source integration waits for that concrete
host seam. A boolean data match cannot substitute for it or release resources.

### Dedicated mailbox operator profile data

`GuestMailboxProfile::parse(bytes)` accepts a closed version 1 operator JSON object for
`darwin_arm64_serial_mailbox`. `load_file(relative)` reads only that protected
repository-local configuration file, capped at8192 bytes before parsing. It
reuses the same-volume, owner/mode/ACL, no-symlink, no-extra-hardlink and
no-nested-repository checks used by other protected operator configuration.

```json
{
  "version": 1,
  "profile": "darwin_arm64_serial_mailbox",
  "runtime_profile": "target/mailbox-operator/runtime.json",
  "artifacts": "target/mailbox-operator/artifacts",
  "provider_profile": "target/mailbox-operator/provider.json",
  "certificate": "target/mailbox-operator/certificate.pem",
  "host_control_port": 4312,
  "fixture_port": 4313,
  "startup_lifetime_ms": 25000,
  "call_lifetime_ms": 5000
}
```

```rust
let profile_data = GuestMailboxProfile::load_file(
    "target/mailbox-operator/mailbox-profile.json",
)?;
let requested_startup = profile_data.startup_lifetime();
// Configuration snapshot only; actual source/host preparation is still required.
```

Every field is required; unknown/duplicate fields, scalar coercions and other
profile names refuse. All four paths are canonical repository-relative names,
mutually distinct and outside one another. Ports are distinct nonzero u16
values. Requested startup and call durations are1..=30000ms, with call no longer
than startup. They cannot renew the original mailbox hold or its first cut.
Actual preparation/execution must apply remaining original wall time and current
admission independently after waits. The file contains no replacement resource
budget, source command, task flag or capacity override, and there is no conversion
to generic/contribution worker configuration.

The mailbox integration has these fixed **required design capacities**:

| Component | Byte allowance |
| --- | --- |
| Complete run/input JSON | 413136 |
| Complete raw valid answer | 65536 |
| Complete source-request JSON | 2097152 |
| Combined stdout/stderr capture, `MAX_MAILBOX_CLI_CAPTURE_BYTES` | 524288 |
| Other CLI/console output within that capture, `MAILBOX_CLI_OTHER_BYTES` | 131072 |

A raw UTF-8 byte needs at most six compact JSON string bytes. A full valid body
of U+0001 witnesses393216 escaped content bytes; quotes, event metadata, framing,
progress, boot observations and stderr all consume the separate131072 allowance.
Thus `6 × 65536 + 131072 = 524288`. This accommodates the full answer within the
finite other-output allowance. Arbitrarily padded events, unbounded progress or
diagnostics are not promised space; actual capture/projection must refuse excess
or incomplete output without truncation. The existing task capture65536 remains
unchanged and cannot carry that witness.

These constants establish no installed image, actual capture behavior or native
CLI/VM qualification. The focused profile controls check strict data/refusals,
protected file loading, the serialized sixfold witness and UTF-8 classes. Loading
opens no referenced runtime/provider/certificate/artifact, child or credential.
The returned cloneable data remains a snapshot if its file changes; fresh loading
can refuse that change, but the snapshot grants no continuing source attestation,
original owner, hold, current permission, execution or accounting credit. Complete mailbox CLI projection is implemented below. Actual
held-source/entrypoint/image preparation and startup/source/producer integration
under the original mailbox host remain next. Ordinary8 and current worker/runtime selection remain unchanged.

#### Retain the operator profile source

`GuestMailboxProfile::hold_file(relative)` returns a non-cloneable
`HeldGuestMailboxProfile`. It retains the protected operator file and repository
root descriptors, exact bounded bytes and original metadata. The shared
configuration reader supplies the same protection to this owner and the existing
snapshot loaders.

```rust
let held_profile = GuestMailboxProfile::hold_file(
    "target/mailbox-operator/mailbox-profile.json",
)?;
held_profile.check_source()?; // Repeat after waits and before consuming the source.
let settings_data = held_profile.profile();
let requested_startup = settings_data.startup_lifetime();
// Keep held_profile through the consumer's cleanup.
```

`check_source()` reads the held bytes again and reopens the original protected
name from the current repository root. In-place changes, replacement with equal
bytes, changed permissions or links, and untrusted or replaced parent paths
refuse. A valid replacement can be loaded as a new snapshot; it cannot replace
the source retained by an earlier owner. `profile()` and its clones remain
immutable data, including after a source check refuses.

Source checks are available after a deadline for inspection and cleanup. They
do not renew time or prove current local/server policy, original mailbox host
or Call provenance. No referenced runtime, artifact, certificate, provider
profile, credential, socket or process is opened. Actual startup/channel/Ready,
held request and credential binding remain separate implementation steps under
the original mailbox host. This file owner cannot authorize a producer or
release a reservation.

#### System-trust operator profile

`GuestSystemMailboxProfile` uses a closed version 2 JSON object with the same
mailbox family name. It accepts a nonzero host control port and three canonical,
nonoverlapping repository-relative paths. Startup and call durations must be
between 1 and 30,000 milliseconds, with the call duration at most the startup
duration. Both profile versions require named fields and reject positional
arrays. Version 2 rejects fixture certificate and port fields.

```json
{
  "version": 2,
  "profile": "darwin_arm64_serial_mailbox",
  "runtime_profile": "target/mailbox-operator/runtime.json",
  "artifacts": "target/mailbox-operator/artifacts",
  "provider_profile": "target/mailbox-operator/provider.json",
  "host_control_port": 4312,
  "startup_lifetime_ms": 25000,
  "call_lifetime_ms": 5000
}
```

```rust
let held_profile = GuestSystemMailboxProfile::hold_file(
    "target/mailbox-operator/system-mailbox-profile.json",
)?;
held_profile.check_source()?;
let requested_call = held_profile.profile().call_lifetime();
```

The hold opens only the protected profile file, with the same 8,192-byte limit
and original-file checks as version 1. `check_source()` rejects even a
same-byte replacement. Original host startup applies the remaining original
hold time and rechecks admission. Eight focused tests in the current Node
library pass, covering both named profile versions, bounds, and replacement
of a held source. The original host test also verifies that a system request
cannot obtain a second startup slot after the fixture request claims it.
System source and startup end-to-end checks are pending. The planned
same-host Kimi and Claude trial will locate live sessions and exchange a
status message and reply through ReasonBraid.

### Independent complete mailbox CLI projection

`scripts/harness_mailbox_answer.py` projects supplied bounded CLI capture DATA:

```python
from harness_mailbox_answer import project_answer
from harness_mailbox_answer_wire import answer_frames

outcome_data = project_answer(complete_stdout, complete_stderr)
records_data = answer_frames(scope_data, source_sequence_data, outcome_data)
```

The combined stdout/stderr ceiling is524288 bytes, checked before decoding.
Require exactly one complete framed CLI JSON section, one ordered thread/turn,
and successful turn completion with a completed agent message. The last completed
agent message supplies the exact final UTF-8 text, including spaces and embedded
CRLF; progress messages do not replace it. Transport CRLF between JSON events is
accepted. Unknown/failed/unordered/duplicate/partial events or framing refuse.

The mailbox wrapper shares strict event grammar with the task reader through
`scripts/harness_cli_answer.py`. Duplicate keys, invalid UTF-8, escaped lone
surrogates, nonfinite values even in ignored metadata and excessive container
depth refuse. The per-event depth guard runs before that event's JSON decoder;
earlier valid events may already have been parsed. Existing task limits remain
32768 answer bytes and65536 combined capture, with unchanged task refusal text.
The shared parser parameter selects only a DATA ceiling, never a worker/profile,
original producer or execution route.

| Complete successful final text DATA | Projection result |
| --- | --- |
| Nonempty storage-compatible UTF-8 through65536 bytes | Exact `answer` body bytes |
| Actual empty final string | `nonpublishable`, reason `empty` |
| More than65536 raw UTF-8 bytes within finite capture | `nonpublishable`, reason `too_large` |
| In-bound final string containing NUL | `nonpublishable`, reason `contains_nul` |
| Missing/malformed/failed/incomplete CLI or invalid capture encoding | Error; no known result |

Size classification precedes the NUL check. Named results omit invalid content
from their records; no trimming, truncation, replacement text or invented empty
message occurs. Strict JSON final text cannot supply a known `invalid_utf8`
success: invalid capture bytes or surrogates are errors. The separate raw-output
codec can still represent that named DATA reason when complete raw bytes are
supplied. Neither path proves that a physical producer completed.

Focused Python controls exercise full escaped and Unicode answers, exact combined
capture/one over, final text preservation, named successful results and refusals.
The native control serializes actual Rust CLI-event DATA for full escaped and
Unicode answers, empty, NUL and overlimit text. Five joined Python control children
perform independent projection and encode mailbox records, which Rust decodes and
compares. The first case reaches exactly524288 combined bytes; input/answer/
capture/other-output capacities are calibrated across Rust and Python. Six
existing task reader/result controls pass after the shared grammar extraction.
These are DATA reader/codec checks; the control does not launch the CLI or a VM.

The mailbox wrapper remains unselected by current worker roots. A real mailbox
producer must separately retain actual bounded capture, held input/image/source,
original mailbox host/Call, first cut/cancel, native/Child/thread joins and current
admission. GuestExecutionResult/task publication remains unchanged; no copied
projection, successful JSON turn, records, guest usage or named result creates
private completion, accounting credit, input ACK or resource release. The dedicated
fixed guest program is described below; measured image/held source preparation
and actual startup/execution integration remain next.

### Dedicated fixed mailbox guest program

The owned synthetic image builder now has a distinct fixed program variant,
`mailbox-input-diagnostic`. It uses the existing pinned public asset family and
protected boot/action prerequisites, with its own firmware input consumer:

```python
import harness_guest_program as program

# These are diagnostic canary bytes, not the mailbox envelope.
generated = program.Program(
    b"permitted synthetic probe input", "target/private/canary",
    profile=program.PROFILE_ID,
    variant=program.MAILBOX_INPUT_DIAGNOSTIC,
)
```

The complete mailbox envelope is supplied through firmware carrier version2.
`opt/reasonbraid/mailbox-v2` contains a small canonical manifest, with whole input
length, SHA-256 and part count. At most13 entries named with `/00` through `/12`
carry at most32768 bytes each. Logical input still has the same413136-byte bound;
mailbox payload version1 and outer input-record protocol5 are unchanged.

The guest enumerates the authoritative firmware `by_key` entries, requires one
manifest and the exact part count, checks fixed names and every advertised extent,
then reconstructs parts in logical order. Manifest reads are bounded to129 bytes;
each part read is bounded to its expected length plus one. Missing/duplicate/
unknown parts, wrong extents, noncanonical metadata or a wrong whole hash refuse
before CLI use. It retains exact bytes at `/data/state/mailbox-input.json` and
passes that file directly to the fixed CLI through stdin. Message content never
enters shell templates, image bytes or a contribution objective. The task
firmware consumer remains unchanged; old single-file mailbox v1 is distinct.

Readback emits `firmware_mailbox_read`, `RB_MAILBOX_INPUT_BYTES` and
`RB_MAILBOX_INPUT_SHA256` diagnostic observations before the CLI call. They are
untrusted observations, not current permission or original host proof. The
fixed isolated CLI call and physical/runtime prerequisites remain; the script
checks the synthetic `mailbox-evaluated` shell canary after the call. Exact
fixed generation anchors must each occur once, so a changed/missing/duplicated
assembly seam refuses instead of silently omitting the input binding.

The artifact diagnostic accepts the explicit `--mailbox-input-diagnostic`
selection on `scripts/probe_harness_guest_composite.py`, with its existing nine
repository-relative input arguments. Its monitored private worker selects only
`--mailbox-input-worker`. Both use the same dedicated program during generation
and independent readback; relabeling old task/default/action image metadata as
mailbox refuses. This builds artifacts only. It grants no Node/root/Call, VM or
provider execution. Retain the normal protected inputs, fresh private output,
full source pins and public readbacks defined by that artifact workflow.

Focused controls check generated literal source, full firmware size constants,
public shell syntax, exact assembly failures and the existing program contracts.
The focused composite control constructs a small controlled artifact fixture,
checks complete generated readbacks, and rejects variant relabeling/body drift.
It establishes no actual public-asset image or native firmware/CLI execution.
The actual archive build/readback, protected input/image preparation, full
capture and physical diagnostic follow below. Startup/source/producer binding
under the original mailbox host remains separate. All existing image
generic/task/action variant bytes, current selected workers and ordinary8 remain unchanged.

### Verified dedicated mailbox archive

R1190 builds a fresh `mailbox-input-diagnostic` archive with bounded firmware-v2
parts and its dedicated2MiB response bridge. It uses the retained published pinned inputs and owned public
artifact workflow, never relabels a task archive, and preserves the earlier
R1182 mailbox archive as historical evidence. Complete parent readbacks verify
generated newc, one gzip member and every archive extent, kernel/drivers copies
and the sparse disk’s zero contents.

| Current measured mailbox initramfs fact | Value |
| --- | --- |
| Encoded file bytes | 165605681 |
| SHA-256 | ad9cf07492dc92804298bfc24c1fa8d69c36a1b803f5b4e847438eb1f3b68396 |
| Retained private artifact directory | `target/harness-gateway-probes/guest-composite/f7fa13e6ec564b42b6b6b700e6268427` |

Independent complete file hashing derives the same size/digest with unchanged
metadata before/after. The fresh protected `current-qualification.json` stores
checked archive DATA; consumers must still open and verify their actual original
descriptors/names/pins under their own cuts. The actual boot-source diagnostic
accepts this new pin and consumes all four read-only descriptors.

The builder’s direct child completed with exit0 and12.434831999707967 monitored
elapsed seconds; direct reap, groups, output and final CPU observations were
consumed. Zero VM or provider calls occurred. `artifacts_qualified` applies only
to the complete archive workflow; image/launch qualification remains false.
Archive bytes do not prove physical firmware/CLI delivery, current admission,
producer completion, usage or accounting. Generic/task/action pins stay unchanged.

The owning leaf and `target/mailbox_firmware_parts_2026-11-02/` retain the exact
nine-input build command, full output, actual native status, independent hash and
boot-source result. The earlier165605097-byte R1182 archive under
`target/harness-gateway-probes/guest-composite/dd50a8e0a0604f8da57e7f67b1289c0a`
is retained with its historical record; it is no longer the current mailbox pin
and cannot be adopted as the new bridge. Physical mailbox measurement follows
before original host/startup/source integration; full feature verification stays
separately scheduled.

### Original protected mailbox boot sources

`scripts/harness_mailbox_images.py` provides `MailboxBootSources`. It borrows the
exact private artifact `Directory` and retains four actual read-only descriptors:
the qualification file plus kernel, initramfs and drivers. Construction verifies
the complete archive judge, dedicated mailbox variant, exact directory association
and the current measured R1190 initramfs pin. Each boot file is opened and fully hashed through
the protected pin reader. No caller-supplied pin, FD, script or task-image selector
can replace these inputs.

```python
import time
import harness_private_store as store
from harness_mailbox_images import MailboxBootSources

with store.Directory.root() as root, root.walk(artifact_relative, private=True) as artifacts:
    # Use the actual original owner's remaining cut/cancel in integration.
    with MailboxBootSources(artifacts, deadline=original_cut, cancel=original_cancel) as boot:
        boot.check_preparation()
        snapshot_data = boot.receipt()
        # Retain boot and artifacts until any actual consumer cleanup finishes.
```

The cut is supplied once and must fit the existing pin helper's sixty-second
preparation ceiling. Cancellation/expiry is checked before/around preparation;
no retry rederives a deadline. `check_preparation()` applies that original cut and
signal to fresh held/named inspection. `check()` and `receipt()` remain available
after expiry for bounded inspection, granting no new use or release.

Inspection rechecks the exact qualification bytes, directory name, every held/
named boot-file stamp and extent, private same-volume ownership/mode/ACL/single
link, read-only access and noninheritability. File cursors do not reset or supply
authority. Replacement with identical bytes still refuses because original file
identity changed. The image hashes are initially verified pins; this metadata
inspection does not claim physical consumer reads or hostile-host isolation.

The owner cannot be copied, serialized, reinitialized, subclassed or normally
mutated. Construction failure closes all already acquired descriptors. Close
consumes them once, preserves files and leaves the borrowed directory owned by
its caller. Keep explicit context/consumer lifetimes; a receipt cannot reconstruct
these original handles. The fixed diagnostic below exercises actual archive
preparation and verifies descriptor closure:

```bash
python3 -B scripts/project_env.py python3 -B scripts/harness_mailbox_images.py \
  target/harness-gateway-probes/guest-composite/f7fa13e6ec564b42b6b6b700e6268427
```

Four focused controls use small patched fixture pins solely to test file/FD
custody, replacement/mutation/mode/inheritance, first cut/cancel, immutability and
partial-construction cleanup. The separate diagnostic uses the actual current
R1190 archive and fixed pins: three boot files plus qualification file open,
all four descriptor closes are observed, and no child, disk, VM or provider starts.
The returned scope is `original-protected-mailbox-boot-source-data`, with
image/launch qualification false.

This library and diagnostic remain unselected by current worker roots. They
open no runtime/provider profile or key, create no mailbox root/hold, and grant
no current Node/source/producer, physical completion, usage or accounting credit.
Original private input/image/VM/capture/result support and actual firmware/CLI
measurement follow, before actual host/startup/source integration. Existing task/
generic configuration, image pins and ordinary8 remain unchanged.

### Original mailbox input, disk and VM argument preparation

`scripts/harness_mailbox_vm.py` adds `MailboxVmPreparation`. It borrows an actual
`MailboxBootSources` and a separate private working `Directory`, and owns its
exact `MailboxInput`, fresh sparse disk, channels and installed QEMU metadata
handle. It accepts no replacement deadline/cancel, external FD, child or image
pin: the input keeps the boot owner's original cut and cancellation observation.
Closing the boot owner also cancels the input's future use.

```python
from harness_mailbox_vm import MailboxVmPreparation

# boot, its artifact directory and work remain held through the consumer.
with MailboxVmPreparation(boot, work, complete_mailbox_json) as prepared:
    prepared.check_preparation()
    argv_data = prepared.arguments(host_control_port)
    descriptor_data = prepared.pass_fds
    # Preparation/argv/FD numbers grant no execution or source permission.
```

Validate complete input before creating anything. Boot artifacts and private
work must be separate, with neither inside the other. The constructor exclusively
creates `mailbox-input.json`, `mailbox-manifest.txt`, the required
`mailbox-part-00.bin` through at most `mailbox-part-12.bin`, `inference.in`,
`inference.out` and `vm-disk.raw`; existing names refuse without adoption or deletion. The disk has1GiB logical
size, initially verified against the complete zero-file pin. Writable/read-only
disk access descriptors bind the same original private file. Channels are
original private600 FIFOs. Input, channels, disk and runtime handles remain
non-inheritable until an actual owning launcher explicitly transfers its allowed
descriptors.

The existing `Executable` holder opens only the fixed QEMU role read-only and
checks installed metadata. That OS/toolchain executable is a necessary read-only
external dependency; its implementation/build is not inspected or changed.
Preparation performs no version query, runtime command, child, VM or provider
start. It does not qualify the installed runtime or create a local root budget.

`arguments(port)` requires current original preparation checks and emits the
fixed no-NIC/no-share QEMU argument DATA with the dedicated
`opt/reasonbraid/mailbox-v2` manifest and bounded part entries. Mailbox bytes
stay in the original held input and private part files; they never enter argument
strings or shell source. Commas in derived paths are escaped for QEMU. Only the
three original driver/disk descriptors appear in the inheritance set. Original
input, manifest, parts and directory FDs remain noninherited. A full input has80
fixed arguments, or81 with the diagnostic pause flag; the dedicated admission
bounds count, individual strings and total characters without changing generic/
task argument guards. The optional diagnostic pause flag is a bool, and ports
are exact positive u16 values. No extra command/argument selector is accepted.

`MailboxFirmware` borrows the exact original `MailboxInput` and owns the private
manifest and parts through their actual read-only FDs. It accepts no independent
cut/cancel, supplied FD, alternate input bytes or external file name. Before new
use it checks the original input’s first cut/cancel and every held/named file,
exact bytes, extent, private permissions and noninheritability; inspection after
expiry grants no new use. Refusal closes all acquired handles and preserves
files/borrowed owners. Copying, serialization, reinitialization and normal
mutation refuse. A full preparation now owns20 descriptors, including14 firmware
files, and retains the same three inherited driver/disk descriptors.

Generic/task preparation keeps its original guards and argument values. A
shared private helper now constructs only the unchanged fixed argument vector;
it opens nothing and grants no current authority. The new mailbox preparation
remains a separate type. `check()` observes original metadata/names/bytes after
expiry, while `check_preparation()` and `arguments()` enforce the unchanged cut
and cancellation for new use. Input/disk/channel/work replacement, mutation,
changed permissions/flags or lost boot custody refuses. Before possible VM start,
the disk keeps its exact initial stamp. After possible start, checks permit guest
writes while retaining original identity, size, private permissions and handles;
they never reset the initial stamp or turn a disk observation into completion.

Refusal closes every acquired handle while preserving files and borrowed
owners. The object cannot be copied, serialized, reinitialized, subclassed or
normally mutated. The caller must retain all scopes through any real consumer
cleanup before closing preparation. Construction starts no child. The execution
method below owns its first claim and errors before queries/waits and consumes
actual pending native Child cleanup before these scopes may be released. Outer
producer/source threads remain their actual caller’s responsibility.

Four focused controls cover full input, private files/FDs, fixed arguments,
collisions/refusals, cut/cancel/boot loss and cleanup with small fixture pins/disk
and a simulated runtime. Seven directly affected task-session controls and the
focused generic argument control pass. A separate preparation uses the real
R1182 archive/pins, full413136 input, actual1GiB sparse disk and read-only QEMU
metadata handle: exact input/firmware binding and first cut agree, six preparation
FDs and four boot FDs close, and no process/VM/provider starts. Evidence is under
`target/mailbox_vm_preparation_2026-11-02/`. These historical R1184 checks establish preparation
facts only; the new library remains unselected by current workers. Once-only
execution/full capture/result support follows below. Physical mailbox firmware/CLI
measurement remains before actual Node/startup/source/accounting integration.

### Private handled monitor causes for mailbox execution

The fixed monitor engine now has an internal `_errors` collection seam for the
original owning caller. It accepts an empty list or the existing default `None`;
non-list or nonempty values refuse before child creation. It never clears earlier
causes. This is a private diagnostic collection, not a once-use token, original
producer, current permission or accounting proof. Actual execution still needs
its separate original once-claim and resource/child custody.

During the same monitored call, the engine appends the actual handled observation,
output, cleanup and late input/output identity exceptions in order. The caller
can retain those exact private objects after confirmed child cleanup even if the
ordinary return is an uncertain receipt. Directly raised preflight/command errors
continue to propagate normally; the collection does not suppress them or promise
to record failures outside that monitored call.

Default public callers keep their existing behavior. An observation failure with
confirmed cleanup still returns `observation_unknown`; late input/output identity
failure still returns its fixed unknown outcome. Unconfirmed cleanup retains the
same actual `CleanupPending` child and private errors. Reaped cleanup uncertainty
still raises its actual error or group. Receipt JSON gains no exception objects,
messages, permission, known usage or refined outcome. Signal/wait order and
monitored strength remain unchanged.

Six focused controls use real owned children with controlled metric/fault inputs.
They check exact sensor exception identity after joined cleanup, no cause text in
receipt JSON, refusal of invalid/nonempty collections before a child, ordered
observation/cleanup errors, and a late identity error after actual streamed file
input/output. Existing ordinary missing-metric, CPU/footprint, positive and nonzero
completion behavior also passes. These are cause-retention/lifecycle controls,
not actual sensor-error, VM, full capture or provider qualification.

The mailbox execution owner below uses this seam to retain first causes alongside
original input, capture and cleanup custody. Copying errors or a receipt cannot
create that owner or release a mailbox hold. Physical firmware/CLI measurement
remains before actual original host/startup/source/accounting integration.

### Once-only mailbox execution and bounded observations

`MailboxVmPreparation.execute(port)` claims the original invocation before any
runtime query or OS wait. Only that invocation may construct its launch arguments;
a duplicate, callback reentry or later argv request refuses. The fixed read-only
QEMU holder queries the required version under at most five seconds of the same
first work cut. VM execution gets at most45 seconds and never renews that cut.
Cancellation remains tied to the actual original input/boot owner and local close.

The launcher checks the original input, boot sources, disk, channels, work and
runtime again after query and metric/work preflight waits, immediately before
spawn. Only the three original driver/disk descriptors are inherited. CPU30s,
current footprint3GiB and combined retained output524288 bytes are monitored
limits with the existing sampled-observation limits, not hard realtime promises.

```python
# All original borrowed scopes remain held until execute and close finish.
with MailboxVmPreparation(boot, work, complete_mailbox_json) as prepared:
    observed = prepared.execute(host_control_port)
    receipt_data = observed.data()   # Copies of bounded observations, not authority.
    answer_data = observed.answer_data()
    # {"kind": "answer", "body": b"..."}, or named successful nonpublishable DATA.
```

`MailboxVmResult` retains exact bounded stdout/stderr bytes, a frozen first child
receipt, original input length/hash and private actual causes. It cannot be
constructed publicly, copied, serialized, extended or normally mutated. `data()`
returns independent JSON-compatible copies and unknown provider usage/outer
outcome; it does not expose private exception text. `answer_data()` additionally
requires complete successful child observations, confirmed group/reap/output/final
CPU facts, no retained causes and full original input/boot readback. It then uses
the independent full65536-byte CLI projection described above. Empty, NUL and
too-large successful answers remain named nonpublishable DATA; partial/failed
capture cannot become a known answer.

`prepared.captured_data()` retains bounded raw stdout/stderr and a copy of the
first receipt even when execution raises. Later cleanup cannot rewrite that first
uncertainty. Actual pending Child cleanup is consumed synchronously while all
original files and borrowed scopes remain held. Already-reaped errors propagate
without retrying a signal or command. Exact handled and propagated causes remain
private in `prepared.private_causes`; uncertain labels never establish usage.

A concurrent `close()` cancels and waits for the original invocation before
closing owned descriptors. Multiple close callers wait through actual final FD
cleanup. An interruption while waiting is retained and raised after cleanup;
it cannot strand a child or make a second closer return early. Calling close from
the active execution thread refuses and retains custody. This invocation barrier
is not an outer thread join: the caller must still consume its actual producer,
source and controller threads before closing their borrowed owners.

Ten focused controls use actual local owned children and disk/output streams with
controlled runtime query/argv/metrics. They cover the full524288 capture and65536
escaped answer, final spawn checks, once-use, private causes, pending/reaped cleanup,
late readback, concurrent close and interruption. Three directly affected monitor
controls and four original preparation controls pass. These controls do not run
actual QEMU or the mailbox firmware/CLI/provider path. That dedicated native
measurement remains next; original Node/current permission, source/producer joins,
private accounting and later feature qualification remain separate. The new
mailbox library is still unselected by current workers.

### Exact full mailbox synthetic request carrier

The existing generic/task provider validator keeps its65536-byte limit per text
value. A full413136-byte mailbox envelope therefore needs a dedicated carrier;
the overall2MiB source frame allowance alone does not make it acceptable.

`scripts/harness_mailbox_provider.py` supplies `MailboxDiagnosticBroker` for the
synthetic mailbox diagnostic. It retains the actual original `MailboxInput`, uses
that input’s identical first deadline and checks original file/cut/cancel before
and after validation. Its model, synthetic credential shape, one-call allowance,
2MiB request/response and2048 output settings are fixed.

```python
from harness_inference_broker import Policy
from harness_mailbox_provider import MailboxDiagnosticBroker, MODEL

policy = Policy(synthetic_endpoint, MODEL, prepared.input.deadline,
                max_response_bytes=2 * 1024 * 1024)
gateway = MailboxDiagnosticBroker(policy, synthetic_credential, prepared.input)
# A source frame may now carry prepared.input.data as its exact final user text.
# This grants no original Node/source admission or provider/accounting authority.
```

Each user item must have exactly one typed `input_text`; its final user value must
match the complete original mailbox bytes exactly, including whitespace/escapes.
A shallow validation projection replaces only that one value with empty text for
the existing structural/type checks. The original body is neither mutated nor
replaced: only its complete original text is encoded for transport. Every other
text/schema/field retains existing bounds; remote content, duplicate JSON fields,
wrong route/model, changed or ambiguous user input and oversized frames refuse.
Later assistant history is allowed, as in the existing Rust association contract.

Original input replacement, expiry or cancellation refuses before transport/call
charge. Exact file-check exceptions remain in `gateway.private_causes`; public
refusal JSON contains only a fixed reason. The existing irreversible one-call
charge and credential/transport guards still apply. These are diagnostic file and
DATA associations, not actual source/Call custody or current permission.

Six focused controls pass with real held input files and controlled version/query
transport, plus seven existing provider-input and eight actual local synthetic
broker controls. The original65536 default still refuses the full envelope; the
dedicated path preserves it unchanged. No actual mailbox QEMU/firmware/CLI path
is qualified by those controls.

A valid65536-byte non-NUL control-character answer produces1,181,558 bytes in
the synthetic Responses stream, which repeats text in three events. The dedicated
mailbox broker/guest bridge now allows at most2MiB responses, and the new measured
mailbox archive above binds that exact bridge. Generic/task responses retain
1MiB. This repairs the measured response boundary without widening their profiles.

### Full-answer synthetic response fixture

`scripts/harness_mailbox_fixture.py` supplies `full_response(answer)` and the
owned local `provider_fixture`. The builder accepts1–65536 UTF-8 bytes, excludes
NUL/surrogates, JSON-escapes the answer and binds the existing fixed six-event
synthetic Responses shape. Its three answer insertions must still occur exactly
once each in the fixed template; drift refuses. Every encoded response stays
within2MiB. The older helper’s1024-byte parameter bound is unchanged.

```python
from harness_mailbox_fixture import provider_fixture

with provider_fixture(work, synthetic_credential, "\x01" * 65536,
                      deadline=prepared.input.deadline) as (endpoint, fixture_data):
    # Use the dedicated policy/example above while retaining work and preparation.
    pass
# Actual fixture thread and listening socket have been consumed before return.
```

The fixture accepts only a local private original working directory, finite first
cut and fixed synthetic credential shape. A single owned native server thread
handles the request directly with finite socket waits; it starts no daemon or
additional handler threads. It saves one bounded original request, records actual
auth/model/body observations, and returns valid bounded SSE. Cleanup retains the
borrowed work until the actual thread join and socket close finish, including a
join interruption or body error. Diagnostic booleans do not grant outer guest/
source completion or accounting authority.

Five focused controls pass, including actual owned curl over local HTTP with the
full413136 input and1,181,558-byte escaped-answer response. Exact request/response,
auth, one-call and host positive controls agree, with actual thread/socket cleanup
consumed. Thirteen program, six carrier, four boot-source and one directly affected
archive-binding controls pass. A new actual archive/full readback and boot-source
preparation pass as described above. Those controls alone establish no mailbox
VM delivery. The actual complete firmware-v2 measurement now passes as described
below; original Node/source/accounting integration and later feature
qualification remain separate.

### Actual full mailbox diagnostic and repaired delivery carrier

The fixed diagnostic uses actual original boot/preparation/execution and the
synthetic full-response fixture. It keeps one first55-second preparation cut,
CPU30s/wall45s/3GiB/524288 capture guards, original input/boot readback and all
actual source/fixture/Child cleanup. Its final JSON report is observations DATA,
never Node admission, confinement, private completion or usage proof.

Historical R1189 invocation, using the then-current single-file archive:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_input.py \
  target/harness-gateway-probes/guest-composite/a44ed5eaff13453b9143ab478a44ce05
```

At R1189 revisione696ed9c, this full boundary returned nonzero. The actual413136-byte opaque input
run reaches the existing CPU guard at30.006322708 observed seconds and34.799564
elapsed seconds, before `firmware_mailbox_read`; no provider request occurs. It
retains2376 stdout bytes/stderr0. The original input and boot pins reverify, and
all actual child/group, source/fixture threads, socket, six preparation/four boot
FDs and three directory handles close. A child exit code of0 cannot override
`cpu_guard`, incomplete output or missing final CPU/completion observations.

A single controlled comparison changes only input DATA to19940 bytes while
keeping the same archive/runtime/guards and full escaped65536-byte answer. It
completes with3.638784166 observed CPU seconds and3.866242042 elapsed seconds,
exact firmware hash/input and provider final-user association, full independent
answer projection and397313 combined capture bytes. Actual lifecycle cleanup is
consumed. This localizes the size-sensitive failure to the selected firmware
input-delivery path; it does not qualify the complete input boundary. The full
response/CLI path works in that smaller-input diagnosis.

The [Linux fw_cfg ABI](https://www.kernel.org/doc/Documentation/ABI/testing/sysfs-firmware-qemu_fw_cfg)
describes raw blobs delivered through the firmware registers. It gives no timing
or throughput guarantee. The diagnosis uses published interfaces and actual
observations; it does not infer private kernel/QEMU implementation details or
classify an upstream defect. The project owns its chosen full-size carrier.

R1190 implements a small fixed manifest plus at most13 firmware parts of at
most32768 bytes, retaining the complete original input and private held files
through cleanup. Focused actual file/custody/once-run controls and a controlled
public-shell reconstruction pass, including missing/duplicate/corrupt/unknown
part refusals. New complete archive/readbacks and its static pin are recorded
above. CPU/wall/output guards and logical input capacity are unchanged.

The displayed R1189 command and failure refer to the historical single-file
archive. Current preparation requires the firmware-v2 archive above; the native
probe now checks all20 preparation descriptors and guest manifest/part count.
The actual full repeat now passes on source f84286fb:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_mailbox_input.py \
  target/harness-gateway-probes/guest-composite/f7fa13e6ec564b42b6b6b700e6268427
```

All13 retained parts reconstruct the original413136 bytes exactly. The guest
reports that same length/hash, and the actual retained provider request's final
user text independently matches the complete original bytes. The full65536-byte
answer (all0x01) matches independently. One synthetic call returns1,181,558 response
bytes; complete VM capture is397868 stdout bytes/stderr0, within the unchanged
524288-byte cap. Observed direct-process CPU10.9742s/elapsed11.1035s remain inside
CPU30/wall45; these run observations are not a portable timing benchmark.

Actual direct child exit0/reap, group signals, complete output/final CPU,
20 preparation/four boot/three directory closes and all source/fixture thread/
socket cleanup pass. Private causes are0 and native no-background census passes.
`diagnostic_qualified` is true; production/launch qualification stays false and
live provider calls are0. Neither these observations nor a complete answer
creates original Node/source/Call, terminal or usage/accounting authority.

Exact command/native report and independent checks are retained under
`target/mailbox-firmware-native_2026-11-08/run-jbsm7b_x/`; complete input/parts,
provider request, raw capture and answer are in
`target/harness-gateway-probes/mailbox-native/8194da136f4b48e393d8a98cd662be69/`.
The original guarded failure remains under `target/mailbox_native_2026-11-02/`.
Original Node/source/Call/accounting integration and later full feature
verification stay separate.

### Current verification and publication boundary

The most recent consumed full local checkpoint passes all eight steps on
clean131d9f6f. Published521c9c30 then has successful actual Rust, doctrines and
supply-chain workflows, with full logs, native PG/demo/mailbox/rollback results
and uploaded artifacts consumed. The earlier7e64a44f publication and its remote
failures remain historical; its one-time local-CI exception is consumed.
[The build annex](annex-building.md) gives the exact qualification limits and
original repair evidence. Normal approximately300-commit push cadence resumes;
future pushes require full clean local CI and actual remote consumption.

Later local call/lifecycle/ZIP changes have focused checks and complete linked
docs, and the full firmware-v2 physical diagnostic above now passes. They do not
inherit published521c9c30 full/remote qualification. Four historical causes retain
their scoped P1 affected-runtime production gates; no release or activation is
implied. Next is the owned task-tree placement repair, then original Node/source/
Call binding and accounting work before complete feature qualification.

### Parked operator-workflow comparison

The director’s2026-11-02 DBIQNP discussion reviewed DeepSeek SuperAgent’s public
design: a single-repository coding agent, complementary to ReasonBraid’s wider
model-neutral governance/deliberation scope. Operator presentation, observe-only
GitHub/CI intake and bounded priority for human follow-ups are proposed under
`PEER-COLLAB.6.1`, `.6.2` and `.6.3`, with explicit revisit triggers and acceptance
criteria. No connector, dependency or policy adoption is implemented. The durable
comparison is `docs/tasks/artifacts/peer_collab/2026-11-02_deepseek-superagent.md`, and
`docs/parking-lot.md` records the triggers. The firmware work remains active.

### Conservative uncertain report delivery

Use `report_uncertain` for an immutable local `CompletionUncertain` report.
It carries the same original event ID and strict core report as ordinary report
delivery, including an exact saved Answer when one exists. For example:

```json
{
  "kind": "report_uncertain",
  "event_id": "evt_ffffffff-ffff-7fff-8fff-ffffffffffff",
  "report": {
    "command_id": "mbc_ffffffff-ffff-7fff-8fff-ffffffffffff",
    "attempt_id": "patt_ffffffff-ffff-7fff-8fff-ffffffffffff",
    "outcome": {"status": "answer", "body": "Exact saved answer"},
    "usage": {"calls": 0, "input_tokens": 0, "output_tokens": 0, "wall_clock_seconds": 0}
  }
}
```

This is an operation inside the required session envelope. The outer archival
mode retains full-held `outcome_unknown` accounting; it never runs ordinary
Answer publication. Zero usage fields release nothing. The core
`outcome_unknown` report variant remains body-free; this separate operation can
archive an unchanged core Answer as data while its execution stays unknown.
Other immutable uncertain report variants use the same conservative path.

The actual current signed caller must still match the original node, Role,
tenant and complete retained claim/site-binding history. Allocation/root/source/
handling/accounting lock order and final current-session checks remain in force.
New Handle or Send permission is unnecessary for this original bookkeeping; it
creates no grant, reservation, reply, sender quota use, input ACK or producer.

Successful first recording and exact replay return `report_accepted` with
`state: outcome_unknown`. Original report/event/body/counts and first acceptance
epoch/time stay fixed across a newer current carrier lease. Changed intent
refuses. An ordinary report replay of that same archived answer stays unknown;
it cannot publish or turn zero counts into known credit. Conversely, uncertain
mode refuses an already-known receipt rather than acknowledging it as unknown
or rewriting its accounting. Storage/late-context failure rolls back the whole
provisional closure and receipt; uncertain commit remains a reconciliation error.

An explicit `publish_saved` correction still requires current Admin plus Send,
with its independent original-source gates. It can publish the exact archived
answer without resolving original unknown execution or releasing its full hold.
Private wire delivery has focused synthetic signed-service controls. Node
admission and original single-Call host completion have their separately scoped
controls and selected controller composition described earlier; production
activation and complete service-loop qualification remain later owned work.

The Rust Node now exposes `deliver_mailbox_report(command_id)` for a report
already frozen in its journal. It derives the original scope/issuing node and
fixed event/payload/version/disposition, then uses the actual current strict
channel. A pending Offline report stays deferred; a recorded acceptance returns
historical DATA. Canceled or failed delivery/reopen resends the same intent,
retaining the first acceptance epoch/time across a newer carrier. The API never
restores a producer or changes local budget or original result. It sends no
separate input ACK; the actual server report service owns guarded reply/quota/
central settlement/ACK effects.

Ordinary replay can preserve a prior OutcomeUnknown archive. The actual wire
reader verifies the replay flag and current pair; receipt storage accepts that
conservative history while leaving the ordinary local report unchanged. A new
ordinary-known unknown response remains refused. The per-command loopback HTTP/
SQLite controls pass with exact65536-byte saved answer, full holds and no live
owner reconstruction. Signed-service/TLS/real-provider/complete-loop qualification
remain later owners. The selected actual Native controller composition is
described in the startup section above. Bounded pending Node
delivery is now explicit: `deliver_pending_mailbox_reports(after, limit)` scans
1 through 16 markers and returns receipts, deferred IDs and a scan continuation.
Empty pages can continue; errors preserve earlier committed acceptances, so retry the
same input cursor. Restart from `None` after reconnect; scan end does not promise
all reports delivered. See the node journal's frozen-report and pending-page
sections for API examples and limits; PEER-COLLAB.4.4.5.6.5.2.1–2 own the
focused results.

## Prepared signed-service dispatch

A private dispatcher accepts only the byte-gated request and calls the existing
actual signed-caller service for its intent. The service still owns current
credentials, current authority, lock order and the whole transaction. The adapter
starts no extra transaction and copies no authority predicate.

Only the creating claim service's Original branch produces an original BODY
response. Replayed offers produce `claim_known`, an original identifier/audit/time
receipt with no body. Exact Empty remains fixed even after new mail, while
`not_admitted` reports bounded scan progress without inventing an Empty result.
Command and claim inspection retain their historical-only metadata meaning.

| Prepared transport data | Byte allowance |
| --- | --- |
| Complete metadata response | 22528 |

Every successful response has fixed version9 and one tagged `result`. Metadata
kinds cover claim-known/Empty/not-admitted, received/report-accepted, inspection/
historical-Empty, correction-published, start-checked and fixed not-found/
incomplete/denied/refused results. Receipt results distinguish first recording from exact replay
and preserve original timestamps. A denial returns its typed audit identifier,
without arbitrary reason text. Domain refusals use a closed code and, where
applicable, typed publication reason and administrative audit reference.

Metadata contains no body, saved report JSON, fencing token, execution owner or
permission. Its allowance covers three1024-byte references at sixfold escaping
plus4096 fixed bytes. The fixed ceiling exceeds the declared maximum field/key,
object, number, identifier, timestamp and status widths; a structural maximum
serializer witness checks those shape premises. A separate start-check witness
includes sixfold escaping of128 node bytes and fits the same4096 fixed allowance.
These fixtures establish byte bounds, not valid handling history or host completion.

`check_start` calls the actual current signed service described
[above](#prepared-current-authority-before-a-producer). A successful
`start_checked` result has only `command_id`, derived `tenant_id`,
`recipient_role`, `node_id`, current `lease_epoch`, `checked_at`,
`handle_authorization_id` and `send_authorization_id`. Denial returns the fixed
`denied` result and audit ID; a closed window returns refusal code
`window_closed`, and changed policy/source eligibility returns `ineligible` with
a typed reason. The result starts no provider and constructs no Node/host owner.
For example, after replacing the command's policy version, this check returns
`ineligible` / `policy_changed` even when the replacement has wider limits.
Repeated checks obtain fresh observations, with no new command or reservation.

For example, a first transport receipt returns `received` with `replayed:false`;
its duplicate has the same receipt instant and `replayed:true`. A known failure
report returns `report_accepted` and its recorded closed-no-reply state, with no
input ACK implied. An explicit saved-answer correction returns only its fixed
reply identifier, not the saved text; original execution remains unknown and
held. It still needs actual Admin plus Send, without adding current Handle.

An actual service error produces no successful encoded result. Original typed
errors, including unconfirmed commit/deadline outcomes, remain available to the
transport boundary; they are not converted to a success or safe retry. The
outward diagnostic is fixed and the boundary must not serialize underlying error
causes. The adapter is now mounted through the production9/8 router with actual
signed9 caller guards. Full fault/window qualification remains the later9
activity. These transport controls do not qualify an original host or provider.

## Production mailbox9 HTTP

The normal node router mounts POST `/v1/nodes/mailbox` beside the ordinary9/8
routes. The three selected HTTP controls use that same application listener and
real signed9 sessions, with synthetic Handle/policy/report inputs. They no longer
mount a second private mailbox router.

The actual guarded caller snapshot requires the signed version9, original
handshake token digest and handshake epoch to match the current unexpired lease.
It retains existing node/certificate, current Role/tenant, import, policy, clock
and authority checks. After a lock wait and before commit, the caller locks the
actual lease and re-reads this predicate with advancing database time. A separate
version metadata lookup cannot grant admission. Signed8, unversioned issuance,
and controlled token-only or epoch-only stale bindings all receive401 before
claim, accounting, quota, ACK or authorization writes, even with a valid9 body.
Old8 ordinary traffic retains its original vocabulary. Changing a request's
version is no upgrade or credential repair.

For example, first complete an actual signed9 handshake with the configured
channel, then use the explicit Node API above. Keep the original request/event
identifiers across uncertainty; a lost creating response can replay only BODY-free
history. Route availability grants no recipient opt-in, Handle/Send/Admin,
provider credential or producer custody. Automatic worker integration and
protected operator setup remain later work.

The request is body-only JSON, with no query selector and no compressed encoding.
Uncompressed `identity` is accepted without ASCII case sensitivity.
Content length above396019 refuses immediately. Chunked bodies are checked
against the remaining allowance before extending the owned buffer. The whole
body read has a15-second deadline, before parsing or entering a signed service.
A slow body cannot retain a database transaction. The strict codec then checks
version/shape/context before actual services validate current credentials and
current authority. A development-principal header supplies no mailbox authority.

| Handler result | HTTP behavior |
| --- | --- |
| Complete successful service result | 200 JSON with fixed version and tagged original or bounded metadata. |
| Invalid JSON/shape/context or query selector | 400 `invalid_command`, with fixed sanitized text. |
| Old/future prepared payload version | 400 `protocol_incompatible`; no fallback. |
| Body excess by content length or chunks | 413 `invalid_command`, before deserialization. |
| Not declared JSON or compressed encoding | 415 `invalid_command`. |
| Body not completed by its deadline | 408 `invalid_command`, before service/audit work. |
| Stale/incorrect credential or ineligible current lease/local binding | 401 `unauthorized`; no principal-header substitute. |
| Changed original claim context or incomplete operation history | 409 `invalid_transition`; inspect original state. |
| Authority changes during provisional original work | 403 `unauthorized`, with whole provisional rollback. |
| Storage/response unavailable | 500 `dependency_unavailable`; reconcile original identifiers. |
| Actual guard reports commit acknowledgment uncertainty | 500 `commit_outcome_unconfirmed`; inspect before retrying. |

An authenticated service's denied/refused DATA remains its tagged result, with
its real audit reference where supplied; this differs from an ineligible session
that cannot enter the service. Error bodies never format participant/credential
text or underlying storage causes. A missing service response does not establish
that nothing committed: retain the original claim/event specification and use
historical inspection or the same durable report identity, never manufacture a
new execution owner or safe paid retry.

The selected HTTP scenario sends a full65536-byte original input and a fully
escaped65536-byte synthetic Answer. Reply, quota, ACK and terminal receipt use
the same actual service transaction. A real receipt-insert storage fault is
checked for whole provisional rollback and sanitized error; exact replay retains
its original metadata. Typed commit-error mapping is tested separately from a
native commit fault. The focused service cases qualify those transaction
results. Full fault, host and provider qualification and the production9
rollout remain separate. The supported local path uses the
[explicit node CLI configuration](#select-mailbox-progress-in-the-node-cli).

## Explicit handling action

The `message_handle` grant vocabulary and actual server evaluator's tenant-only
rule are implemented. This prepares admission for the authenticated role's own
mailbox through the signed9 endpoint. An explicit live matching grant
must fit its original enrollment boundary. Administration, thread authority,
ordinary `message_send` and membership imply no handling permission.

Handling also does not imply sending: a later reply needs a separately applicable
`message_send` grant and all current send checks. A valid action alone supplies
neither input disclosure, lease/binding, protected local opt-in, finite budget nor
original producer custody. [Authority](authority.md#explicit-mailbox-handling-authority)
gives the action and selector rules.

Default enrollment remains unchanged. It retains ordinary sending and leaves
handling absent. Recognizing the new action never widens an old or new default
boundary or its grants. Explicit [additional Handle grants and finite policies](authority.md#configuring-a-finite-mailbox-policy)
have public administration workflows within an existing Handle-permitting
parent. Those requests create no protected local opt-in or execution owner.
Authenticated9 claim/completion dispatch is mounted. Operators enable
the mailbox Worker separately on the supported host through the
[explicit node CLI configuration](#select-mailbox-progress-in-the-node-cli).

## Recipient policy and allocation storage

Migration `0131_mailbox_policy_allocations.sql` adds two tenant-owned tables.
The migration creates no policy, allocation or grant rows. The configuration
schema and private finite reservation, exposure and settlement services are
implemented with focused checks described below. Public [policy configuration
and inspection](authority.md#configuring-a-finite-mailbox-policy) and
[additional Handle grants](authority.md#public-additional-handle-grant-request)
are available; authenticated node handling now uses the signed9 endpoint above.

| Table | Record and constraints |
| --- | --- |
| `mailbox_policy_versions` | An immutable version keyed by tenant, recipient role and positive signed 64-bit version. It holds an `enabled` flag, finite recipient total/attempt/root ceilings, reply depth/concurrency, issuance/expiry, admission-audit reference and creation time. |
| `mailbox_allocations` | The recipient's current policy-version selection, keyed by tenant and role. Its foreign key names that exact tenant/role/version. Identity and creation time cannot change, and its version cannot move backwards. |

`enabled` belongs to the immutable version and defaults to false. Enabling,
disabling or changing limits therefore needs a new version, followed by an
explicit pointer update; an old version cannot be overwritten. New configuration
is data: it supplies neither a `message_handle` grant, protected local opt-in,
authenticated node/lease nor an execution owner.

For example, a disabled version can declare:

```json
{
  "enabled": false,
  "total_dimensions": {
    "calls": 0, "input_tokens": 0,
    "output_tokens": 0, "wall_clock_seconds": 0
  },
  "per_attempt": {
    "calls": 1, "input_tokens": 100,
    "output_tokens": 200, "wall_clock_seconds": 10
  },
  "per_root": {
    "calls": 3, "input_tokens": 300,
    "output_tokens": 600, "wall_clock_seconds": 30
  },
  "max_reply_depth": 2,
  "max_concurrent": 1
}
```

This shows the limit fields, not a new HTTP request. Zero total is a hard finite
ceiling, never free or unlimited spending. The private guarded ledger counts
recipient spend and applicable unknown holds across **all** versions; advancing
the pointer does not reset them. The migration itself creates no reservation;
the internal transaction service described below owns that operation.

Each resource object requires exactly `calls`, `input_tokens`, `output_tokens`
and `wall_clock_seconds`, with whole nonnegative values through
18446744073709551615. Null, missing or extra fields, strings, fractions, negative
and over-limit values refuse. The root covers the attempt in every dimension;
the attempt covers a call and positive wall time. Depth fits unsigned 32-bit,
concurrency is positive and fits that range. Issuance/expiry/creation times are
finite, expiry follows issuance, and allocation update time is finite and no
earlier than creation. These are stored-data checks, not a sample of the live
admission clock.

The recipient foreign key includes its tenant, and the audit reference also
includes its tenant. A role or audit record belonging to another tenant cannot
satisfy those keys. The audit reference remains correlation data; future policy
writes must independently authenticate and admit the issuer under the actual
guarded authority contract.

Both tables enter the tenant-data ledger and own-tenant export selection in the
same migration slice. Their dependency order is identities/audit, then policy
versions, then allocation; there is no self-reference, cycle or assigned sequence
key. The documented site-operator SELECT/INSERT grants include them. Existing
checked fixture plans declare the new children before their parents; the cleanup
helper's explicit scope checks remain intact.

One selected native PostgreSQL control applied the migration and exercised these
constraints, exact zero/maximum resource readback, immutable versions,
forward/backward allocation selection, actual carried dependency order and owned
cleanup. Other suites and complete export/import relocation were not run in this
slice. Root storage is described below; full relocation/custody qualification and
physical ledger/services stay separately owned before automation is enabled. Current
ordinary8, profile and provider execution remain unchanged.

## Immutable conversation roots

Migration `0132_mailbox_roots.sql` adds `mailbox_roots`, keyed by tenant and the
exact original message reference. It creates no rows or grants. Ordinary sending
and enrollment do not create a root; guarded mailbox admission and reply
inheritance create and retain the original finite root.

A root records the founding recipient and immutable policy version, its finite
issuance/deadline, audit reference and creation time. Its composite foreign keys
require the original message to belong to that tenant and recipient, the policy
to belong to that same founding recipient, and the audit record to belong to the
tenant. Message references remain opaque text of 1–1024 UTF-8 bytes; they are
not parsed or normalized as UUIDs.

The root's aggregate resource ceiling, maximum reply depth and concurrency come
from its **original policy version**. They are not duplicated into fields that a
later policy update could enlarge. For example:

| Event | Existing root's limits |
| --- | --- |
| Recipient starts a root under policy version 1: three calls, depth two, one concurrent attempt | Three calls, depth two, one concurrent attempt |
| Recipient later selects version 2: nine calls, depth nine, three concurrent attempts | Still three calls, depth two, one concurrent attempt |
| Another recipient handles an inherited reply | The same root limits still apply; that recipient also needs its own authority, current policy and headroom |

This is how the stored cap provenance is represented. The private reservation
service checks aggregate usage, active counts and unknown holds against these
original limits. A stored row itself authorizes no execution. A disabled policy
can be referenced as data; successful live admission requires separate checks.

For an authorized reader with the existing tenant filter, the fixed limits are
resolved through the original version:

```sql
SELECT r.root_message_id, p.per_root, p.max_reply_depth,
       p.max_concurrent, r.issued_at, r.expires_at
FROM mailbox_roots r
JOIN mailbox_policy_versions p
  ON p.tenant_id = r.tenant_id
 AND p.recipient_role = r.founder_role
 AND p.policy_version = r.policy_version
WHERE r.tenant_id = $1 AND r.root_message_id = $2;
```

Issuance, expiry and creation must be finite; expiry follows issuance. At insert,
the root window must fit inside **both** the original message window and the
founding policy window, with equality allowed. Its deadline therefore cannot
outlive either original. Every root update is refused, including a change of
policy version or deadline; legitimate tenant and owned-fixture cleanup can
still delete rows. These stored-time checks do not establish a current lease,
authenticated issuer or live admission clock.

The table is classified as carried tenant data, selected by its own tenant, and
included in the operator SELECT/INSERT instructions. Import ordering puts the
original message, policy and audit before its root, with no self-reference or
assigned sequence. Checked cleanup plans declare it before any parent they
remove, including the focused policy-storage plan.

The selected native control covers source/tenant/recipient/audit/version and
window refusals, immutable updates, exact full-byte opaque references, original
caps after pointer advancement, carried selection/order and scoped cleanup.
Complete relocation/custody and the later runtime remain separately owned. In
particular, the guarded service must derive inherited roots and depth from
stored lineage and prevent a known reply from founding a fresh budget; this
schema slice alone does not enforce that behavior.

## Message lineage and logical admission storage

Migration `0133_mailbox_lineage_admission.sql` adds two immutable tenant-owned
records. It creates no rows, grants or handling endpoints. Public send and
manual acknowledgement retain their authority, quota and response contracts.
The private atomic
admission service below can create these records with the first command;
ordinary replies retain known lineage, and missing pre-root ancestry can be
caught up atomically as described below.

| Table | Meaning |
| --- | --- |
| `mailbox_message_lineage` | One exact message/tenant/recipient belongs to one original root, with its input depth and creation time. Source and root foreign keys hold tenant scope. |
| `mailbox_handlings` | One logical admission per tenant/input/recipient, referencing that exact lineage, an initial same-tenant audit record and finite admission time. |

The original root message has depth zero. A different message with inherited
lineage must be a reply and have a positive depth, or the explicit stopped value
`null`. Numeric depth fits unsigned 32-bit. A root cannot have null depth, and a
reply cannot reset its inherited depth to zero.

For example, with a root maximum reply depth of two:

| Stored input | Depth | Structural admission result |
| --- | --- | --- |
| Original question | 0 | May admit a handling that could produce reply 1 |
| Inherited reply | 1 | May admit a handling that could produce reply 2 |
| Inherited reply | 2 | No further automatic reply; ordinary mail remains available |
| Stopped manual descendant | `null` | No automated admission; retain the original root |

`null` is an explicit automation stop, used when further manual descent cannot
be represented in the supported depth range. It is never interpreted as zero,
a new root, unmetered work or a fresh budget. Subsequent manual descendants must
retain that root and stop. Private admission validates direct actual ancestry
and checked depth; shared send preserves known manual lineage. Missing pre-root
ancestry can be caught up atomically as described below.
These table constraints alone
do not authenticate caller-supplied lineage or prove a real conversation path.
There is no self-referencing foreign key that would make tenant import cyclic.

A logical handling insert requires a representable input depth whose **next**
reply fits the original root's maximum. Admission time must be finite and inside
both source and root windows: their start is included and their expiry excluded.
A duplicate logical key refuses, and neither lineage nor admission can be
updated to change its root, depth, recipient or initial admission. Legitimate
tenant and owned-fixture cleanup can still delete them.

The logical record is an immutable admission identity, not the execution state
machine. Physical commands retain their own original policy, reservation,
issuing lease, exposure, outcome and settlement. The initial audit reference and
stored time remain data; live authority, recipient opt-in, current lease,
headroom and atomic effects still require guarded services.

An authorized reader can distinguish known lineage from a logical admission:

```sql
SELECT l.root_message_id, l.input_depth, h.admitted_at
FROM mailbox_message_lineage l
LEFT JOIN mailbox_handlings h
  ON (h.tenant_id, h.input_message_id, h.recipient_role)
   = (l.tenant_id, l.message_id, l.recipient_role)
WHERE l.tenant_id = $1 AND l.message_id = $2;
```

Both tables are carried by their own tenant filter and included in the operator
SELECT/INSERT instructions. Import orders source/root before lineage, then
lineage/audit before handling. Checked cleanup plans include the new children,
including the earlier policy/root controls; scoped lineage/handling cleanup
preserves original messages and roots.

The selected native control checks structural bindings, finite windows, depth
and kind refusals, stopped descendants, unique logical admission, immutable
updates, carried selection/order and cleanup. R1219 keeps its structural fixture
separate from public reply inheritance: real reply source messages are published
before parent lineage, and an explicit zero-row check precedes the schema
inserts. This lets a foreign-key control measure the intended binding rather
than collide with the lineage that public send correctly stores for a known
parent. No production inheritance or constraint is weakened. It does not qualify guarded
inheritance, actual dispatch, accounting or complete relocation. Portable
lineage/admission/accounting history will remain separate from site-local
original dispatch bindings: importing history must not create a delivery permit,
even if the destination has the same node identifier and lease epoch. That local
binding storage is described below; the signed9 endpoint independently checks
its actual local binding and current caller.

## Original physical command and local binding storage

Migration `0134_mailbox_original_commands.sql` adds immutable physical command
and original reservation records. It creates no commands, bindings or grants.
The signed9 production endpoint now dispatches claim and report operations;
this storage primitive grants no admission by itself.

| Table | Scope and record |
| --- | --- |
| `mailbox_commands` | Carried tenant history: globally unique command and reservation identifiers, exact logical input/recipient, original recipient-policy version and audit, original node/issuing epoch, full finite hold, source-body SHA-256 and issuance/expiry. |
| `mailbox_local_bindings` | Excluded site state: one original command bound to this site's same-tenant enrolled node and original issuing epoch, with a finite binding time. Tenant export does not carry it. |

The command's logical, policy and audit foreign keys include tenant and recipient
scope. Its original node and epoch are correlation history, with no foreign key
from carried records into this site's nodes, leases or credentials. A positive
issuing epoch alone cannot authenticate a current lease.

Before insertion, the command's window must fit the original source, root and
recipient policy windows, and start no earlier than logical admission. Its
finite four-dimensional hold must cover a call and positive wall time, fit the
original root aggregate cap and fit the captured recipient policy's per-attempt
cap. Null, missing, malformed or over-limit resource dimensions refuse; zero
token amounts remain finite zero. Source-body SHA-256 must have exactly 32 bytes
and match the original full UTF-8 body, including whitespace and non-ASCII text.
Expiry follows issuance. These structural checks neither reserve aggregate
headroom nor establish current permission, opt-in or dispatch.

For example, an original root can cap calls at three while a newer recipient
policy allows a larger attempt. A command holding four calls still refuses
against the original root. The current policy cannot replace that root ceiling.
Every command and local-binding update refuses; a command cannot replace its
reservation, source digest, original epoch or held amount after creation.

A site-local binding must match the original command's node and issuing epoch,
reference an actual same-tenant local node, and have a finite binding time in
`[issued_at, expires_at)`. The future guarded **original** claim must create it;
a missing binding must never be repaired from imported command metadata during
delivery. Its presence is still data, requiring current authenticated node,
credential, fencing token/lease, role, policy and budget checks. It supplies no
original producer, host custody or completion proof.

| Situation | Boundary |
| --- | --- |
| A command is exported with its original node and issuing epoch | Portable accounting/provenance history only |
| The destination happens to use the same node id and epoch | No local binding is created, and that coincidence is no delivery authorization |
| A later current lease authenticates an original saved report | Current proof and original issuing epoch must be checked separately by the signed9 guarded endpoint |

The actual export selector carries commands and excludes local bindings even
when local rows exist. Import ordering places logical admission, policy and
audit before command. The excluded local child references command and local
node; no carried dependency points the other way. Operator SELECT/INSERT lists
include the carried command table. Checked cleanup explicitly removes local
bindings before commands or local nodes, including all prior schema controls.

Mutable exposure/outcome/usage accounting is stored separately, as described
below. The immutable command retains its complete original hold. A missing or
invalid accounting child must be treated as unknown/ineligible and retain that
hold; it must never disappear from a sum or be inferred free at expiry. The
future guarded claim will create command, accounting and local binding atomically,
and aggregate services must start from all commands with a fail-closed lookup.
No backfill invents a reserved, offered or measured history.

One selected native control checks original bindings, exact maximum token/zero
resource storage, source hash, cap/window refusals, command/reservation uniqueness,
immutable updates, same-tenant local node/original-epoch checks, actual carried
selection/order and scoped cleanup. It uses node rows only as structural FK
fixtures. Complete relocation/custody, authenticated admission/current lease,
mutable accounting, request/report replay and execution remain separately owned;
this is not a native import or runtime qualification.

## Command accounting and effective holds

Migration `0135_mailbox_command_accounting.sql` adds the carried
`mailbox_command_accounting` child and read-only `mailbox_accounting_effective`
view. It creates no rows or grants and invents no historical reserved or offered
state. This is structural accounting storage. Private recipient/root reservation
sums, exposure/receipt and atomic ordinary/correction settlement are implemented
privately. The existing thread breaker counts the shared conservative mailbox
amount; new private admission shares that latch and usage inspection exposes
conservative amounts/independent observations. Authenticated claim/replay
now uses the signed9 production endpoint.

Each child references its exact original command and tenant. Its identity and
recorded time are fixed. Exposure, receipt and closure timestamps must be finite
and ordered: exposure is inside the original dispatch window, while receipt or
closure can arrive after expiry. The first exposure and receipt cannot be
replaced. Receipt means the node journaled the command; it is not an input
acknowledgement or proof of provider dispatch.

Ordinary updates follow the prepared lifecycle:

| Current state | Permitted next state |
| --- | --- |
| `reserved` | `offered` or `released_unexposed` |
| `offered` | `received`, `outcome_unknown`, `answered` or `closed_no_reply` |
| `received` | `outcome_unknown`, `answered` or `closed_no_reply` |
| Any terminal state, including `outcome_unknown` | No ordinary update or retry |

An exact replay will need its stored original receipt before any state update;
a repeated state itself does not deduplicate a result. Explicit adjudication
must preserve original history through its separately authorized path. A valid
historical terminal row can be inserted during a future import; importing it is
not a new admission or an ordinary lifecycle transition.

Raw observations are separate from conservative charge. `observed_usage` may be
absent, or a closed object containing any of `calls`, `input_tokens`,
`output_tokens` and `wall_clock_seconds`. Missing/null dimensions remain unknown.
Whole nonnegative counts through the unsigned 64-bit maximum are accepted;
fractions, negative counts, strings, containers, booleans and unknown keys
**even with null values** refuse. Measured zero and over-hold observations remain
exact.

For example, with original held dimensions:

```json
{"calls":3,"input_tokens":100,"output_tokens":200,"wall_clock_seconds":10}
```

and raw observations:

```json
{"calls":0,"input_tokens":150,"output_tokens":null}
```

| Outcome | Effective dimensions |
| --- | --- |
| Known answer/no-reply | Calls 0, input 150, output 200, wall time 10 |
| Unknown outcome | Original calls 3, input 100, output 200, wall time 10 |

Known accounting replaces only measured dimensions; missing/null counts keep
their own held amount. The input overrun remains 150. Known terminal states
require the original attempt reference and exact conservative charge; a no-reply
outcome also requires a recognized reason. Unknown can retain observations but
has no settled charge and releases none of its applicable full hold.

The effective view starts from **all original commands**, left-joining child
accounting. The same pure typed-row validator guards writes and view evaluation:

| Accounting data | Effective dimensions, including after expiry |
| --- | --- |
| Missing or structurally invalid child | Original full hold |
| Reserved, offered, received or unknown | Original full hold |
| Valid known answer/no-reply | Stored, validated conservative charge |
| Valid release while never exposed | Four explicit zero dimensions |

`accounting_present` and `accounting_valid` diagnose stored data; neither is an
execution permit or original completion proof. A missing child must remain
ineligible, and delivery must not repair it by fabricating a reserved record.
The future guarded claim creates command, child accounting and local binding
atomically. Actual private release must establish never-exposed premises; a
parsed state or missing telemetry cannot establish them.

An authorized reader can inspect one original command:

```sql
SELECT state, accounting_present, accounting_valid,
       held_dimensions, observed_usage, effective_dimensions
FROM mailbox_accounting_effective
WHERE tenant_id = $1 AND command_id = $2;
```

The table is carried by its own tenant filter, after its command parent, and
included in operator SELECT/INSERT instructions. The view has its own SELECT
instruction; it is not an import table. Checked cleanup declares the new child
before commands. One selected native control uses already expired historical
command data to check holds, ordinary transitions, unknown zero observations,
known partial/zero/overrun charge, private release, structural refusals, carried
selection/order and scoped cleanup. It also checks invalid typed data through
the shared validator without disabling database guards.

Historical SQL fixtures establish no past/current issuer, lease, dispatch or
host custody. The composed control verifies twelve private custody table
families through [tenant import and exact re-export](site-authority.md#prepared-mailbox-history-during-a-tenant-transfer),
including conservative accounting and missing-history refusal. A separate
transfer case verifies populated peer broadcast receipts. This storage
control itself grants no execution authority; protected local policy, provider
execution and authenticated replay have their separate integration controls.
Current thread accounting and ordinary8 behavior are unchanged.

## Claim receipt storage

Migration `0136_mailbox_claim_receipts.sql` adds immutable tenant-owned claim
correlation records. It creates no rows, grants or claim endpoint. The client
request key uses the existing `RequestId` family (`req_…`); there is no fabricated
thread request or new identifier family.

A row records the server-derived tenant/recipient, original node and issuing
lease epoch, saved channel version, a 32-byte request fingerprint, same-tenant
audit reference and finite decision time. An Empty receipt returns its stored
UTC instant at PostgreSQL's microsecond precision, including on historical
lookup. A private empty-claim service now
defines and checks a closed intent and derived fingerprint context, described
below. A prepared first-source original-admission kernel now writes the offered
correlation through its actual creating transaction. The prepared bounded
selector below composes that kernel and passes its focused runtime check.
The complete original-offer metadata reader is implemented privately, including
represented terminal history and both admission factories' fixed replay.
The authenticated HTTP wrapper now uses the signed9 production carrier.
Storing a positive version does not activate channel9 or make a
receipt valid under the current server's mailbox9 API.

| Stored result | Binding |
| --- | --- |
| `offered` | One exact original command of that tenant, recipient, node and issuing epoch; decision time inside its original command window |
| `empty` | No command; the recorded empty result cannot later become an offer |

The request key is unique, and a physical command can belong to only one original
claim receipt. Multiple distinct empty claims can be recorded. Every update
refuses, including a fingerprint change or replacing an empty result with a
command. A future retry with the same request identity must compare the original
stored fingerprint before effects and return its original result; it must not
create another reservation or choose another input. The database uniqueness
checks store this history; they are not an implemented HTTP conflict/replay
handler.

For example, if a request recorded `empty`, later mail requires a new request
identity. Replaying that old key must keep the original empty result. If an
`offered` response is lost, the retry names the same request and original
command, rather than creating a new physical attempt.

An authorized reader can inspect the original correlation:

```sql
SELECT result, command_id, node_id, issuing_lease_epoch,
       channel_version, decided_at
FROM mailbox_claim_receipts
WHERE tenant_id = $1 AND request_id = $2;
```

These records carry tenant claim-to-original-command history. The existing
generic control API's site idempotency keys remain excluded; their purpose is
different. A carried mailbox receipt creates no excluded local binding,
accounting child, original producer or host custody. Current prepared factories
replay receipt metadata only; original BODY is projected only from its
actual creating exposure. Inspection never rediscloses that body. A later current
lease may transmit a saved original report without permission to redispatch the
old command. Receipt metadata supplies no execution owner.

The table is selected by its own tenant filter and included in operator
SELECT/INSERT instructions. Its source command, recipient and audit precede it
in the carried dependency order; no key points into excluded site state. Checked
cleanup plans name the child before those parents.

One selected native structural control checks exact stored fingerprint/original
command readback, scope/time/version/epoch/shape refusals, unique request and
command, immutable updates and stable empty data, carried selection/order and
scoped cleanup. Its opaque fingerprint is a fixture, not a qualified request
hash contract. Historical SQL data proves no past/current admission, actual
body replay or import custody. Authenticated claim/replay remains separately
owned. Report and answer storage follows below; ordinary8 behavior is unchanged.

## Report receipts and logical answer storage

Migration `0137_mailbox_report_receipts.sql` adds immutable report receipts and
logical answer bindings. It creates no rows, grants or completion endpoint.

| Table | Stored history |
| --- | --- |
| `mailbox_report_receipts` | Original event, unique physical command, original attempt/node, accepted lease epoch/version, complete canonical typed report, SHA-256, terminal acceptance snapshot and any original reply identity. |
| `mailbox_answers` | One automatic answer per tenant/input/recipient, bound to its original report, unique actual reply and publication audit/time. |

The report uses the existing `EventId`, `MailboxCommandId` and
`ProviderAttemptId` families. Its tenant-scoped accounting, logical handling and
audit keys must exist. The saved terminal outcome, original input/recipient,
node and known attempt must agree with valid original accounting. Known results
retain the same optional observations as accounting; missing/null dimensions
remain unknown. An unknown acceptance can retain later observations without
changing its original accounting or releasing its full hold. A newer accepted
lease epoch can record late original history; this positive metadata does not
authenticate a current lease or activate a carrier version.

`report_json` stores the complete typed report serialized as JSON, with no
truncation or body projection. Its UTF-8 SHA-256 must match the full stored text.
The standalone byte allowance is the gated **Prepared encoded JSON bounds**
table above. SQL checks the byte cap before JSON parsing, then closed report
shape, outcome reasons and finite optional usage. The future endpoint must
bound its own transport input, decode with the core reader and serialize the
typed value for storage. SQL shape checks do not substitute for that typed
boundary or original completion proof. Transport whitespace and alternative
escape spellings are not the canonical stored identity.

An `answered` receipt requires its actual same-tenant reply and a finite existing
input ACK. The reply's sender is the original recipient, its recipient the
original sender, its target the input, and its complete body the reported answer.
Its creation is inside the source window and no later than terminal closure;
acceptance follows closure and the ACK. Other acceptance states have no reply
fields. A partial unique index refuses a second ordinary answered receipt for
the same logical input even when event, command, attempt and reply IDs differ.

The separate answer key also covers later explicitly authorized resolution.
For example, an original `outcome_unknown` receipt stays immutable. If a later
authorized service may publish its saved answer, the answer binding references
that receipt and an exact source-derived reply. Publication must follow the
receipt, stay inside the original root window, and include an existing input ACK;
the later reply is created after acceptance and inside the source window.
The same logical primary key refuses another answer through either path.
Inserting answer history alone changes neither the original unknown receipt nor
its effective full hold, and supplies no adjudication authority or correction.

Both tables refuse every update. Future completion and adjudication services
must commit reply, quota, input ACK, the shared answer key and applicable
settlement/correction together. An answered receipt missing its answer binding
is incomplete and ineligible; it is never permission to publish again or rebuild
an execution owner. The receipt has no reverse foreign key to the answer, keeping
the import graph acyclic. Complete-transfer validation still needs to enforce
required child presence before activation.

An authorized reader can inspect acceptance and publication separately:

```sql
SELECT r.event_id, r.command_id, r.completion_status,
       a.reply_message_id, a.published_at
FROM mailbox_report_receipts r
LEFT JOIN mailbox_answers a
  ON (a.tenant_id, a.report_event_id) = (r.tenant_id, r.event_id)
WHERE r.tenant_id = $1 AND r.input_message_id = $2;
```

Both tables carry through their own tenant filters and appear in operator
SELECT/INSERT instructions. Original accounting, logical handling, messages and
audit precede receipts; receipts precede answers. Neither points into excluded
site state. Checked cleanup plans name answers before receipts and their parents.
Historical SQL fixtures qualify only structural storage. Actual guarded atomic
completion/adjudication, authenticated replay, full tenant relocation and host
custody remain later work; ordinary8, SDK and profile are unchanged.

## Immutable saved-answer correction storage

Migration `0138_mailbox_corrections.sql` adds tenant-owned correction history
for publication of a saved original answer whose acceptance remains unknown.
It is additive data storage: no backfill, default grants, adjudication endpoint
or live policy installation. Guarded admission and private atomic correction
publication are described below; authenticated dispatch now uses the separately guarded signed9 endpoint.

Each row names its correction identity, tenant, original report event, logical
input/recipient, admission audit reference, submitted reason and recording time.
The reason has the same 1,024-byte SQL bound as administrative effect storage;
the later service must also use the strict `AdministrativeReason` codec.

The scoped original report must be an unknown acceptance containing its bounded
saved answer, with valid original accounting still `outcome_unknown`. The shared
`mailbox_answers` key must already bind that same report and logical input. The
audit row must be an allowed tenant-admin decision for that tenant. Recording
time is finite and follows acceptance, publication and the audit decision.
A matching audit row is historical data; it does not prove the caller currently
holds administrative authority, establish original custody or authorize a send.

| Existing history | Correction storage result |
| --- | --- |
| Original unknown saved answer, same shared answer and matching admin audit | Record one immutable correction row. |
| Another original report event attached to this answer | Refuse, even within the same tenant. |
| Missing/foreign original report, answer or audit | Refuse through the tenant-scoped parent keys. |
| Allowed message-handling audit instead of tenant administration | Refuse; handling is not administrative admission. |
| Time before acceptance/publication/admission or an infinite time | Refuse. |
| Second correction for the same original report, or any update | Refuse; preserve the first history. |

The original receipt, report bytes/hash, accounting row and full unknown hold
remain unchanged. A correction is separate publication history, not an ordinary
transition from unknown to known and not a refund. Publication must independently
pass current administrative admission and the original role's send authority,
source/root/depth/window/refusal/manual-ACK/quota and once-answer checks. A carried
row cannot recreate those permissions or an original execution owner.

For example, an operator can inspect the relationship without decoding bodies:

```sql
SELECT c.correction_id, c.report_event_id, r.completion_status,
       a.state AS accounting_state, c.recorded_at
FROM mailbox_corrections c
JOIN mailbox_report_receipts r
  ON (r.tenant_id, r.event_id) = (c.tenant_id, c.report_event_id)
JOIN mailbox_command_accounting a
  ON (a.tenant_id, a.command_id) = (r.tenant_id, r.command_id)
WHERE c.tenant_id = $1;
```

Tenant export carries corrections under `tenant_id = $1`. Import order places
report, shared answer and audit parents first; cleanup deletes corrections before
those parents. No reverse foreign key or cascade reconstructs missing history.
An unknown published answer missing its correction/admission effect is incomplete
for later guarded use, never a reason to repair authority during import.

For example, if one tenant has a newly recorded correction and a second tenant
already has its own correction, each export carries the correction for its own
tenant. An export for a tenant with no corrections carries an empty collection.

The existing exact `mailbox_private_release` control includes a rollback-only
structural fixture for correction binding, uniqueness, immutability, timestamps,
tenant export, dependency order and preservation of unknown holds. It compares
the second tenant's export with that tenant's existing rows, including when a
previous control has recorded a correction. Deliberately removing original
binding failed before restoration. The fixture does not qualify actual administrative
admission, send/quota or publication services; full relocation and feature
verification remain deferred.

### Prepared saved-answer administrative effect

The administrative effect representation now names saved-answer adjudication
separately from node-attempt adjudication and ordinary message handling:

```json
{
  "kind": "mailbox_saved_answer_adjudicate",
  "report_event_id": "evt_00000000-0000-7000-8000-000000000041"
}
```

The target is the strict original `EventId`; a tenant ID, missing/null target,
extra field or duplicate target is refused by the core decoder. Migration
`0139_mailbox_adjudication_effect.sql` widens the existing administrative-effect
kind allowance to include this representation, preserving all prior kinds.
The effect still separately records `applied`, `no_op` or `refused`. An allowed
authorization record does not imply that an adjudication applied.

This is prepared evidence data. It creates no route, grant, principal admission,
publication, original owner or unknown-hold release. Actual guarded administrative
admission follows in its own slice; the original role's independent send/reply
checks and atomic publication remain required. A `TenantAdmin` permission does
not imply `MessageSend`, and an effect record cannot supply either permission.
The selected core codec and owned native typed-effect checks pass. Deliberately
omitting the new SQL kind failed before restoration; full feature verification
remains deferred.

### Guarded administrative admission for a saved answer

The private admission service now runs on the caller's actual guarded tenant
transaction. The transaction runner retains its complete sorted guard set and
commit/rollback. Borrowing the original transaction checks both tenant and held
mode; it cannot acquire another key or turn a shared scope into an exclusive one.
The service requires every current target, acting-role identity and retirement
scope before it reads original adjudication history.

It derives the original command/node from the tenant-scoped immutable report,
retains the original allocation/root/source/logical/accounting locks, then
rechecks the principal route and retirement. It samples checked UTC from PostgreSQL
after those waits and invokes the actual `TenantAdmin` authorization engine.
A principal value still needs to come from an authenticated caller; a copied
identifier or audit row is no credential.

| Current principal and original history | Admission result |
| --- | --- |
| Eligible administrator and validated original unknown saved answer with no logical answer | Return the actual admission record and saved-answer snapshot to the trusted caller. |
| Role with message handling but no tenant administration | Deny and retain its denial audit; no final effect is invented. |
| Retired or changed acting principal | Refuse before inventing an admission record. |
| Allowed administrator, missing or inconsistent original report | Record the actual allowance and a separate refusal effect. |
| Existing logical answer key | Refuse another adjudication publication; no overwrite or inferred repair. |
| Grant expires while original accounting is locked elsewhere | Evaluate at fresh post-wait time and deny. |

The service validates bounded canonical report bytes/hash and original terminal
scope; only an unknown acceptance retaining its original bounded answer is
eligible. Its admitted result is a snapshot, not cached publication permission,
original host ownership or a new native attempt. It changes no input ACK,
answer/correction row, unknown accounting or full hold. The caller can roll back
its audit and effects with the rest of the transaction.

The private correction controller composes final administrative admission and
send authority after its own quota/source/history waits, and commits the final
effect with reply, ACK, correction and shared answer binding. `TenantAdmin`
does not substitute for the original role's send authority or those live gates.
No route, default grant or provider execution is enabled here.

The existing exact `mailbox_private_release` control now includes real enrolled
human/root allowance, role denial, actual refusal effect, transaction scope/mode,
rollback, retirement data and an accounting wait crossing actual grant expiry.
Its extension passes the selected native case; deliberately using BEGIN time
failed before restoration. Grant-window/retirement changes are
owned test configuration, not legitimate issuer or retirement qualification;
automatic Node integration and full feature verification remain later.

## Prepared mailbox caller discovery

The server's Rust `NodeChannelState::discover_mailbox_route(node, token, epoch)`
discovers routing data from that state's own database pool. The node uses the
fencing token and epoch issued by its signed channel handshake. There is no
caller-selected Role, tenant or development-principal header, and this method
adds no HTTP endpoint or channel opcode.

Discovery requires one local execution binding whose registered node and Role
belong to the same tenant. The matching lease must be current, and that node
must have a non-revoked, unexpired registered certificate. Every imported Role
is excluded, including an import whose execution binding currently resolves
locally. The lease and credential predicates share one database clock sample.

The returned `MailboxCallerRoute` exposes `node_id()`, `tenant_id()`, `role_id()`
and sorted `coordination_scopes()`. For example, a local Role whose registered
execution node is its own `rol_…` key retains that key. A standalone `nod_…`
registration with no local Role is ineligible. A correct token for another
epoch is also ineligible; obtaining a fresh handshake does not revive the old
session.

Routing uses the existing principal coordination helper. It can create a
minimal tenant guard anchor and wait for a shared tenant guard. Discovery
therefore rereads the original node/binding, lease and usable credential after
that helper returns, within a total limit of 15 seconds. A lease that expires
during that wait is refused. `MailboxCallerError::Ineligible` covers failed
eligibility; `MailboxCallerError::Guard` preserves the original bounded-routing
or storage error, including an unconfirmed helper commit.

This is a metadata snapshot that can become stale immediately. Its scope IDs
do not prove guards are retained, and the value grants no disclosure, handling
or retirement permission. Discovery creates no handling grant or command and
returns no message body. The guarded callback runner below revalidates current
facts around callback work, including the signed9 binding after waits and under
the retained lease lock. Claim/report services now sit behind the production9
endpoint; ordinary8 remains served. Automatic worker integration and full
rollout qualification remain separate.

### Prepared guarded caller callbacks

The private `NodeChannelState::with_mailbox_caller` runner discovers the actual
session's route using its own pool, then declares the complete sorted principal
coordination set in shared mode before accessing domain state. It owns the
original transaction through commit or rollback. Request closures own their
inputs; they receive a non-cloneable context borrowing that transaction, with
the derived route and a transaction accessor for the guarded home tenant.
There is no caller-supplied pool or constructor from cached metadata.

Before invoking the callback, the context rechecks principal routing and Role
liveness under all retained scopes. It locks the exact matching node/token/epoch
lease row without evaluating time in that locking statement. A separate
snapshot then samples one advancing database clock for the current local
binding, lease and usable credential. The clock and stored lease expiry
retain PostgreSQL's UTC microsecond precision. This ordering avoids evaluating
a clock projection before a lease-row wait ends. The runner repeats validation
after a successful callback returns, before attempting commit.

For example, an internal callback may make a provisional domain update and
then wait for another domain row. If its lease or registered credential expires
during that wait, final validation refuses and the earlier update rolls back.
A callback can also request fresh `revalidate()` data after its own waits.
Claim and start checks use that instant to evaluate their current predicates.

| Callback/session outcome | Runner behavior |
| --- | --- |
| Current eligible session and successful callback | Revalidate, then attempt one commit. |
| Original callback domain or SQL failure | Preserve the original error and roll back the whole transaction. |
| Lease or credential expires during a callback wait | Refuse and roll back provisional effects. |
| Superseded session or an already retired Role | Refuse before invoking the callback. |
| Commit error or acknowledgement deadline | Preserve the uncertain outcome; never infer rollback or automatically retry. |

The entire operation, including discovery and commit, is bounded to 15 seconds;
existing guard limits cap lock and statement waits. Callbacks must not issue
transaction-control SQL, upgrade guards or do external work. Borrowing SQLx's
transaction does not mechanically inspect callback SQL. Signed claim, start,
report and thread-context operations use this runner. The native guard check
uses fixture registration rows, a real certificate-backed handshake and actual
row waits to verify callback commit and rollback when the session expires.

## Private empty-claim service

The private server service implements the zero-live-message branch of an
original claim. It invokes the actual guarded caller runner with the state's
own pool and authenticated node/token/epoch. The signed mailbox claim operation
returns the Empty metadata through the bounded selection controller. An Empty
receipt carries the request ID, authorization reference, stored decision time
and replay flag.

Its closed private intent contains only the existing request identifier:

```json
{"request_id":"req_00000000-0000-7000-8000-000000000001"}
```

This is private intent DATA. The production9 route independently authenticates
the signed9 session.
Missing, duplicate or unknown fields and another identifier family refuse.
There is no supplied Role, tenant, message, body, provider or capacity selector.
The server hashes a fixed-order context with a domain prefix, format 1,
prepared version 9, the request key and actual derived tenant, recipient Role,
node and lease epoch. It stores the 32-byte SHA-256 digest, never the bearer
token. Mutable lease expiry is excluded, so renewing the same session does not
change the intent; a new epoch conflicts with the original context.

The complete caller guards and matching lease remain retained while a global
transaction advisory key serializes that request identity. Hash collisions can
only make unrelated requests wait. Immediately after the key wait, the service
revalidates the actual caller before looking up original history. After those
history checks it revalidates again and evaluates current `message_handle`
permission at that fresh database time. An old empty receipt
and its old audit never supply today's permission. Every successful invocation
records its current Handle admission; exact replay keeps the original empty
receipt's identifier, audit reference and decision time unchanged.
The first receipt and its allowed audit use the same PostgreSQL clock value,
already at database microsecond precision before it is bound or returned.

The original audit must still exist and match the actual recipient actor,
tenant target, allowed Handle action, ordinary boundary-checked provenance,
source references and original decision time. A conflicting fingerprint or
caller context refuses before effects. A minimal global request-key existence
probe can refuse a collision but never decodes another tenant's result. Missing
original evidence refuses without repairing it.

| Situation | Private result and effects |
| --- | --- |
| Current Handle permission; no live, unacknowledged message for the recipient | Save one immutable `empty` receipt with the actual allowed audit. |
| Exact eligible replay, including after new mail arrives | Return that original empty result; create no replacement receipt or reservation. |
| Current Handle permission is absent or expires during the key wait | Commit the actual denial audit; create no claim receipt. |
| A new request finds live, unacknowledged mail | Typed `NonEmpty` error; roll back even its provisional permission audit. The separate first-source kernel is described below; this empty-only API still refuses populated work. |
| Existing offered history | Typed pending-reader error; return no body or new owner. |
| Request/context collision or incomplete original evidence | Refuse; create no replacement and repair no history. |
| Receipt-insert SQL failure | Preserve the original storage error and roll back the whole claim composition. |

For example, request A records empty. A message then arrives. Replaying A still
returns its original empty receipt; request B sees populated work and currently
returns the typed pending-admission error. Neither operation acknowledges the
message. The full nonempty claim will later select and reserve it on the same
guarded transaction; it must not turn B into a false empty result.

Focused native controls use actual certificate-backed signed sessions, explicit
fixture Handle configuration, real request-key contention and whole-transaction
storage faults. The fixture grant is not legitimate issuer or new-enrollment
qualification. The signed handshake authenticates the session at the current
channel version; the private call's prepared-9 data context does not establish
a channel-9 network exchange. Original admission, non-owning offered replay,
lease-bound body exposure and the activated carrier remain separately owned.

## Potential source metadata before admission

A private discovery service borrows the actual guarded mailbox caller and
captures potential inputs for its own derived recipient Role. It takes no
pool, tenant, Role or node selector. Current `message_handle` permission is
required before the source read. After that query returns, it revalidates the
caller and evaluates Handle permission again at a fresh database time. A grant
that expires while the query waits yields a denial with no metadata returned.

The result contains exact opaque message references, sender Role, kind, source
times, optional reply reference and known root/depth hints. It reads no body
column and returns no body hash as permission. It excludes human sources,
invitation notices, acknowledged or expired inputs, already admitted inputs,
retired senders, recipient refusals and stopped lineage. Supported ordinary
role-origin kinds are question, bug report, feature request, reply and other.
Reference limits are those of the prepared input shape; ordinary mailbox data
outside that shape remains ordinary mail.

Sources retain `(created_at, message_id)` order. A page contains at most 64
sources; a 65th row sets `has_more` and supplies a server-only cursor for the
next page. The private cursor is bound to the same tenant and recipient and
preserves the exact stored reference. It is no client claim field or authority.
A truncated page never proves that the full queue is empty. Even a complete
page is a potential-source snapshot, not a durable empty-claim decision or
proof of finite headroom.

For example:

| Stored input | Discovery result |
| --- | --- |
| Live unacknowledged role-origin question for this Role | Potential source metadata. |
| Another Role's message in the same tenant | Excluded. |
| An old original input already admitted, even if released without exposure | Excluded; ordinary discovery cannot restart it. |
| A reply with existing valid lineage | Potential source with root/depth hints; the original admission must still rederive them after its waits. |
| More than 64 potential sources | First page plus an explicit continuation; no implicit empty result. |
| Handle permission ends during the source query | Fresh denial, no page. |

Within the actual caller, `revalidate_window()` returns the same fresh SQL
evaluation time and the matching locked lease's expiry as restrictive data.
The old `revalidate()` time interface is preserved. Discovery records its read
and final check times and that actual expiry. A lease-window snapshot can stale
immediately; it neither renews the session nor extends an original command.

Discovery takes no allocation, root, source, handling or spend row locks. The
caller retains its tenant guards and lease row. The original factory must
finish discovery before lower domain locks, declare its required scopes and
recheck source, ancestry, policy, finite resources and authority after waits.
It cannot acquire a new root after retaining lower locks or treat a copied page
as an owner. The single-source kernel below obeys this order; the prepared
bounded selector uses confirmed no-offer transactions before another root.

Focused controls use real signed sessions, current H and finite-policy fixture
setup, exact source filtering/order/root hints, bounded pages, actual lease
expiry and a real source-table wait crossing H expiry. The setup's one released
private command and explicit ACK stay unchanged by discovery. The service adds
no claim receipt, hold, ACK, producer or activated endpoint. The
ordinary8 vocabulary and the separate automatic worker integration limits remain unchanged.

## Prepared first-source original admission

A private first-source kernel composes the actual authenticated caller, current
Handle permission, finite reservation and original exposure. Its request remains
exactly one `RequestId`; the server selects the first potential source captured
for the caller's derived Role. Tenant, input, node, epoch, budget and dispatch
window are not client selectors. The actual matching lease expiry only restricts
the new command window.

The kernel shares the empty service's original request-key, session and history
checks. A matched old empty receipt retains its original result after today's
Handle check. An original offer with complete local history returns the same
receipt through the guarded replay reader. It creates no second owner or
reservation.

For a fresh request, discovery finishes before lower locks. The one selected
input enters the existing allocation, root, source/handling and spend order.
That service rechecks source/ancestry, Handle permission, policy, finite headroom
and windows after its actual waits. Only a new successful reservation yields the
live private object. Only its actual exposure mutation yields the retained
`OriginalExposure`; stored metadata or receipt data cannot recreate either.

Through that event's creating transaction, the kernel writes the original local
binding and immutable once-offered receipt before invoking one scoped callback.
Both preserve the actual node, lease epoch and SQL exposure instant. The receipt
returns the same stored UTC instant at PostgreSQL's microsecond precision.
Its authorization reference cites the reservation's actual final Handle audit.
Callback results return only after the outer runner revalidates the original
caller and confirms commit. The callback
performs internal same-transaction work and cannot retain a transaction-borrowed
owner as its return value. Body delivery still needs its separately guarded
composition; the current control returns metadata only.

This is one component of the full claim service. A refused first candidate does
not lead to another root while lower locks are held. Its `NotAdmitted` result is
internal data: it saves neither an empty receipt nor a completed once claim
result. `later_potential` only reports captured later potential sources; it is
not current eligibility or permission. The separate bounded selector below
composes repeated attempts. This helper is not mounted as the
final claim endpoint.

| Situation | Internal result |
| --- | --- |
| First potential input passes actual finite admission | One original exposure, local binding and once offer; one callback on the creating transaction. |
| Manual ACK wins the source-row wait | No original callback or new command; no scan into the next root. |
| First source is refused and later potential sources were captured | Explicit refusal and a later-potential hint; no false empty result. |
| No potential source is captured | Internal `NoPotentialSource`; no terminal claim result is saved. |
| An earlier request already offered a command | Replay the original receipt if its local history is complete. Deny incomplete history without repairing the binding. |
| Callback or receipt-insert storage failure | Roll back the provisional root/lineage/handling, command/accounting, binding and once receipt together. |
| Original exposure window closes or insertion collides | Abort the whole composition; no fabricated offer. |

The focused control passes with a real signed session, public messages and finite
policy, with explicit Handle fixtures. It checks creating-transaction identity,
uncommitted visibility, actual binding/receipt/audit stamps, callback and SQL-fault
rollback, and manual ACK, Handle expiry and lease expiry across real source waits.
It compares the callback's exposure time with the stored local binding and
once-offered receipt, and compares the command's issuance with its Handle audit.
The same control rejects a binding-insert-only mutation, then passes after exact
restoration. The directly affected empty-claim control also passes. Evidence and
limits are owned by `PEER-COLLAB.4.4.4.2.2.2.2.1`. These focused checks do not
qualify a new issuer, provider execution, body delivery, complete selection or
channel9. The separate guarded9/8 endpoint provides current admission.

## Prepared bounded original selection

The private controller selects at most64 probes for one request. It retains one
15-second deadline across discovery, tenant/session/domain waits and commits;
starting a later probe does not renew that deadline. Requests still contain
exactly `request_id`, with no client source, cursor, Role, node or budget selector.

Each probe checks original request/session/history, opens the caller's own
guarded position, captures current potential sources and records progress before
lower domain locks. The position keeps the source's stored UTC microseconds and
its message reference. When two sources have the same timestamp, the reference
orders them across a page boundary. Each probe attempts the first captured source
in its transaction. Only a confirmed successful no-offer commit permits another
root.
The actual unused `FnOnce` callback moves into that next probe; it is neither
cloned nor reconstructed from metadata. A paid original invokes it once through
the original creating transaction after binding and once-offer insertion.

For example, if64 earlier roots are expired, a request can return
`NotAdmitted { scanned: 64 }` with progress through that prefix and no paid
attempt, callback or Empty receipt. A later request resumes after the stored
position and can reach an admissible source. This is internal continuation data,
not a completed once claim. Reusing an original offered key now returns its
verified original receipt through the shared reader before any cursor operation.

At the end after a stored cursor, a separate confirmed metadata-only probe wraps
to the beginning. The wrap consumes one of the64 probes. A structural refusal
gets a final fresh caller/Handle check before cursor commit; denial restores
that probe's starting position. Earlier confirmed progress remains ordering data.
Storage/caller failures and unconfirmed commits stop without trying another
input. A failing paid candidate rolls back its cursor, reservation, command,
binding and once receipt together.

No potential metadata is not an empty proof. At the beginning, the controller
restores the position and reuses the actual empty-only service's raw live-mail
check. Unsupported person-originated mail, refused sources and already-handled
live messages still produce typed `NonEmpty`, with no saved Empty. A genuinely
raw-empty mailbox can save one immutable Empty receipt; later mail does not
change exact replay of that original result.

The focused signed-session control passes under
`PEER-COLLAB.4.4.4.2.2.2.2.2.2`. It observes64 refused roots with persisted
progress and no Empty/callback, followed by a later original with the actual
unused callback. During that callback the prior refused root is independently
lockable and the prior cursor is already committed. Original transaction,
binding and once stamps agree. Wrap/bound/raw-empty/replay/unsupported-source,
receipt SQL-fault stop/rollback and unchanged-deadline controls pass. A mutation
that discards cursor progress fails at the persisted-position check; exact
restoration passes without warnings. Existing first/empty/scan controls pass
sequentially on one supervised database. The test uses explicit finite H and expired-root
metadata fixtures; those are not legitimate issuer or root-creation proof.
This selection control adds no body delivery, provider dispatch or mounted
endpoint; complete original replay is described below. The supported carrier
is9/8; this internal helper grants no admission by itself.

## Prepared original-offer metadata reader

A private reader reconciles original offered, received and represented terminal
claim history. Its request is still exactly `request_id`; it derives tenant,
Role, node and epoch from the actual signed session. It shares the existing
request-key/session/fingerprint comparison and strict original H-audit validator.
The reader evaluates today's Handle permission before and after actual history
reads. An old audit or valid-row flag never supplies today's permission.

The original command validator is shared private DATA code. It accepts the
immutable issuing epoch and original audit/exposure correlation, checks source,
root, captured policies, local binding and represented terminal children, and
reports completeness. The claim reader still compares its current request
context first and evaluates current Handle permission after the complete read.
This prepares command-scoped receipt composition; the validator itself changes
no accounting and grants no transport, BODY or execution permission.

For an offered result it checks the scoped immutable command, source digest,
logical admission, lineage/root and captured policies, original accounting and
exposure, and the site's actual node/local binding. The original receipt,
accounting exposure and binding times must agree; its original allowed Role
audit must match command issuance. The source text stays in SQL and is not
returned. Missing accounting, changed source bytes or an absent local binding
refuse without repair. Imported command/node/epoch metadata cannot recreate the
excluded local binding, even if a newly signed destination happens to reuse
those identifiers.

For example, reading claim A returns only A's original command identifier,
authorization reference and decision time. It does not reserve again, advance
a cursor, acknowledge the message, disclose a body or create an execution owner.
The original timestamps grant no new dispatch window. Actual current body
delivery still needs its separately guarded composition.

The reader accepts `offered` and `received` accounting with complete original
evidence. It now also validates represented terminal history, described below.
Exact original Empty uses the existing audit validation; a genuinely fresh key
returns internal `Missing` without saving a claim result.

The focused signed-session control passes under `PEER-COLLAB.4.4.4.2.3.1`,
including a real history-read wait crossing Handle expiry and actual tenant
transfer with a coincident freshly signed destination node and epoch. A mutation
of the binding predicate fails that imported-caller boundary; exact restoration
passes without warnings. The directly affected existing empty-claim control
passes too. Received and terminal accounting setup are explicit
storage fixtures, not body-delivery or host-completion proof. The terminal
extension passes its focused control in child2. Both prepared admission
factories now call that complete reader, as described below. This helper grants
no admission; the separate production endpoint requires signed9.

### Represented terminal history

The terminal extension uses a private read-only snapshot with no execution or
mutation methods. Existing report replay and the original-offer reader call the
same canonical-report, fingerprint and original-correlation predicate. Existing
answered and correction replay share their actual required-row and SQL checks
with this reader. It calls no mutating acceptance or publication facade.

It retains the actual accounting row in shared mode, reads its fields separately
after the wait, then retains the original report and its required children.
Canonical bounded typed JSON, SHA-256, command/input/recipient/node, accounting
state, attempt and acceptance/closure times must agree. The actual caller and
today's Handle permission are checked again after all terminal-child waits,
including on an incomplete-history result.

| Original terminal history | Required evidence |
| --- | --- |
| Known no reply | Original canonical report and matching accounting; no represented answer or correction. |
| Answered | Matching logical answer, actual reply bytes/participants/reply target, input ACK, and original finite source/root publication windows. |
| Unknown without represented publication | Matching original canonical unknown acceptance; full holds remain. |
| Unknown with an answer or correction represented | Both children plus exact original reply/ACK, lineage, allowed administrative and Send audits, and the matching typed `Applied` effect. |

Missing report, answer or represented correction effect, mismatched reply bytes,
or noncanonical original report data refuses without repair. An unknown original
without publication children does not claim to have published an answer. A later
correction preserves that original unknown acceptance and its full hold.

Successful reconciliation still returns only the original four-field offer
receipt. For example, expiry of the original command window changes neither its
saved request/command identifiers nor its original decision time. Returning that
data cannot extend the window or disclose a body. Reads add current Handle
audits and change no original paid/claim/binding/cursor/report/answer/correction,
sender-quota or administrative-effect records.

The focused terminal control passes under `PEER-COLLAB.4.4.4.2.3.2`, including
complete/missing/canonical/drift cases, expired original-window metadata and old
producer replay. A real answer-row wait crosses Handle expiry; a mutation using
the original issuance time incorrectly returns an offer and fails. Exact
restoration passes without warnings, as does the prior reader/import control.
The test uses a real signed original writer and explicit synthetic report data through
existing private producers, not original host completion or a legitimate issuer.
Full feature verification and carrier activation remain separate.

### Original replay in both admission factories

The prepared single-candidate and bounded-selector services call the same
complete original-history reader before capturing fresh mail or opening a scan
position. Both return `OfferedReplay(original_receipt)` for a complete original
offer. This result contains the original request and command identifiers,
authorization reference and decision time. The shared history reader compares
the recorded issuance, exposure and original audit times at their stored UTC
precision. The replay receipt contains no execution callback result or live
exposure object.

For example, request A originally offered command C. New mail B arrives, and
the recipient's scan position advances during a different request. Retrying A
through either factory still returns C's original receipt; it never selects B,
moves the cursor, reserves another attempt or invokes the original callback.
The same rule applies after C has a complete terminal report. An original Empty
remains Empty even when new mail arrives. A fresh key follows ordinary admission.

Both factories retain the reader's actual current-caller and Handle gates,
including after terminal-history waits. An old allowed audit supplies no current
permission. Missing required history refuses without falling through to fresh
mail or repairing a local binding. Imported history cannot recreate that binding
even with a freshly signed coincident node and epoch. Another Role or lease epoch
conflicts with the original request context; an obsolete actual lease is refused.

The narrow empty-only API still refuses an offered key with `Offered`; callers
needing original offer metadata use the complete reader or admission factories.
Request intent stays exactly `request_id`. BODY delivery, host-owned execution,
channel9 activation and full feature verification remain separately owned.

The focused signed-session control passes under `PEER-COLLAB.4.4.4.2.3.3`:
both original factories, exact active/terminal/Empty replay with new mail,
unchanged original rows/cursor/holds, only original callbacks, actual transfer
without local binding, and Handle expiry during each factory's accounting wait.
Missing children, another Role or epoch, and an obsolete lease refuse. The
directly affected first-admission and bounded-selection controls also pass.
Their successful replay retains fresh Handle audits; paid state stays unchanged.

## Prepared original command delivery

A private bounded-admission facade projects the complete command only from the
live original exposure on its creating transaction. The projection consumes
that event, checks the actual source digest and matching exposure/local binding,
filters body size in SQL before fetching its text, and builds the strict
`MailboxCommandData` shape. Saved command or offer metadata
has no constructor for this event. Original replay returns receipt data without
entering the projection callback or selecting new mail.

The command preserves exact UTF-8 body and opaque message references, original
participants/kind/reply target and source dates, command/reservation/audit and
issuing epoch, captured recipient policy version, and inherited root/depth.
The input and founding root dates preserve the UTC microseconds stored in
PostgreSQL. The signed delivery control compares the returned input and
reservation dates with the stored rows. It also checks that the original
offer's time matches the stored local binding.
Its per-attempt ceiling comes from the recipient policy captured for this
attempt. Aggregate resources, maximum reply depth, root concurrency and root
window come from the immutable founding root. For example, a later recipient
policy can change an attempt from one call to two; an existing root's five-call
aggregate ceiling and depth three do not become that new policy's larger caps.

After the server callback completes, the original admission kernel checks the
actual caller and today's Handle permission again, then checks the original
finite command window. A callback wait cannot carry earlier permission across
expiry. Failure aborts the whole provisional original admission, including its
cursor, command, binding and once receipt; no body or rolled-back audit reference
is returned. The callback may perform same-transaction server work only. An
unknown commit is still an error, never permission to retry another input.

Successful original delivery remains conservative offered accounting. It does
not record transport receipt, acknowledge the input, prove provider execution
or create a host execution owner. The prepared transport-receipt wrapper is
separately owned by `PEER-COLLAB.4.4.4.3.2`. Actual protected local opt-in,
host-owned producer and rollout remain separate. Ordinary8 credentials cannot
enter the mounted mailbox9 endpoint.

The focused signed-session delivery control passes under
`PEER-COLLAB.4.4.4.3.1`: exact full64KiB CRLF/UTF-8 body and strict command
roundtrip, inherited root caps under a changed recipient policy, no ACK or
transport receipt, receipt-only replay before new mail, and actual callback SQL
waits crossing Handle and original-window expiry with whole-admission rollback.
It also checks the existing database rejection of an oversized source. This
uses explicit finite H/policy fixtures, with no provider or host execution.

## Prepared current-caller transport receipt

A private prepared service now composes the fixed original receipt primitive
with the actual guarded node caller. Intent selects only the command identifier.
The service derives tenant, recipient Role and node from the current signed
session, checks the original command belongs to that scope, and acquires its
accounting lock before reading lower claim/report/answer history.

It validates the original claim's saved request identifier, channel version and
fingerprint using the immutable issuing epoch. The shared original-history
reader checks source/root/captured policies, the original allowed issuance audit,
site-local binding, accounting and all represented terminal children. The current
session may have a newer epoch; it does not replace the original local binding.
A freshly signed node on an imported site cannot reconstruct that excluded row.

After accounting and history waits, the service revalidates the actual caller.
The guarded runner checks again before committing. Missing history or a caller
that expires during a wait aborts the entire transaction, including a provisional
first receipt timestamp. A storage failure also rolls back the unit. Unconfirmed
commit outcomes retain the runner's existing uncertainty semantics.

| Example | Result |
| --- | --- |
| Current original session records a first receipt | Store and return the first exposure/receipt timestamps. |
| Same node replaces its lease and resends the original command ID | Return the same stored receipt; retain the original issuing epoch and local binding. |
| Original command window has expired | A first transport receipt can still be recorded; its full applicable hold remains counted. |
| Complete terminal history already has a first receipt | Return its fixed metadata without reopening the command. |
| Terminal history has no first receipt | Refuse without inventing a journal event. |
| Missing original claim, binding or represented report | Refuse without repairing history or retaining a provisional timestamp. |

The service returns the stored UTC exposure and receipt times at microsecond
precision. Repeated receipts carry those same instants.

The service returns receipt metadata only. It acknowledges no input, publishes
no answer, creates no execution owner and changes no budget charge or hold.
Transport bookkeeping performs no new MessageHandle action; the original
allowed issuance audit remains required, and current node identity/lease/Role
eligibility is still enforced. A late receipt cannot extend the original
execution window or prove node journaling, host dispatch or completion.

The service is mounted through the signed9 guarded production endpoint.
Automatic Node controller integration, node journal,
original host custody and the supported-version rollout are separately owned.
The focused signed-session control passes under `PEER-COLLAB.4.4.4.3.2.2`,
including an unchanged-row accounting wait crossing lease expiry, a waiter reading
its winner's exact receipt, imported or missing history, and late receipt after
command-window expiry and Handle revocation. The late-receipt case checks that
the returned `received_at` follows the stored command deadline and that the
hold is preserved. Full feature verification remains deferred until
implementation is complete.

## Prepared current-caller reports

A private service accepts an original durable event identifier and a typed
report through the actual guarded node caller. Tenant, Role, node and
current lease come from that caller. The stored original command still supplies
its input, reservation, original allowed audit and immutable site binding.
No report field selects an accounting scope or creates an execution owner.

The service first retains the existing terminal lock order: recipient allocation,
conversation root, source, logical handling, then accounting. It then reads the
original claim checksum and complete command/history through the same private
reader used by transport receipts. A replacement current lease may carry the
original command and event; its original issuing epoch and local binding stay
unchanged. Imported history cannot recreate that site-local row.

Known failure or nonpublishable output uses the existing once accounting and
immutable report receipt. Unknown remains conservative even when every reported
usage count is zero. Existing complete receipts replay their original acceptance
metadata; a changed event, report content or attempt refuses. No input is ACKed,
no reply is published and no unknown hold is credited by this service.

The caller is checked after original-history waits and again after terminal
bookkeeping and represented-history reads. A caller that expires while waiting
cannot commit a terminal receipt or credit. A unique event collision requires
whole rollback; storage errors and missing history also abort the unit. The
transaction runner retains commit uncertainty, so a lost acknowledgement still
requires reconciliation of the same durable event and report.

Ordinary Answer composition uses the same original command and current-caller
boundary, as described below. Explicit saved-answer administrative correction
remains separate. These services now sit behind the signed9 production endpoint; no
node journal, host completion proof or provider execution is enabled. The focused
non-answer control passes under `PEER-COLLAB.4.4.4.4.1.1`; broad feature
verification remains deferred.

### Ordinary Answer composition through the current caller

The wrapper lends the actual caller-owned guarded transaction to the existing
ordinary completion controller and derives its Role principal from the caller.
The borrowed context retains the complete guard set and has no acquisition,
commit or guard-upgrade API. A copied command or principal identifier cannot
construct that context.

The controller checks complete historical replay first. New publication uses
current MessageHandle and MessageSend permissions and the original source,
recipient policy, immutable root, refusal, manual ACK and shared answer key.
It derives the reply recipient and reply target from the original input. Model
text supplies only the bounded answer body. The ordinary send primitive retains
its quota lock and evaluates the final permission and source gates with fresh
database time after waits.

Reply, sender quota use, original input ACK, terminal accounting, immutable
report receipt and logical answer binding belong to one transaction. The reply
keeps the whole accepted body, including a valid full-size UTF-8 answer. A
required-child or storage failure aborts the whole unit. Final original-history
and actual-caller checks still follow the controller; expiry of the current
session during a quota wait rolls back every provisional effect.

| Original report and current state | Result |
| --- | --- |
| New bounded Answer, current Handle/Send and original publication gates hold | One reply, quota event, input ACK, accounting closure, receipt and answer binding. |
| Complete exact report replay through a newer current lease | Original receipt, without another reply or quota use. |
| Manual input ACK already won | Named `input_acknowledged` no-reply outcome; preserve that first ACK. |
| Current publication authority is denied | Named `authority_revoked` no-reply outcome and once accounting. |
| Original root expired or recipient policy changed | Named `policy_changed` no-reply outcome; no fabricated reply or ACK. |
| Source bytes drift or represented answer history is missing | Incomplete history; no ordinary repair or new publication. |
| Current node lease expires during a quota wait | Whole transaction rolls back, including provisional reply and ACK. |

A no-reply result still records the original known accounting once. Unknown
outcomes keep their conservative holds. None of these paths authorizes another
provider execution. The report remains an authenticated node assertion; actual
original host completion and measured usage are separately established by the
node/host producer integration. The focused ordinary-Answer control passes under
`PEER-COLLAB.4.4.4.4.1.2`, including a full-size UTF-8 body, newer-lease replay,
manual ACK, authority/root no-reply, missing child/source drift and complete
rollback after an actual quota wait crosses lease expiry. The directly affected
non-answer control also passes. Automatic runtime and full feature qualification
remain separate.

## Prepared handling inspection by command

The signed channel 9 `inspect_command` operation returns historical metadata
for the actual node/Role's original command. It uses the reader's current Handle
permission and actual caller checks before and after history/accounting waits.
A missing or foreign target has the same not-found result; an own scoped
original with missing required history returns explicit incomplete data.

The reader retains the accounting row in shared mode, uses the common complete
original claim/site/history validator, then projects explicit metadata. It
returns no source text, archived answer, reply body, token or execution owner.
The complete-history validator may inspect bounded stored report data internally;
that data never enters the outward snapshot.

| Metadata group | Meaning |
| --- | --- |
| Command, claim, input and reservation IDs; issuing epoch and dates | Original correlations and fixed dispatch window, including under a newer current lease. |
| Held dimensions | The immutable original reservation amount; this field is not remaining headroom or a new spend allowance. |
| Handling state and exposure/receipt/closure/attempt metadata | Recorded original handling, separate from proof of actual dispatch or host completion. |
| Reported usage and charged dimensions | Independent stored observations and known charge; missing remains null, with no invented zero. |
| Report and correction receipts | Original event/epoch/version/times and reply identifiers, without body redisclosure. |
| Input acknowledgement time | Message delivery bookkeeping, separate from the handling state and budget. |

The inspection returns the original stored timestamps as UTC `date-time`
strings at PostgreSQL's microsecond precision. Receipt, closure and input
acknowledgement fields are required and carry `null` when their corresponding
history is absent.

For example, a known no-reply snapshot may show an original one-call hold,
reported zero and charged zero. An unknown snapshot retains its original hold
with no known charge. If an explicit correction published its saved answer,
handling still says unknown and the separate correction receipt identifies that
publication. A manual input ACK can likewise coexist with an offered command;
inspection changes neither one.

Original expiry does not erase valid metadata or renew its window. A replacement
current lease returns the same original issuing epoch and receipt instants.
Missing accounting, local binding or represented terminal history cannot be
reconstructed by this read. An imported coincident node/epoch therefore cannot
turn portable history into original site custody.

A Handle grant that expires while the reader waits yields a fresh denial before
any metadata is returned. An obsolete actual session is ineligible. Successful
reads retain current Handle audits, but change no claim/cursor/command/ledger,
input ACK or publication. Metadata grants no retry, cancellation, dispatch or
new execution owner. Claim-key lookup is described below.
The focused checks cover the signed reader, its guard waits and the original
metadata. The command inspection test compares both issuance and expiry with
the stored command row, and checks that expired originals remain readable
under current authority. Host qualification has separate evidence. See
`PEER-COLLAB.4.4.4.5.1`.

## Prepared historical inspection by claim key

A separate signed channel 9 `inspect_claim` selector accepts the strict original
`request_id`. The actual current caller supplies tenant, node and Role. Unlike
claim or admission replay, this historical read can run under a newer current
lease. It preserves the original issuing epoch; it creates no new claim result.
Both current caller and current Handle are checked before and after waits.

| Original history | Inspection result |
| --- | --- |
| Valid original Empty | Original request, issuing epoch/version, allowed audit reference and stored UTC decision time. |
| Valid original offer | The same body-free command snapshot as command inspection, after complete original site/history checks. |
| Missing or another node/Role's key | The same not-found result. |
| Own corrupt checksum/audit or missing required command history | Explicit incomplete data; no repair. |

For example, claim A may have recorded Empty at epoch 4. New mail arrives and a
replacement session starts at epoch 5. Inspection of A still says only that A's
original decision was Empty at epoch 4. It says nothing about current mailbox
emptiness and does not inspect or acknowledge the new mail. An old offered key
similarly returns its original command metadata, never its body or an execution
owner. An imported original offer without the excluded site-local binding stays
incomplete even under a coincident signed node and epoch.

The Empty branch retains only its original receipt, checks the checksum using
its stored epoch and uses the existing strict original authorization validator.
The offered branch uses command inspection's accounting-before-claim lock order.
Neither branch advances a cursor, reserves again, ACKs, publishes or changes a
hold. Successful reads record only current Handle audits. A real receipt-row
wait crossing Handle expiry returns a fresh denial; actual lease expiry rolls
back the provisional read audits.

Sending the original key through an actual claim/factory under a different
issuing epoch still conflicts before the original exposure callback. Use
`inspect_claim` to read historical data and a fresh claim key for a new claim.
Both inspection operations use `POST /v1/nodes/mailbox` under the current
signed channel 9 session. Focused evidence belongs to
`PEER-COLLAB.4.4.4.5.2`.

## Prepared durable scan position

The bounded selector uses a private per-recipient progress store.
`mailbox_scan_positions` contains the caller's tenant and Role,
a nullable paired source timestamp and opaque message reference, and a diagnostic
Handle audit reference. For example, a stored `(created_at, message_id)` means
"resume source discovery after this ordering position". A missing or null
position means "start at the beginning". It says nothing about the source's
current eligibility and is not an empty result or a completed claim.

The store derives its scope from the actual authenticated caller. Its private
loan retains that caller and its transaction, checks current Handle permission
before reading, then checks again after the actual position-row wait. A move
uses the captured source's SQL timestamp/reference and checks current permission
around the write. A cursor from another recipient refuses. The old audit trace,
including an imported trace, cannot authorize a move or a paid admission.

Position locking and advancement precede allocation, root, source, handling and
spend locks. If a later logical refusal should preserve the starting position,
the loan restores the original values through its already-held row, or deletes
the row it actually seeded. Storage and caller errors roll back the whole
transaction. Releasing the Rust loan does not release database locks; the
original guarded runner still owns commit or rollback.

The metadata travels with the tenant and is included in checked fixture cleanup
and the operator's documented export/import grants. It contains no node,
credential, lease epoch, body, provider, budget, hold or execution owner. Import
cannot turn it into local custody. Missing scan progress can start discovery
again; missing paid history still cannot be repaired this way.

The metadata also participates in the passing twelve-family
[composed tenant-transfer control](site-authority.md#prepared-mailbox-history-during-a-tenant-transfer),
with exact re-export and no imported execution owner.

The focused signed-session store control passes under
`PEER-COLLAB.4.4.4.2.2.2.2.2.1`: actual transaction identity and uncommitted
visibility, exact cursor readback, wrong-scope refusal, restore/rollback, schema
constraints, and public tenant transfer/owned cleanup without an execution owner.
It compares `cursor_created_at` and `cursor_message_id` with the original
message row, including the stored microsecond precision.
It observes a real position-row wait across Handle expiry while the caller and
parent remain live. A return-only mutation that exposes the old cursor after
denial fails the independent read test; exact restoration passes. The directly
affected transfer-ledger and deployment-grant controls pass too. The bounded
controller above composes confirmed probes, callback retention, wrap/truncation
and the shared request deadline and passes its focused check. This store adds no client
cursor field or endpoint. The production9/8 carrier independently requires the
actual signed9 caller; this helper grants no admission.

## Private finite reservation service

The internal server service can reserve one complete current-policy attempt for
an existing tenant/input/recipient logical handling. It borrows its caller's
PostgreSQL transaction and takes the actual shared tenant authority guard, then
locks the recipient allocation, original root, source message and logical
handling, then the shared tenant spend breaker, in that order. Once it holds
the breaker lock, the service samples checked UTC from PostgreSQL for its
authorization and time-sensitive source and policy checks. It checks source
ancestry, acknowledgement, refusal,
retirement, policy/root windows and fresh explicit `message_handle` authority
after the reservation waits. An otherwise eligible complete next envelope must
also fit the shared thread/mailbox spend projection. It creates the immutable
original command and reserved accounting together; only the caller commits.

The private reservation, transport-receipt and settlement inputs preserve the
execution key returned by `role_execution`. A same-tenant local Role normally
executes under its own `rol_…` key; existing standalone-node history retains its
`nod_…` key. A private closed key representation validates either existing family
and keeps that family when stored or compared. It creates no replacement node
and does not widen the public `NodeId` family, which still accepts only `nod_…`.

| Existing execution binding | Key retained by the private services |
| --- | --- |
| Local Role `rol_…` resolves to its registered `rol_…` node | The same `rol_…` key. |
| Original standalone `nod_…` command history | The same `nod_…` key. |

Recognizing a key supplies no registration, credential, current lease, retirement
or original-host proof. Those remain actual caller checks. The focused data
control uses an enrolled local Role and a matching registered-node fixture,
reads the real execution view, and exercises original reservation/readback,
receipt and settlement. Its explicit local-binding SQL is a rollback-only schema
fixture; it does not qualify the future guarded claim writer or authenticated
handling endpoint. Public command payloads gain no node selector.

Recipient totals include commands from every root and policy version. Root
totals include all recipients belonging to the same original root. The service
uses checked sums in all four resource dimensions and checks both concurrency
ceilings. Missing/invalid accounting, open work and unknown outcomes retain the
full original hold and active slot after command expiry. Valid never-exposed
release contributes four zeros. Known charge receives credit only with its
matching terminal receipt and, for an answer, the shared logical answer binding;
incomplete valid known history counts at least the original hold in every
dimension, preserves any larger known charge, and retains the slot.

For example, when each original held dimension is one and the terminal receipt
is missing:

| Dimension | Original hold | Validated known charge | Counted while incomplete |
| --- | --- | --- | --- |
| Calls | 1 | 0 | 1 |
| Input tokens | 1 | 11 | 11 |
| Output tokens | 1 | 0 | 1 |
| Wall-clock seconds | 1 | 0 | 1 |

The active slot also remains occupied. Missing terminal children cannot refund
the zero dimensions or erase the input overrun. Unknown outcomes continue to
retain their original full hold; their separately recorded observations do not
turn them into known settlement.

For example, suppose version 1 permits one call per attempt and a root permits
one call total. Reserving one input consumes that root's entire call headroom.
A concurrent inherited reply waits on the retained locks, then refuses after
the first transaction commits. A later policy version cannot enlarge that
original root or erase the recipient's first hold. An unknown outcome reporting
zero calls still holds the full call; its expiry does not restore headroom.

All results remain provisional. An existing command result is scoped historical
data; authenticated replay must independently match the original binding and
live gates. A different command for the same handling refuses. A collision
requires caller rollback before readback; storage failure aborts the composition.
Reservation returns no body, execution owner, current node/lease proof or
provider permission. Caller-supplied original node/epoch are binding data, and
the supplied deadline can only shorten the actual source, root, policy and
selected authority windows. The service compares these UTC instants against
the database clock sampled after the locks. PostgreSQL stores the reservation
deadline at microsecond precision. Both first and existing reservation results
return the stored UTC issuance and expiry. A tenant history transfer preserves
those dates on import.
No public route or default grant enables this service.

The exact private native control is registered in the owned PostgreSQL bank as
`mailbox_reservations`; its wrapper requires the selected case, completion
witness and one-passed summary, and retains Cargo's native status separately.
Run that selected control through its disposable-cluster owner:

```bash
python3 -B scripts/project_env.py python3 -B scripts/run_pg_tests.py mailbox_reservations
```

One selected native PostgreSQL control passes, including real lock contention,
caller rollback/commit, conservative history, cross-version totals and overflow.
The incomplete-known overrun regression was observed red before its correction
and green afterward. The same case adds 123 nanoseconds to a whole-microsecond
caller deadline and checks the stored result at PostgreSQL precision. That
control fails a deliberate Rust deadline echo and passes SQL readback.
The selected reservation control qualifies its own focused scope. Private
exposure/settlement and shared tenant admission are described in their later
sections. Tenant usage inspection is described in the budget chapter, and public
additional-grant/finite-policy administration in the authority chapter. An
existing Handle-permitting parent is still required. Authenticated node
composition and full feature verification remain separately owned.

### Atomic root and logical admission

A second private entry shares the reservation service's actual transaction,
locks and live checks. It can derive an original root from a real, unlinked
non-reply input, or derive a direct reply's root and checked depth from its
actual parent's lineage. Only after fresh authority, source/window/depth,
resource and slot checks succeed does it insert root (if new), lineage (if
missing), logical handling, original command and reserved accounting. All five
families commit or roll back together under the caller. A logical refusal
creates none of those records; its authorization audit can still be retained.
A collision or storage error requires rollback of the entire composition.

The original root captures the recipient's founding policy and lives no longer
than the source and founding-policy windows. A caller's shorter physical
command deadline cannot shorten that root. An inherited attempt uses the
recipient's current policy for its hold, while the original root keeps its
founding cap, depth, concurrency and expiry.
The storage checks derive the root, reply lineage and command window cases
from the source row's stored UTC dates, including their microsecond precision.

For example, a root founded under version 2 permits three of each resource and
a maximum reply depth of two. Its first command holds one of each. Version 3
then permits two per attempt, a root cap of 99 and depth four:

| Input | Result |
| --- | --- |
| Direct reply at depth 1 | Holds two under version 3, bringing the original root's total to three. |
| Another depth-1 reply | Refuses: the founding root has no remaining resource headroom. |
| Reply to the depth-1 input | Refuses: answering its depth-2 input would exceed the original depth limit. |
| Reply whose parent has no proved lineage | Remains ordinary mail; it cannot create a fresh root or budget. |

Simultaneous first admissions serialize on the real recipient allocation.
After the winner commits, a different command for the same input refuses;
exact original-command lookup returns metadata only. An existing logical
handling missing its original command is incomplete history and cannot be used
to manufacture a replacement attempt.

Run the exact owned PostgreSQL admission control with:

```bash
python3 -B scripts/project_env.py python3 -B scripts/run_pg_tests.py mailbox_admissions
```

The selected native admission control and directly affected reservation control
pass. Shared manual reply inheritance and atomic missed-ancestry catch-up are
described below. There is no claim endpoint, BODY exposure, default grant, original host
proof or provider activation from this private entry.

### Manual replies retain known lineage

Ordinary `POST /v1/messages` replies now preserve a visible parent's known root
and depth in the same caller transaction as the new source and sender quota.
They use the existing send grant. They do not create a mailbox handling,
physical command, reservation or automatic permission. Non-reply sends and
existing-key replay keep their existing behavior.

Shared send locks a known original root **before** sender quota, matching the
order required by automatic completion. It samples fresh database time and
evaluates send authority after those waits. If the parent has no lineage when
captured before quota, this send keeps that absence, even if another admission
founds the parent while it waits. Looking up and locking that new root after
quota would reverse the order. A later admission can derive missed ancestry;
replaying the original send key does not mutate its lineage retroactively.

Manual replies remain available beyond automatic resource, depth and expiry
limits. A representable parent depth increments with checked unsigned 32-bit
arithmetic; overflow stores the explicit `null` automation stop. A stopped
parent's descendants keep the original root and `null`, so manual conversation
cannot restart a paid automation budget.

| Parent state | New ordinary reply |
| --- | --- |
| Known root, depth 1, automatic depth cap 2 | Same root, depth 2; manual send succeeds, further automatic answering refuses. |
| Known root, depth 4294967295 | Same root, stopped depth `null`; no wrap to zero. |
| Known root, stopped depth `null` | Same root and stop, including later manual descendants. |
| No lineage at the pre-quota capture | Ordinary reply with no lineage; no fresh root, handling or budget. |
| Original send key replay | Original message metadata; no new lineage or command. |

Focused native admission and send composition checks pass; the lineage
assertion was observed failing against the prior send implementation. The owned admission
control covers this path; the shared send composition control remains its
focused regression check. Current node/lease/host proof and automatic dispatch remain separately owned.

### Private ancestry resolution data

A separate private resolver prepares data for missed pre-root ancestry catch-up.
The private admission entry uses it when reply lineage is missing. It follows
actual same-tenant reply sources
to an existing lineage anchor, visiting at most **1,024 sources**, including the
requested input and anchor. It never founds a root for an unrequested ancestor.
Missing parents, cycles, wrong tenant/recipient scope and exhaustion of that
bound produce no path. Ordinary messaging remains available.

A captured path is a routing hint. The retained transaction takes the actual
shared tenant guard, locks its original root, then locks all captured source
rows in message-key order. After all source waits finish, a separate SELECT
reads the current source and lineage rows. A locking JOIN can retain a lineage
snapshot taken before its source wait; the owned regression control observed
that failure and now passes this separate-read correction. It re-derives only
from the retained rows. If intermediate lineage appeared during the root wait, the missing-row list uses
that newer stored anchor. It cannot switch roots or expand to a new source key
set after taking lower locks. Source locks remain held until caller rollback or
commit; the resolver writes nothing and owns neither action.

For example, two manual replies were sent before their original question was
admitted. Once that question has an existing root at depth zero, resolution can
produce this data:

| Source | Derived depth | Missing lineage data |
| --- | --- | --- |
| Original question | 0 | Existing anchor; no new row proposed. |
| First manual reply | 1 | One ancestor row proposed. |
| Second manual reply, the requested input | 2 | One requested-input row proposed, last in ancestor-first order. |

A stopped anchor or unsigned-depth overflow remains stopped. These are data
proposals, with no logical handling, reservation, current authority, node lease,
original host owner or BODY permission. The admission entry runs every live
authority, source/window/depth, resource
and concurrency gate before writing any proposed lineage. It inserts missing
ancestor lineage first, then current lineage/handling/command/accounting on the
same caller transaction. Only the requested input gets a handling or command;
its intermediate ancestors gain conversation metadata. Refusal inserts none of
that missing metadata, and collision/storage requires full caller rollback.
The selected native control passes, including both actual root/source waits,
changed-root refusal after a source wait, retained source locks and exact
traversal boundaries. The source-wait regression was observed red before its
correction and green afterward.

For example, replies B and C were sent before original question A gained its
root. Once A is admitted, C can inherit that existing root through actual B:

| Operation on C | Result |
| --- | --- |
| Caller provisionally admits, then rolls back | B/C lineage and C's handling/command/accounting disappear together. |
| Caller commits a valid admission | B gains depth-1 lineage; C gains depth-2 lineage and the one paid handling. A's root and founding limits remain. |
| Recipient has no free slot | Neither missing B nor C lineage is inserted; ordinary mail remains available. |
| A has no established root | C remains ordinary mail; admission cannot found a fresh root on behalf of A. |

The selected native atomic catch-up and directly affected reservation controls
pass. The new multi-hop assertion was observed failing against the previous
admission implementation. Current node proof, host
custody, shared spend and automatic dispatch still require their later gates.

### Original private reservation and release

A private server object now retains the actual creating PostgreSQL transaction
for a fresh successful admission/reservation. It cannot be cloned or decoded.
Existing command lookup, refusal and collision remain data outcomes and cannot
create that object. Its metadata accessor returns stored data; copying those
fields does not copy the live reservation operation.

The original object can be consumed for a never-exposed cancellation. The
service checks its actual tenant/command/reservation accounting under lock,
requires valid `reserved` accounting with no exposure or receipt, then records
closure with a database clock sampled after the lock. The returned closure time
is the stored UTC instant at PostgreSQL's microsecond precision. Missing,
invalid or offered accounting requires the caller to roll back.

The caller commits or rolls back the whole operation. Release keeps its
original logical/command history, contributes four explicit zero resource
dimensions, frees its active slot and leaves the input ACK unchanged. Its
closure can follow command expiry while the actual private operation is still
retained. A stored expired `reserved` marker alone cannot obtain that release.

| Situation | Result |
| --- | --- |
| Original private operation releases, caller rolls back | The provisional admission, command and release disappear together. |
| Original private operation releases, caller commits | One closed never-exposed history record; four-zero effective charge and no input ACK. |
| Existing command is looked up again | Original metadata only; no new private object or ordinary attempt. |
| Accounting is missing or already offered | Release refuses; no guessed state, refund or repaired reserved row. |
| Private object is discarded and only reserved data is committed | Full original hold/slot remain, including after expiry; lookup cannot recreate the lost operation. |

This object owns a server reservation operation. Current node credentials,
lease, local binding, host execution ownership and BODY authority still require
their later gates. Conservative exposure and fixed transport receipt are described below. There is no new handling endpoint or default grant.

The separate exact owned PostgreSQL control is:

```bash
python3 -B scripts/project_env.py python3 -B scripts/run_pg_tests.py mailbox_private_release
```

The selected native release and directly affected admission controls pass.
The owner-from-existing-data mutation fails the release control; fresh-only
creation passes. The fixed wrapper requires
this case, its own completion witness and one-passed summary; native Cargo
status is retained independently. Policy/grant setup in that control is owned
fixture data, not administrative issuer qualification.

### Conservative original exposure

The actual creating private reservation object can now be consumed to record
`offered`. The service reuses its retained transaction and actual accounting
lock/validity check. One materialized SQL clock is sampled after that lock and
used both to set exposure and to check the original command window. The start
is included and expiry is excluded. It returns the first stored exposure time
as UTC at PostgreSQL's microsecond precision, along with immutable original
metadata.

There are two private interfaces to that same SQL event. `expose()` returns the
existing `Offered` metadata. `expose_original()` instead returns a sealed
`OriginalExposure` that still borrows its actual creating transaction. It has
private fields, no clone/decoder and no constructor from stored metadata,
receipts or a state assertion. Its metadata and timestamp accessors retain the
exact original command and SQL `RETURNING` value. Its transaction accessor lends
only that creating transaction, with no pool, commit or guard-upgrade API.
Trusted internal code must still obey the caller's scope and transaction rules.

The prepared first-source callback uses this retained event for its actual
binding and claim receipt. The [prepared original command delivery](#prepared-original-command-delivery)
facade uses it for the lease-bound body projection. The earlier retained-exposure
control appended a rollback-only structural binding fixture. The first-source
composition above adds the actual writer, qualified by its selected native control.
Calling `into_metadata()` consumes the retained event and returns the
old metadata form. Those fields cannot recreate it. The old `expose()` interface
delegates to the same actual write and then performs this one-way conversion.

| Private value | Meaning |
| --- | --- |
| Retained `OriginalExposure` | This new exposure write and its creating transaction remain available for original composition. |
| `Offered` or `Stored` metadata | Recorded fields only; no retained event can be reconstructed. |
| Confirmed window-closed result | The same still-unexposed `Pending` remains available for private cancellation. |

If that confirmed update cannot run because the window is closed, the method
returns the **same** private object for original never-exposed cancellation.
It does not create an object from a state flag or copied row. A storage failure
requires caller rollback. Successful exposure consumes private cancellation;
existing command lookup returns data and cannot create a new private object.
The first exposure is fixed and the accounting remains full-held with an active
slot, including after expiry. Neither exposure nor its later lookup sets the
input ACK or proves that a node or provider began execution.
Discarding the retained exposure or converting it to metadata also leaves that
full hold intact; only rolling back the whole caller reverses the provisional
write. The object supplies no current caller, body or original-host permission.

| Original operation | Provisional result |
| --- | --- |
| Still inside its window | Record one `offered` instant; caller must commit before outward body. |
| Window closed before exposure | Retain the same private object, permitting private cancellation. |
| Caller rolls back after recording exposure | Admission/command/exposure disappear together. |
| Caller commits exposure, command later expires | Full original hold/slot remain and first exposure is unchanged. |
| Caller looks up the committed command again | Original metadata only; no private cancellation or new ordinary attempt. |

`offered` is conservative accounting. The eventual delivery caller must still
establish all current identity, node lease, local binding, live authority,
shared spend, protected local opt-in and source/body gates. This private method
supplies none of those permissions. Fixed transport receipt is described below; original host custody and actual
execution remain later steps.

The existing `mailbox_private_release` owned PostgreSQL control includes this
exposure path. The selected native original-operation control passes, including exposure
and existing private-release guards. The deliberately missing upper-window
predicate failed before restoration; full feature
verification and authenticated BODY delivery remain deferred.

### Fixed original transport receipt

The private transport-receipt service scopes the stored original command to its
tenant and original node. Those identifiers are data supplied by a trusted
caller. The eventual endpoint must authenticate the node and validate current
lease and original site binding after its waits and before commit; this helper
does not establish those premises or return BODY permission.

It acquires the actual shared tenant guard and original accounting lock, then
reads current accounting in a separate post-wait statement. The first receipt
uses a database clock at or after exposure. It can arrive after the original
command expires. It records `received` and returns canonical SQL metadata,
leaving input ACK, observations, charged dimensions and all holds/slots unchanged.

A repeated valid first receipt returns that exact stored instant without
updating it. This includes terminal history that already has a receipt; it does
not reopen the command. Terminal history without a receipt refuses. Reserved,
missing or invalid accounting cannot be repaired or promoted by an ACK.
Wrong tenant/node/command scope returns no original receipt.

| Original history | Transport-receipt result |
| --- | --- |
| Offered, no receipt, command now expired | Record first receipt; retain full hold and input remains unacknowledged. |
| Valid first receipt already present | Return original receipt metadata and time. |
| Terminal with an existing first receipt | Return that existing receipt; no ordinary transition. |
| Terminal without first receipt | Refuse; do not reopen or infer a journal event. |
| Reserved or missing/invalid accounting | Refuse; no fabricated exposure, state or ownership. |

The caller commits or rolls back. Two first-receipt contenders serialize on
actual accounting; the waiter must read the winner's committed instant after
its wait. Receipt means transport bookkeeping, with no proof of provider start,
execution, cleanup, measured usage or original host custody. It releases no
budget and authorizes no retry or new attempt.

The existing `mailbox_private_release` native control includes receipt scope,
late timing, rollback/commit, fixed replay and an actual accounting wait.
The selected native original-operation control passes, including receipt
and actual contender wait. The deliberately restrictive expiry predicate failed
before restoration; authenticated endpoint and
host/journal integration remain later work.

### Original terminal accounting in a caller transaction

The private terminal-accounting primitive takes original report data and trusted
caller tenant/node scope. It does not authenticate those identifiers or establish
original host completion. The eventual completion caller must separately verify
current credentials, lease, original site binding and original custody, then
compose the required report receipt and any publication effects atomically.

It locks the actual shared tenant guard, recipient allocation, original root,
source input, logical handling and accounting, in that order. It re-reads joined
history after every wait. Only valid original `offered` or `received` accounting
can close. A report may arrive after command expiry or before transport receipt;
neither case permits a new execution or a guessed refund.

| Original report and server decision | Accounting written |
| --- | --- |
| Known failure | `closed_no_reply`, reason `known_failure`. |
| Known nonpublishable output | `closed_no_reply`, reason `nonpublishable`. |
| Known answer with a named server refusal to publish | `closed_no_reply`, reason `input_expired`, `authority_revoked`, `policy_changed`, `role_retired`, `reply_refused`, `input_acknowledged` or `reply_quota_unavailable`. |
| Unknown original outcome | Sticky `outcome_unknown`; retain observations and the full hold. |
| Answer awaiting publication | Refuse here; guarded atomic reply composition is a later step. |

A named refusal is decision data, not proof that its live gate ran. Unknown
reports cannot become known merely by supplying a refusal reason. Closed,
unexposed, missing or invalid history refuses ordinary mutation. Repeating the
same terminal state is not an exact replay; replay must compare the original
stored event and report fingerprint before mutation.

Known accounting overlays each reported dimension on its own original hold:
zero remains zero, missing counts retain the held amount, and overruns remain
exact. For a hold of one in every dimension, a report of zero calls, unknown input
tokens, eleven output tokens and two seconds records charges `0, 1, 11, 2`.
An unknown outcome with four reported zeroes still retains all four holds.

The closure instant comes from a post-lock database clock and returns the
stored UTC value at PostgreSQL's microsecond precision. Input ACK, reply
publication and transport receipt remain unchanged.
The caller owns commit or rollback. A known accounting row missing its required
terminal report receipt still occupies its slot and counts the componentwise
maximum of held and charged dimensions; this intermediate primitive cannot earn
credit by itself. Atomic original report acceptance is described below. Shared tenant spend and
the private current-caller ordinary completion are also implemented; mounted
transport, host/journal integration and full verification remain separate.

The exact `mailbox_private_release` control now includes terminal accounting
checks; its terminal-accounting extension passes the selected native case,
including the actual contender wait. Deliberately omitting explicit zero failed
before restoration. Full feature verification remains deferred.

### Atomic original report receipt and replay

The private acceptance service retains the actual original transaction and row
locks through accounting and immutable report-receipt insertion. It serializes
the typed report to bounded canonical JSON and stores its SHA-256 with the
original event, command, attempt, node, accepted transport epoch, saved channel
version and tenant audit reference. Date checks compare the stored UTC closure
and acceptance at PostgreSQL's microsecond precision. A replay returns the
original acceptance time. Parsing or copying those fields creates no
credential, original host owner, current lease or completion proof. The eventual
authenticated caller must establish those premises after waits and before commit.

A first known failure or nonpublishable result closes no-reply accounting and
records its matching receipt in the same transaction. A known answer can use a
named server refusal to publish. With the required child present, known charge
becomes complete in the ledger; rollback restores both original open accounting
and the absence of a receipt. Input ACK and reply publication remain unchanged.

A server `CompletionUncertain` decision can instead preserve a saved bounded
answer as `outcome_unknown`. It provides no known credit or publication: the
original full hold and slot remain. This retains the existing history needed
for later explicitly authorized adjudication; it does not perform adjudication.
An ordinary unknown report also retains its full hold, including reported zeroes.

| Receipt observation after original-row waits | Result |
| --- | --- |
| Same original event, canonical report and saved version | Return the exact first receipt, without applying another transition. |
| Exact replay transported under a newer current positive lease epoch | Return the first accepted epoch and timestamp unchanged; caller must still authenticate the current lease. |
| Same event with changed usage, attempt or report content | Conflict; no second accounting or receipt mutation. |
| Different event for a command already accepted | Conflict; reconcile the original event. |
| Same event collides with another original command | Unique collision: roll back the entire caller transaction, including provisional closure, before reconciliation. |
| Closed accounting missing its receipt, or inconsistent stored history | Refuse as incomplete; do not reconstruct or repair acceptance from state alone. |

Existing receipt validation happens after the retained locks, before any ordinary
mutation. Its stored canonical report/hash, original scope and terminal accounting
must agree. A receipt is historical acceptance, never BODY or retry permission.
A lost commit acknowledgement remains unconfirmed: reconcile the original event
and exact report instead of starting a new attempt.

The existing exact `mailbox_private_release` control includes a separate fresh
owned command for atomic known credit/rollback, preserved unknown answers,
canonical hash, exact replay and changed-content/event/version refusal, a real
unique collision with whole-transaction rollback, and concurrent acceptance.
Its report-acceptance extension passes the selected native case; deliberately
omitting content comparison failed before restoration. Authenticated
endpoints, original host/journal integration and full feature verification remain
separate. The private ordinary controller described below composes reply, quota,
ACK and answer binding; shared-spend composition is also implemented privately.

### Answered accounting, receipt and answer key

A private storage entry now completes answered history from the caller's actual
transaction. The caller has already composed a reply and the input ACK. The
entry retains the original lock order, locks the actual scoped reply, and reads
the joined rows again after waits. It verifies the original sender/recipient,
exact answer body, reply target, ACK and source/root time bounds. Supplied IDs,
report and audit references are data; they authenticate neither the caller nor
original host completion.

One advancing SQL clock sampled after those waits fixes accounting closure.
The immutable receipt and shared answer key derive their acceptance/publication
instant from that same stored value. Known zero, missing and above-hold counts
keep their conservative meaning. The entry creates no reply, sender quota use
or input ACK, and never commits on the caller's behalf.

| Stored condition | Result |
| --- | --- |
| Reply/ACK matches the original bounded answer | Provisional answered accounting, receipt and required answer child on the same transaction. |
| ACK missing or reply body differs | Refused first acceptance; roll back the caller's provisional publication. |
| Exact complete original receipt, carried by a newer current lease | The first immutable acceptance snapshot; no new answer or changed epoch. |
| Answered receipt lacks its matching answer/reply/ACK child | Incomplete history; no replay by metadata alone or ordinary repair. |
| Event/answer-key collision after provisional closure | Roll back the whole caller transaction before reconciliation. |

Both ordinary report lookup and answered lookup validate the required answered
children under actual row locks before exact replay. Current expiry does not
invalidate complete historical acceptance. Conversely, an `Existing` receipt is
no permission to retain an unrelated new reply proposal: the caller must discard
that provisional work. Failures require whole-caller rollback, including any
reply/quota/ACK already composed, then reconciliation of the same original event.

The focused controls use rollback-only reply/ACK data fixtures to qualify storage,
known charge, visibility, replay, required-child refusal and collision rollback.
They do not qualify actual send quota, current authority, node/lease/host custody
or a live completion route. The private current-caller ordinary controller now
combines fresh source, policy, depth, manual-ACK and once-only gates with those
effects. Actual host/journal integration and activation remain separate.

### Ordinary terminal controller

The private ordinary controller now composes publication and terminal storage
on the caller's actual guarded transaction. It keeps the supplied role unchanged,
checks that it matches the original command's recipient/node scope, and looks
for the exact validated original receipt **before** attempting publication.
Complete historical replay returns its first snapshot even after today's source
or policy would refuse a new reply. Changed event/content/attempt/version remains
a conflict; missing required history remains incomplete.

Known failure, nonpublishable output and unknown reports use their existing
accounting/receipt paths. For a known answer, the original-publication service
either yields a named current refusal or composes reply/quota/input ACK. A
refusal closes known no-reply accounting with its original report. A permitted
publication then adds answered accounting, immutable receipt and shared answer
key, linked to the actual selected current send audit.

All six effects remain provisional until the caller commits. Caller rollback
removes reply, quota, ACK, accounting, receipt and answer together. A collision,
storage failure or terminal refusal after publication requires whole rollback;
an unrelated new proposal cannot survive an `Existing` terminal result. If a
window closes during the final write sequence, reconcile the **same** durable
report/event after definite rollback. Never start a replacement native attempt.
Lost COMMIT acknowledgement remains unconfirmed, not a guessed rollback.

Unknown with reported zero counts still retains its full original hold and
active slot. It cannot become a new paid attempt or a guessed answer through
ordinary replay. The focused control checks whole-caller rollback/commit,
actual send-audit linkage, first replay/newer epoch/conflict, known failure and
policy no-reply, and sticky unknown accounting.

This controller has no pool or commit authority and creates no authenticated
transport surface. Its private current-caller wrapper verifies actual node
credentials/lease and original site binding after waits; original host completion
remains a separate producer premise before activation. Controlled role/policy
fixtures do not establish legitimate provisioning or host custody. Explicit
unknown-answer correction uses the separate private controller below. Shared
spend is implemented privately; custody, node journal/profile/producer, activation
and full feature verification remain separately owned.

### Current administrative and send conjunction

A private correction-send component accepts the actual authenticated role, or an
actual authenticated caller with explicit delegation to the original recipient
role. Its permission rules are independent:

| Caller | Required current authority |
| --- | --- |
| Recipient role acting directly | Its own `tenant_admin` and `message_send` |
| Person or role explicitly acting for the recipient role | Caller owns `tenant_admin` and `message_send`; represented role independently permits `message_send` within the supplied delegation scope |

For example, an administrator cannot publish as a recipient merely by naming its
stored role ID. A person with administrative permission but no own send grant
cannot use the recipient's send grant as a substitute. This correction operation
does not start a new handling attempt, so this component does not add an ordinary
`message_handle` requirement.

Current caller/source routing and retirement scopes must be retained on the real
caller transaction. The shared sender pipeline checks administrative and send
permission before cached-key content, and again at one advancing database instant
after root and sender-quota waits. Both final audit times equal the new reply's
creation time. An administrative grant that expires during the quota wait denies
the send even while caller and source send grants remain live. Actual caller
remains the administrative actor and delegated send actor; represented role owns
sender identity and quota.

The component returns the actual final administrative and send audit references
for atomic correction/effect recording. An allowed administrative decision that
ends in a logical send or source refusal retains its actual reference for the
final refusal effect. These references are metadata, never current permission or
original host ownership. The controller below supplies the saved original and
atomic effects; no new correction route or automatic handling is enabled.

### Explicit publication of an archived unknown answer

The private correction controller can publish the exact answer retained in an
original `outcome_unknown` report. The actual caller must independently pass the
current administrative/send rules above; a supplied role ID, old audit record or
imported correction cannot stand in for that caller. This service has no public
correction route yet.

For example, a completed original report may retain `"Use the pinned build."`
while its execution acceptance remains uncertain. An authorized correction can
publish exactly that saved text once. It cannot substitute a revised answer,
create another native attempt, declare the original execution known or release
its budget hold.

The request selects the tenant-scoped original report event, a correction ID and
a bounded administrative reason. It supplies no replacement body. Current
permission is checked before target lookup, then the original allocation, root,
source, logical handling and accounting are retained in their established lock
order. Only a bounded canonical original answer with matching fingerprint,
command, node, attempt and unknown accounting is eligible. Original identifiers
select stored data; they recreate neither credentials nor a physical producer.

For new publication, the actual current administrative permission, direct or
delegated send permission, source body/hash, policy/version, root/depth/window,
source refusal and once-answer checks share the final advancing database instant
after sender-quota waits. A manual input ACK or occupied manual reply key refuses
publication. Sender/recipient/reply-to/key derive from original rows and the body
comes only from the archived report. Recipient liveness/refusal and sender quota
remain shared send gates.

| Result | Stored effects |
| --- | --- |
| New eligible correction | One exact reply and sender-quota event, input ACK, shared answer, immutable correction with reason, and typed `Applied` administrative effect in one caller transaction. |
| Same correction ID, original event and reason | Validate complete publication history and current administrative/send permission; return the fixed first receipt and record a fresh `NoOp` effect, with no reply/quota/ACK mutation. |
| Changed correction ID or reason for an already corrected original | Refuse conflict under current permission; retain the first history. |
| Missing required reply/ACK/answer/correction/admin audit or applied effect | Refuse incomplete history; do not repair it from copied identifiers. |
| Current send/source/quota refusal after administrative allowance | Record the actual allowed administration and typed refusal effect; preserve unknown history and full hold. |
| Administrative permission denied | Keep its denial audit; invent no administrative effect or publication. |
| Partial storage or key collision after provisional publication | Roll back the entire caller transaction and reconcile the same correction/original event. |

Both publication audits, the reply, input ACK, shared answer, correction and
applied effect use the same final publication instant. The original report
receipt, canonical bytes/hash and accounting row remain unchanged. Its full
unknown hold and open slot remain even after the saved answer has been published;
this is explicit publication history, not a refund or an ordinary known
completion.

The caller owns commit and rollback. Lost commit acknowledgement remains
unconfirmed: reconcile the same durable identifiers before deciding whether the
publication exists. Never use that uncertainty to run another native execution.
Complete historical publication can replay after the original source window has
closed, but still needs the actual caller's current administrative/send
permission. Required historical rows are retained and checked afresh after waits.

Focused native controls exercise controlled original admission/saved unknown
fixtures, actual supplied enrolled caller/role identities and explicit delegation,
source drift/manual ACK refusal, whole rollback/commit, exact replay/conflict,
current send denial and required effect history. They do not qualify legitimate
policy/grant issuance, authenticated current node/lease/site or original host
completion. Shared spend, custody and additional-grant/policy administration
have their own focused controls; this controller's fixtures do not qualify them.
Authenticated endpoints and the full feature timing/recovery/fault matrix remain
separately owned before activation.

### Current node caller for saved-answer correction

A private prepared wrapper now composes that controller with the actual signed
node caller. Intent supplies only the original report event, correction ID and
bounded reason. The wrapper derives tenant, node and Role from its retained
context and accepts no delegated actor or replacement answer body.

It checks the actual Role's independent TenantAdmin and MessageSend permissions
before target lookup. A Role holding only Handle cannot adjudicate. Explicit
correction starts no new native attempt, so it adds no current Handle requirement;
the original command's allowed issuance history is still required.

The target must be the same actual node/Role's original channel9 report and
command. The wrapper retains the original allocation/root/source/logical/
accounting order, then checks original claim checksum, site-local binding and
complete represented history. An imported report cannot reconstruct that binding.
The existing controller repeats current administrative/send and source checks
at its final post-quota instant; the wrapper's early verdict is no cached permit.

After publication or exact replay, the wrapper checks complete history and the
actual current caller again before the runner commits. Session expiry during a
quota wait aborts the entire provisional reply/quota/ACK/answer/correction/effect
and its audits. Storage failure likewise requires whole rollback. Unconfirmed
commit retains the same correction/event reconciliation rule.

The correction receipt preserves the UTC microsecond recorded with the reply,
input acknowledgment and administrative effect. Exact replay returns that first
correction receipt and records a fresh NoOp under current permission. It leaves
quota usage and the original unknown report, accounting and full hold intact.
Replay refuses a missing site binding or Applied effect. The server hides another
node Role's target even when the caller has its own Admin/Send.

The signed9 production endpoint dispatches this wrapper. The selected domain
control uses the existing private
CompletionUncertain producer to construct synthetic saved-answer origins in an
actual signed context. The separate `report_uncertain` wire path above now
archives actual authenticated report data; neither control proves original host
completion. Actual Node/host integration and full feature verification remain
separately owned. The focused signed-caller control passes under
`PEER-COLLAB.4.4.4.4.2`, including H-only denial, Admin/Send with revoked H,
fixed newer-lease replay, import/missing-history refusal, preserved unknown holds,
and whole rollback after storage failure or actual quota wait across lease expiry.

### Mailbox admission under the shared spend latch

A new private mailbox reservation now shares the tenant breaker with thread
reservations. It retains its actual recipient/root/source/logical locks, then
locks the breaker **before** sampling its final advancing database time and
checking handling permission, source windows, refusal and finite local headroom.
The detailed breaker projection runs on that same retained transaction after
local eligibility, before any new root, lineage, handling or command is written.
No cached permission or copied lock flag can replace those operations.

| Outcome | Result |
| --- | --- |
| Eligible mailbox envelope fits recipient, original root and shared tenant spend | Create one original command/accounting hold on the caller transaction. |
| Thread or mailbox predecessor consumes the last shared headroom | Wait for its actual latch, see the committed hold and refuse the next reservation. |
| Otherwise eligible mailbox request crosses threshold | Commit the real breaker trip and allowed permission audit if the caller chooses; create no root/lineage/handling/command. |
| Handling grant expires during the breaker wait | Evaluate after the wait and deny before creating a command. |
| Actual breaker SQL/storage fault | Return the original error and roll back the whole caller, including earlier provisional work. |
| Existing scoped command lookup | Return historical metadata; no new hold or inferred body/execution permission. |

Thread work keeps ceiling-then-breaker ordering. Mailbox work keeps recipient/
root/source-then-breaker ordering and acquires no thread ceiling for its own
hold. Both paths use the same conservative mailbox amounts, active thread holds,
settled usage and checked projection. A threshold meters only its named
dimensions. Local ineligibility is checked before the projection can trip the
latch; no new admission rows precede all live gates.

For example, one remaining shared call can admit a mailbox envelope. A queued
thread reservation then sees that committed hold and refuses. In the reverse
order, the thread hold can take the remaining call and the queued mailbox input
stays unadmitted. A later handling-grant expiry during the actual wait cannot be
hidden by an earlier allowance.

Focused controls observe both actual wait orders in PostgreSQL, test a real trip
storage fault and compound caller rollback, and cross a real grant deadline
while waiting. Conservative exposure in these fixtures supplies no mailbox body,
node credential, current lease/local binding or physical host execution proof.
Tenant usage observations now share the same conservative amount rules and
retain independent missing counts. Provisioning, authenticated claim/journal/
producer and full feature verification remain required before automatic dispatch.

Tenant transfer preserves this prepared history and its conservative amounts.
See [mailbox history during a transfer](site-authority.md#prepared-mailbox-history-during-a-tenant-transfer)
for carried records, excluded local bindings and missing-history refusals.

## What is not built yet

- **Across organisations.** Messages stay inside one tenant. Sending to another
  tenant waits for a federation agreement that allows it, and is built when two
  tenants first need it.
- **Changing a rate limit.** No route changes any quota's ceiling, the
  `sender` one included; today an operator changes it in the database.
- **Message send/read/refusal clients**: their MCP tool and `rb` commands remain
  pending. Explicit additional Handle grants have the separate
  [`rb mailbox handle-grant`](cli.md#mailbox-administration) command.
- **Automatic node handling**: prepared types/storage and private reservation
  work exist, but automatic node handling has no live qualification or enabled
  endpoint. The node supports its scripted fake and an explicit,
  protected contribution task profile with focused synthetic checks. It still
  receives no mailbox bodies.
