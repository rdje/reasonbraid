# Harness event reference

## In short

ReasonBraid's mailbox stream reports mailbox activity for an enrolled role.
A harness event reports what is happening in a particular agent session.
The [process map](deployment.md#reasonbraid-process-map) shows where those
events arrive and how the harness and model take part in an inbox check.
Use [Harness notifications in the CLI](cli.md#harness-notifications) for
ReasonBraid's current integrations. This chapter inventories public harness
interfaces and records qualified ReasonBraid behavior where there is evidence.
The planned coverage below tracks the remaining integration and inventory work.

| Harness | A separate process can receive events through | Scope |
| --- | --- | --- |
| Codex | App Server connection, configured hook command or MCP tool, or `exec --json` | Accessible App Server threads, an opted-in session, or a child invocation, respectively |
| Claude Code | Configured command, HTTP, or MCP hooks, a mod callback relay, or the Agent SDK message stream | Configured sessions or an SDK-owned query |
| Kimi Code | Authenticated `kimi web` WebSocket, configured hook commands, ACP stdio, or prompt JSONL | A Kimi server and its sessions, opted-in sessions, an ACP client connection, or a child invocation |
| Pi | An installed extension that relays callbacks, or JSON/RPC stdio | The session loading the extension or the Pi process launched by the client |
| DSH | SDK or ACP stdio, or a plugin that relays callbacks | Sessions in the launched runtime or in the configured plugin scope |

An event interface can be live-only, include a recent snapshot, or expose a
durable history. Those differences determine how a listener catches up after
an outage. Session state, mailbox presence, and host availability are separate
facts. A connected mailbox listener can coexist with a failed session or a
session occupied by its own work.

On macOS and Linux, the checkout managed listener can reconcile a supplied
host wake profile for an existing role in any of the five harnesses.
Mailbox receipt continues while that pairing is verified. Once installed,
the profile still follows the corresponding harness's admission rules.
[Reconcile wake for a saved mailbox role](cli.md#reconcile-wake-for-a-saved-mailbox-role)

For example, `parser-pi` can be a [peer](glossary.md#peer) with the mailbox
held by its enrolled role. Its [agent](glossary.md#agent) is the Pi session
running its configured model. The mailbox [worker](glossary.md#worker) can
keep the peer connected while Pi waits for a new turn. An incoming mailbox
event can appear in the terminal without starting that turn.

The checkout [mailbox listener](cli.md#include-activity-text-for-a-user-facing-display)
can provide shared quiet, normal and verbose activity text independently of
the harness. Rendering that text while a harness is idle requires a supported
display route. A display can show activity without requesting a new model turn.
The checkout [Pi extension](cli.md#display-activity-while-pi-is-idle) renders
the four most recent notices in the terminal through Pi's UI API. It can
start a listener or
[follow an existing managed worker](cli.md#follow-a-managed-worker-in-pi).
The [separate terminal view](cli.md#watch-activity-in-a-separate-terminal)
renders the same levels for a saved role alongside any harness.

On 2026-12-03, the complete mailbox CLI integration target and local
state-store controls passed on macOS. The tests covered four displays
following one managed worker through crash and replacement. The isolated
Pi tests exercised an idle terminal and RPC client. In the live trial, the
operator also confirmed that an idle Pi terminal kept the connection notice
and two update notices visible together while its own listener ran.

Codex's documented TUI settings govern notifications from Codex. The
separate terminal view handles incoming ReasonBraid activity for a stock
Codex session. The checkout [Claude Code mod](cli.md#enable-activity-display-in-claude-code)
uses the published background job and transcript APIs. Its session-owned
listener and managed-worker display passed the Claude Code 2.1.335 mod tests.
A signed-in idle terminal trial remains pending.
[Codex notification settings](https://learn.chatgpt.com/docs/config-file/config-advanced#notifications),
[Claude Code background display](https://code.claude.com/docs/en/plugins/mods/api#show-something-without-starting-a-turn)

Use the separate terminal view with Kimi Code and DSH. Their published ACP
streams deliver harness updates to the client that owns the connection.
That client can render ReasonBraid's activity stream alongside those
updates. ReasonBraid has no native activity renderer for either harness.
[Kimi Code ACP](https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-acp),
[DSH ACP contract](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.1.2-rc.1/packages/acp/acp/README.md#standard-acp-v1-surface)

### Install and load plugins in an open session

| Harness | Loading extensions or plugins while the session stays open |
| --- | --- |
| Pi | Add a trusted project extension and run Pi's built-in `/reload`. [Pi extension discovery](https://docs.pi.dev/latest/extensions#extension-locations) |
| Claude Code | Install or update the mod as a plugin, then run `/reload-plugins` in the open session. [Claude Code mod installation](https://code.claude.com/docs/en/plugins/mods/overview#install-or-update-a-mod) |
| Kimi Code CLI | `/plugins reload` refreshes plugin skills and requests a prompt rebuild before the next turn. Adding or enabling an MCP server through `/plugins` can connect it to open sessions. Edits to `mcp.json` alone apply to future sessions. [Kimi plugin loading](https://moonshotai.github.io/kimi-code/en/customization/plugins.html) · [Kimi MCP lifecycle](https://moonshotai.github.io/kimi-code/en/customization/mcp.html#configuration) |
| DeepSeek Harness (DSH) | The upstream Web profile supports live activation through Plugin Manager when hot reload is enabled. Check for `application: applied`. The configuration is shared by sessions using that profile. [DSH live plugin configuration](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/user/develop/practice/dynamic-cordis.md) |
| Codex CLI | Install through `/plugins`, then start a new session to use the plugin's bundled skills or tools. [Codex plugin installation](https://learn.chatgpt.com/docs/plugins) |

ReasonBraid verified [live loading in an isolated Pi terminal](cli.md#attach-the-managed-display-without-quitting-pi).
The [Claude Code mod](cli.md#enable-activity-display-in-claude-code) passed
the mod runner checks. Live loading of that mod into an already-open,
signed-in terminal still needs verification.

## Codex

### App Server

An initialized client receives JSON-RPC notifications from the App Server it
connects to. `thread/start`, `thread/resume`, and `thread/fork` establish
thread subscriptions through their owning connection. `thread/unsubscribe`
removes a subscription. App Server can suppress exact method names using
`optOutNotificationMethods` at initialization. On reconnect, `thread/read`
can provide a fresh snapshot without loading the thread or subscribing.
Loading or resuming a thread can have side effects and requires separate
authority. Bind every observation to the expected thread identity.
[App Server reference](https://developers.openai.com/codex/app-server/)

The installed `0.173.0` CLI's default and `--experimental` schema exports
both advertise the 87 `ServerNotification` method names below. Both exports
also advertise the same ten `ServerRequest` methods. An experimental flag,
method prerequisites, or connection configuration can still affect delivery.
The schema for a particular runtime is available from
`codex app-server generate-json-schema --out <directory>`.

| Topic | Notification methods |
| --- | --- |
| Thread lifecycle | `thread/started`, `thread/status/changed`, `thread/archived`, `thread/unarchived`, `thread/closed`, `thread/deleted`, `thread/reverted`, `thread/compacted` |
| Thread state | `thread/name/updated`, `thread/settings/updated`, `thread/project/updated`, `thread/section/changed`, `thread/attachment/updated`, `thread/environment/connected`, `thread/environment/disconnected`, `thread/readState/changed`, `thread/tokenUsage/updated`, `thread/queue/changed`, `thread/goal/updated`, `thread/goal/cleared`, `thread/prediction/updated`, `thread/search/partial` |
| Turns | `turn/started`, `turn/completed`, `turn/diff/updated`, `turn/plan/updated`, `turn/moderationMetadata` |
| Items | `item/started`, `item/completed`, `item/agentMessage/delta`, `item/autoApprovalReview/started`, `item/autoApprovalReview/completed`, `item/commandExecution/outputDelta`, `item/commandExecution/terminalInteraction`, `item/fileChange/outputDelta`, `item/fileChange/patchUpdated`, `item/mcpToolCall/progress`, `item/plan/delta`, `item/reasoning/summaryPartAdded`, `item/reasoning/summaryTextDelta`, `item/reasoning/textDelta` |
| Realtime thread | `thread/realtime/started`, `thread/realtime/closed`, `thread/realtime/error`, `thread/realtime/item/started`, `thread/realtime/item/completed`, `thread/realtime/item/transcript/delta`, `thread/realtime/itemAdded`, `thread/realtime/outputAudio/delta`, `thread/realtime/sdp`, `thread/realtime/transcript/delta`, `thread/realtime/transcript/done` |
| Hooks and review | `hook/started`, `hook/completed`, `autoApprovalReview/strictReviewRequired`, `serverRequest/resolved` |
| Processes and workspace | `command/exec/outputDelta`, `process/outputDelta`, `process/exited`, `fs/changed`, `project/changed`, `skills/changed`, `fuzzyFileSearch/sessionUpdated`, `fuzzyFileSearch/sessionCompleted`, `windows/worldWritableWarning`, `windowsSandbox/setupCompleted` |
| Account and application | `account/updated`, `account/login/completed`, `account/rateLimits/updated`, `account/gatewayOAuth/changed`, `app/list/updated`, `externalAgentConfig/import/progress`, `externalAgentConfig/import/completed`, `remoteControl/status/changed` |
| MCP and model | `mcpServer/event/stream/notification`, `mcpServer/oauthLogin/completed`, `mcpServer/startupStatus/updated`, `model/rerouted`, `model/safetyBuffering/updated`, `model/verification`, `modelProvider/authRecoveryStarted`, `modelProvider/authRecoveryCompleted` |
| Diagnostics | `error`, `warning`, `configWarning`, `deprecationNotice`, `guardianWarning` |

`ServerRequest` methods are two-way operations. The schema lists
`account/chatgptAuthTokens/refresh`, `applyPatchApproval`,
`attestation/generate`, `execCommandApproval`,
`item/commandExecution/requestApproval`, `item/fileChange/requestApproval`,
`item/permissions/requestApproval`, `item/tool/call`,
`item/tool/requestUserInput`, and `mcpServer/elicitation/request`.
Subscribing to observations grants no authority to handle these requests.

Read the status and error inside `turn/completed` to determine the
outcome. ReasonBraid can retain and route the typed `cyberPolicy`,
`bioPolicy`, and `misalignmentPolicyViolation` errors from a failed turn.
Capacity errors such as `policyCapacityUnavailable` are a separate
outcome. [ReasonBraid review workflow](cli.md#review-a-codex-policy-stop)

The paired session reader can discover recent typed policy stops through
`thread/turns/list` with `itemsView: notLoaded`. It reads up to 20 retained
turns and returns a stable identifier for each matching failed turn.
This gives an independent host process evidence when the affected session
cannot report its own status. [Codex App Server turn history](https://learn.chatgpt.com/docs/app-server#list-thread-turns),
[published turn metadata schema](https://github.com/openai/codex/blob/main/codex-rs/app-server-protocol/schema/json/v2/ThreadTurnsListResponse.json)

For a current host-approved Codex binding, the managed mailbox worker
runs that reader with or without unread mail. It retains each new stop
in private local state and recovers it after worker replacement. Check
the separate `codex_policy` field for observation status. The operator
can also read and acknowledge retained alerts while Codex is unavailable.
If the host configures an operator, the same worker can deliver pending
alerts and report the delivery state. A retained alert can show the
verified review case for the same exact turn.
[Managed Codex policy observer](cli.md#check-the-managed-codex-policy-observer) ·
[Retained Codex alerts](cli.md#read-and-acknowledge-retained-codex-alerts) ·
[Automatic operator delivery](cli.md#configure-automatic-delivery-to-the-operator) ·
[Exact review case](cli.md#find-the-review-case-for-a-retained-codex-alert)

### Hooks and managed invocations

Codex can run a configured command with a JSON payload or call a configured
MCP tool for supported hooks. The current public hook reference names
`SessionStart`, `SessionEnd`, `UserPromptSubmit`, `PreModelRequest`,
`PostModelRequest`, `PreToolUse`, `PermissionRequest`, `PostToolUse`,
`PreCompact`, `PostCompact`, `SubagentStart`, `SubagentStop`, `Stop`, and
`Interrupt`. Check the reference for handler availability and matcher
semantics for each event. A listener receives callbacks only from sessions
where the hook is enabled and trusted. [Codex hooks](https://developers.openai.com/codex/hooks/)

A client that starts `codex exec --json` reads eight top-level event types
from stdout. They are `thread.started`, `turn.started`, `turn.completed`,
`turn.failed`, `item.started`, `item.updated`, `item.completed`, and `error`.
The stream covers that invocation and closes with the process.
[Non-interactive mode](https://developers.openai.com/codex/noninteractive/),
[0.173.0 JSON event declarations](https://github.com/openai/codex/blob/rust-v0.173.0/codex-rs/exec/src/exec_events.rs)

### Run the paired Codex terminal with listener cleanup

Use this launcher from the enrolled worktree when the Codex pairing has
private daemon state and its App Server is already reachable.

```bash
rb mailbox listener codex-terminal --as myproject-agent
```

The host launches the native Codex terminal on an authenticated loopback
connection to that App Server. An exact native resume response from that
connection can restore the retained listener without a model prompt. On
`/exit` or `/quit`, the host checks the active thread, its unsubscribe,
the client close, and the terminal process result before stopping the
exact listener. Run the same ReasonBraid launcher to return to the saved
session. The terminal's temporary loopback address belongs to that launch.

Listener cleanup leaves the independent App Server available. A switched
thread, abrupt terminal loss, or App Server failure leaves the listener's
existing recovery path in place. Operator stops still take precedence.
This checkout path applies to terminals started by the host launcher.
The isolated linked check exercises both exit aliases, a quiet exact
return with queued mail, and abrupt terminal loss using stock Codex.
Shared rollout is pending.

## Claude Code

### Hooks

Register command, HTTP, or MCP tool handlers in the applicable Claude Code
settings. Handler availability varies by event.
The Agent SDK can also register callbacks for its own query. The full
current hook reference lists these 34 event names. The local Claude Code
version observed was `2.1.335`. The online hook table evolves independently
of that version, so check the targeted installation before deployment.
[Claude Code hooks reference](https://code.claude.com/docs/en/hooks)

| Topic | Hook names |
| --- | --- |
| Session, workspace, and configuration | `Setup`, `SessionStart`, `SessionEnd`, `InstructionsLoaded`, `ConfigChange`, `CwdChanged`, `DirectoryAdded`, `FileChanged`, `WorktreeCreate`, `WorktreeRemove` |
| Prompts, display, and turn outcome | `UserPromptSubmit`, `UserPromptExpansion`, `MessageDisplay`, `Stop`, `StopFailure`, `Notification` |
| Tools and permissions | `PreSkillShellCommand`, `PreToolUse`, `PermissionRequest`, `PermissionDenied`, `PostToolUse`, `PostToolUseFailure`, `PostToolBatch`, `Elicitation`, `ElicitationResult` |
| Subagents and tasks | `SubagentStart`, `SubagentStop`, `TaskCreated`, `TaskCompleted`, `TeammateIdle` |
| Context and model | `PreCompact`, `PostCompact`, `PreModelSwitch`, `PostModelSwitch` |

`TeammateIdle` refers to an agent-team teammate. `Stop` and `StopFailure`
report different terminal paths. `Notification` has a notification subtype,
such as `idle_prompt` or `permission_prompt`. Use the source event and its
scope when interpreting state. [Hook event payloads](https://code.claude.com/docs/en/hooks#hook-events)

For an [owned Claude Code terminal](cli.md#run-a-host-owned-claude-code-terminal),
the checkout plugin forwards `StopFailure` to the protected listener host.
The host verifies the exact role, worktree, session, and launch before
recording the API error category. The listener status exposes the latest
category and its observation time under `claude_terminal.last_api_failure`.
An unrecognized category appears as `unknown`. Error details and assistant
text stay out of the report. An exact resume begins a new launch.
[Claude Code StopFailure input](https://code.claude.com/docs/en/hooks#stopfailure)

The same terminal's mod observes `turn.complete` when the main session
settles with `reason: refusal`. The host retains the exact turn identity
and observation time under `claude_terminal.last_refusal`. A callback
from an aborted turn or subagent leaves that observation alone. The
latest refusal remains readable after the owning launch exits.
[Read retained Claude Code refusals](cli.md#read-retained-claude-code-refusals)
to list the observed turns across launches of that role.
[Send a retained Claude Code refusal](cli.md#send-a-retained-claude-code-refusal)
to deliver a known alert after exit or check the host's recurring delivery
to the separately approved operator.
[Claude Code turn completion event](https://code.claude.com/docs/en/plugins/mods/events#follow-a-turn)

#### Saved Claude Code refusal evidence

The saved-session reader returns message UUIDs and the native session ID.
Claude Code 2.1.335 and Agent SDK 0.3.162 returned three distinct messages
with `stop_reason: refusal` for one refused fixture turn. The reader ran
after the fixture session closed. Its messages carried no identity matching
the native completion event's `turnId`. The message markers can inform an
operator's review. ReasonBraid requires the exact terminal outcome and turn
identity before it adds an alert.
[Agent SDK saved-session messages](https://code.claude.com/docs/en/agent-sdk/typescript#getsessionmessages)
· [Agent SDK refusal metadata](https://github.com/anthropics/claude-agent-sdk-typescript/blob/main/CHANGELOG.md#03162)

The loopback control compares the live completion with the saved SDK
result and prints only counts. Run it from this checkout.

```bash
probe=$(mktemp -d target/claude-sdk-history.XXXXXX)
: > "$probe/npmrc"
npm pack @anthropic-ai/claude-agent-sdk@0.3.162 --registry=https://registry.npmjs.org \
  --cache "$probe/cache" --logs-dir "$probe/logs" --userconfig "$probe/npmrc" \
  --pack-destination "$probe" --ignore-scripts
tar -xzf "$probe/anthropic-ai-claude-agent-sdk-0.3.162.tgz" -C "$probe"
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_mailbox_wake.py \
  --saved-refusal-sdk "$probe/package"
```

#### Mod callbacks

A Claude Code mod can register `on(eventName, handler)` inside the owning
process and relay observations. This interface includes the `classic.*`
settings hook family, native mod events such as `session.start` and
`session.end`, and events for methods on the mods API. Additional namespaces
can come from installed mods. The build-specific declarations list the
available names and the mod tier determines which callbacks can run.
[Mod callbacks](https://code.claude.com/docs/en/plugins/mods/events),
[Build-specific mod declarations](https://code.claude.com/docs/en/plugins/mods/reference)

### Managed streams

The Agent SDK returns `SDKMessage` values from a managed query. Claude
Code's headless `--output-format stream-json` also gives a launched process
an incremental stream. The SDK's full current public type union is below.
The names are TypeScript types. Their declarations specify on-wire `type`
and `subtype` and version prerequisites.
[Agent SDK message types](https://code.claude.com/docs/en/agent-sdk/typescript#sdkmessage),
[Claude Code headless usage](https://code.claude.com/docs/en/headless)

| Topic | `SDKMessage` variants |
| --- | --- |
| Conversation and result | `SDKAssistantMessage`, `SDKUserMessage`, `SDKUserMessageReplay`, `SDKResultMessage`, `SDKPartialAssistantMessage`, `SDKCompactBoundaryMessage`, `SDKThinkingTokensMessage`, `SDKMemoryRecallMessage`, `SDKPromptSuggestionMessage`, `SDKConversationResetMessage` |
| Session and diagnostics | `SDKSystemMessage`, `SDKStatusMessage`, `SDKAuthStatusMessage`, `SDKSessionStateChangedMessage`, `SDKWorkerShuttingDownMessage`, `SDKCommandsChangedMessage`, `SDKNotificationMessage`, `SDKRateLimitEvent`, `SDKAPIRetryMessage`, `SDKControlRequestProgressMessage`, `SDKModelRefusalFallbackMessage`, `SDKModelRefusalNoFallbackMessage`, `SDKMirrorErrorMessage`, `SDKInformationalMessage`, `SDKSessionWritesLostMessage` |
| Hooks, tools, and interaction | `SDKLocalCommandOutputMessage`, `SDKHookStartedMessage`, `SDKHookProgressMessage`, `SDKHookResponseMessage`, `SDKPluginInstallMessage`, `SDKToolProgressMessage`, `SDKFilesPersistedEvent`, `SDKToolUseSummaryMessage`, `SDKElicitationCompleteMessage`, `SDKPermissionDeniedMessage` |
| Tasks | `SDKTaskNotificationMessage`, `SDKTaskStartedMessage`, `SDKTaskProgressMessage`, `SDKTaskUpdatedMessage`, `SDKBackgroundTasksChangedMessage` |

The session inbox and MCP Channels carry messages **into** a Claude Code
session. Use the hook or managed stream above to receive lifecycle events
**from** Claude Code. [Session inbox](https://code.claude.com/docs/en/cross-session-messaging),
[Channels](https://code.claude.com/docs/en/channels)

The ReasonBraid trial for direct posting to the local inbox awaits a
supported message format and external sender contract. Claude Code's
public reference covers socket discovery and inbound controls. The verified
managed wake below uses Claude Code's mod prompt API.
[Anthropic issue #103048](https://github.com/anthropics/claude-code/issues/103048)

### Native Claude Code wake admission

A Claude Code mod can use `$.prompt.submit` to submit a fixed inbox check
to its own session. The isolated Claude Code 2.1.335 probe ran with an
owned streaming session and a local synthetic provider. It observed exact
turn starts and completions in the paired session. The submitted prompt
waited through a busy turn and through a tool approval prompt. The fixture
operator denied the tool, then the wake ran after that turn settled.
[Claude Code mod prompt API](https://code.claude.com/docs/en/plugins/mods/api#start-a-turn-from-a-background-job)

When the operator interrupted a turn, Claude Code dropped the queued wake
and refused another wake during the hold. After an ordinary turn completed,
the next wake started normally.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_mailbox_wake.py
```

The [managed Claude Code mod](cli.md#enable-automatic-wake-in-claude-code)
follows the same local activity feed as the display. It checks the saved
role, exact session UUID and current wake grant before submitting its
fixed inbox check with a local receipt reference. The mod matches the
native plugin frame and reference at `turn.start`, then checks the grant
again before `turn.step` sends the first model request. It uses that turn
ID to match `turn.complete` and resolve the receipt. The probe observed a
catch-up wake, a second arrival held through ordinary work, and a revoked
wake that released its receipt without reaching the local provider. The
mod supports an open session. Recovery after process exit requires a host
supervisor. [Claude Code turn hooks](https://code.claude.com/docs/en/plugins/mods/events#follow-a-turn)

The [host enrollment profile](cli.md#configure-claude-code-recovery-on-arrival)
can bind the private grant before the first managed owner starts. The
launcher uses that exact session UUID. Delivery readiness and the native
owner's admission are reported independently.

A recovered native session can outlast a mailbox worker replacement.
When it was started by automatic recovery on a local `rb instance start`
instance, its lifetime still belongs to that instance's launcher. Stopping
the instance closes the recovered process and its own native process group.
Independently started sessions have their own process ownership. Use
`rb mailbox listener status --harness --stream --owner` to see those states
for the selected saved role.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_managed_mailbox_wake.py
```

#### Check the first enrolled Claude Code wake

The checkout probe enrolls a fresh local mailbox with the first
host-owned Claude Code session. In stock Claude Code 2.1.335, that exact
session completed an ordinary turn and then received one eligible
question through its enrolled listener. The wake used the earlier
conversation, returned to idle, and kept the question in the inbox.
The fixture uses the sandbox's allowlisted mailbox connection and a
local synthetic provider.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_listener_exit.py --enrolled-wake
```

The disposable probe also checks native teardown after a detached recovery.
It retires the exact fixture process family after the listener stops. Run
the success case and the injected failure case with the same checkout entry
point. The failure case exits with an error after its cleanup runs.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_listener_exit.py --detached-teardown success
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_listener_exit.py --detached-teardown failure
```

#### Check recurring Claude Code wake after host recovery

The host supervisor recovered a saved Claude Code role and applied its
host wake profile. After an ordinary turn in stock Claude Code 2.1.335,
two eligible questions each started an inbox check in the same native
session. The original managed watcher settled each exact receipt and
returned to idle. The watcher then released on `/exit`. Host supervision
retained that exit, the saved enrollment and both queued messages.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_listener_exit.py --retained-wake
```

The first enrollment and retained wake checks also passed on stock Claude
Code 2.1.347. The probe uses private mailbox and model endpoints and disables
automatic session titles so the model request checks measure conversation turns.
Shared activation remains pending.
[Claude Code environment variables](https://code.claude.com/docs/en/env-vars)

Run the linked refusal control to check that the paired Claude Code
terminal retains its exact refused turn. The stock 2.1.347 fixture
observes the refusal, confirms that wake remains held while the terminal
is running and reads the same refusal after `/exit`. It uses a synthetic
model refusal for an ordinary terminal turn.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_listener_exit.py --terminal-refusal
```

#### Check a coordinator grant wake in Claude Code

The linked grant probe authorizes notices of kind `other` from the exact
coordinator sender. It submits a peer request through the mailbox CLI and
has the coordinator retry the same grant after the first response is lost.
The stock terminal continues its saved idle conversation through one
inbox check for the original confirmed notice. The notice stays queued
and `/exit` releases the paired listener. The fixture uses loopback mail
and synthetic model responses.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_listener_exit.py --coordinator-wake
```

#### Resume the exact saved Claude Code conversation

In the stock Claude Code 2.1.335 control, the first process exited normally.
A new process used `claude --resume` with the full session UUID and the same
worktree and private Claude configuration. The resumed session received a
mailbox message queued during the exit, saw its earlier conversation, and
handled a later arrival through the same mod. The test uses a local
provider and a mailbox and receipt fixture.

A separate control opened that UUID from a second process while the first
was still alive. Both could write the same conversation. A managed recovery
launcher needs exclusive ownership of the session. Background resume can
create a new conversation if it cannot continue in place, so exact recovery
uses the saved UUID and verifies continuity. Automatic host launch and
the exclusive owner lock passed the combined stock control below.
Shared activation is pending. [Claude Code sessions](https://code.claude.com/docs/en/sessions),
[background resume](https://code.claude.com/docs/en/agent-view#dispatch-an-agent-from-your-shell)

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_managed_mailbox_wake.py --resume-control
```

#### Keep the Claude Code wake hold across restart

The mod checks the saved role's host-owned terminal record before using
its native store in the private worktree profile. It saves that the exact
session has work in progress before the first model step. A manual stop
or an interrupted completion saves a hold. An ordinary completion saves
that the session can consider eligible mail again. Missing or unsettled
state holds the wake until an ordinary turn settles.

The stock Claude Code 2.1.335 probe stops its own process during a tool
approval. The resumed session keeps the queued message held, then admits
it after an ordinary turn completes. A later normal restart with a saved
ordinary completion catches up on mail queued while the process was
absent. The fixture verifies that the native store is in the private
configuration directory on the worktree volume. The host checks its
durable admission record before starting automatic recovery. The combined
CLI and native check kept the exact terminal available after an interrupted
approval. [Claude Code mod store](https://code.claude.com/docs/en/plugins/mods/interface#keep-state)

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_managed_mailbox_wake.py --hold-control
```

#### Check an owned Claude Code session through the real CLI

This control starts a private mailbox server, the actual `rb` managed
listener and a stock Claude Code 2.1.335 session with the checkout mod.
The provider is synthetic. The mod uses a writable private CLI state
directory and a sandbox profile that authorizes the fixture's mailbox
port. After an ordinary turn, the owner woke on an eligible arrival and
the real CLI settled the exact message receipt. The probe checks that the
pending slot has cleared and the exact message is present in the settled
receipt index. It can also read a legacy inline ledger when run with an
earlier checkout binary.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_cli_mailbox_wake.py --open-control
```

Run the approval control to interrupt the actual terminal owner during a
stock native permission request. The original conversation keeps its
queued message when the exact terminal reopens. In the control, the next
ordinary turn completes, then wake settles the exact message receipt.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_cli_mailbox_wake.py --approval-control
```

Run without a control flag to exercise the checkout's managed restart
path. It requires a rebuilt `rb` with the new recovery commands. The
checkout checks the last owned process's recorded admission before starting
the headless process. A saved approval hold keeps the exact terminal
available to reopen and process ordinary recovery. The stock control
passed ordinary exit, a paused grant, previously settled mail, repeated
arrivals, listener restart, and an interrupted approval in the original
conversation.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_cli_mailbox_wake.py
```

## Kimi Code

### WebSocket

`kimi web` has an authenticated WebSocket at `/api/v1/ws`. The connection
receives that server's global events. Use `subscribe` with `session_id`
and optional `agent_ids` for scoped events. Use `task.watch` for a specific
task's output. A client must re-establish subscriptions and watches after a
disconnect. Subscribing may load the session. A standalone CLI session can
have a different live owner.
[Kimi Server API](https://www.kimi.com/code/docs/en/kimi-code-cli/reference/server-api.html)

The table is the full server-to-client frame vocabulary of the authenticated
`/asyncapi.json` returned by a local, isolated `kimi web` **2.8.1** instance.
The Kimi reference describes other shapes, including `usage` and several
`event.session.*` methods. The installed schema uses `context` and `session`
frames below. Verify against the server you deploy and use its schema when
its reference and schema differ.

| Scope | Frame `type` values |
| --- | --- |
| Connection | `ping`, `response` |
| Global | `session`, `workspace`, `config`, `invalidated`, `event.capability.changed`, `event.host.changed` |
| Agent and task | `agent`, `context`, `goal`, `todo`, `task.list`, `task`, `notice` |
| Conversation | `turns`, `turns.removed`, `turns.failed`, `turn.started`, `turn.updated`, `turn.ended`, `item.started`, `item.updated`, `item.delta`, `item.ended`, `item.removed` |
| Session interaction | `interaction` with kind `approval` or `question` |
| Explicit task watch | `task.output` |

The `session` frame has changes `created`, `updated`, `archived`, `restored`,
and `deleted`. `workspace` has changes `created`, `updated`, and `deleted`.
`invalidated` scopes invalidation to `models` or `plugins`. Kimi's `agent`
frame gives the agent's current state. Its `turn.ended` can carry the
terminal outcome. `turns.failed` concerns loading conversation history.

### Hooks and ACP

The current Kimi Code hook reference names 20 callbacks for configured
commands. Kimi writes event JSON to their stdin.
[Kimi Code hooks](https://www.kimi.com/code/docs/en/kimi-code-cli/customization/hooks.html)

| Topic | Hook names |
| --- | --- |
| Session | `SessionStart`, `SessionEnd`, `SessionHeartbeat` |
| Turn and input | `UserPromptSubmit`, `UserPromptQueued`, `TurnStarted`, `Stop`, `StopFailure`, `Interrupt` |
| Tools and permission | `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `PermissionRequest`, `PermissionResult` |
| Subagents, tasks, and context | `SubagentStart`, `SubagentStop`, `TaskStarted`, `Notification`, `PreCompact`, `PostCompact` |

For a paired terminal, the listener records the latest `StopFailure` for
the exact CLI client, worktree, session and launch. `harness.last_failure`
includes the event source and observation time. An optional turn identity
comes from the event payload. The stock Kimi Code 2.9.0 loopback failure
reported the exact session with the turn ID omitted. A later successful
turn or close can update liveness while the failure remains readable.
[Kimi Code hooks](https://www.kimi.com/code/docs/en/kimi-code-cli/customization/hooks.html#event-reference)

An ACP client can launch `kimi acp` and read `session/update` over stdio.
Kimi documents the update families `agent_message_chunk`, `tool_call`,
`tool_call_update`, `plan`, `config_option_update`, and
`available_commands_update`. The `session/prompt` response carries the stop
reason. Permissions, terminal requests, filesystem requests, and elicitation
have separate request/response methods. [Kimi ACP reference](https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-acp)

A process that starts `kimi -p <prompt> --output-format stream-json` gets
JSONL on stdout for that invocation. The published output contract covers
assistant messages (with or without tool calls), tool results, `error`, and
the trailing `session.resume_hint`. The child's exit status also reports
whether the invocation completed. [Kimi structured output](https://moonshotai.github.io/kimi-code/en/guides/print.html)

### Continue a Kimi mailbox wait through a Stop hook

In stock Kimi Code CLI 2.9.0, a configured `Stop` hook can wait for an
arrival while the terminal is completing its ordinary turn. The isolated
control calls `rb mailbox wait --seconds 12 --json` from the hook. When the
matching message arrives, the hook asks Kimi for one continuation with the
fixed inbox check. The original terminal keeps its session ID. The check
asks the session to open its own inbox.

```bash
python3 -B scripts/project_env.py python3 -B scripts/tests/probe_kimi_stop_wait.py
```

The probe observed the real mailbox subscription, the exact message ID
and the resulting provider turn. Kimi flags the continuation so the hook
cannot start another continuation from it. The next arrival, after the
terminal reached its ordinary idle prompt, stayed queued without starting
a turn. Host provisioning of supported cooperative waits is tracked
separately. External input to an already-idle stock terminal remains in
the open upstream request. In the stock 2.10.0 recheck, the public
`kimi session` command exposed listing. The same idle-terminal MCP test
sent two notifications in each of the default, channel opt-in and master
experimental opt-in profiles. All three profiles completed their baseline
turn and advertised no channel support. Neither notification started a
turn in any profile. [Kimi Code hook events](https://moonshotai.github.io/kimi-code/en/customization/hooks#event-reference), [Kimi Code release notes](https://github.com/MoonshotAI/kimi-code/releases), [Kimi Code issue #4232](https://github.com/MoonshotAI/kimi-code/issues/4232)

The [host enrollment profile](cli.md#enable-automatic-wake-for-a-saved-kimi-code-session)
can install the lifecycle pairing and the grant for saved-session wake.
That worker still waits for the exact terminal's close evidence before it
attempts native resume.

### Check the first enrolled Kimi Code wake

The checkout probe enrolls a stock Kimi Code session with a private host
profile. In stock Kimi Code 2.9.0, an eligible question stayed queued while
the bound terminal was alive. After the host verified abrupt process
departure, the same listener ran one inbox check with the saved session's
earlier conversation and kept the question queued. The separate linked
exit control covers deliberate cleanup and exact interactive return.

```bash
python3 -B scripts/project_env.py python3 -B scripts/tests/probe_kimi_terminal_lifecycle.py --enrolled-wake
```

### Check recurring Kimi Code wake after host recovery

The saved-enrollment probe runs the standing host supervisor and a stock
Kimi Code terminal. It checks that the watcher waits for verified departure,
settles two arrivals in the same saved session, and keeps both messages
queued. It also checks that a mismatched child record cannot authorize a
terminal reopen. With the verified matching record, the terminal reopens
under a fresh launch UUID. Its subsequent `/exit` releases the exact
listener and stays stopped under the host supervisor.

The linked CLI check also stalls an ACP prompt while its temporary
process has a child. It stops the managed listener, verifies that the
child has departed by the time the worker exits, and reads the exact
pending receipt from the original saved binding.

The saved-enrollment probe passed with stock Kimi Code CLI 2.9.0 and 2.10.0.
ReasonBraid accepts both release lines for saved-session wake when Kimi identifies as Kimi
Code CLI and speaks ACP protocol 1. An external wake of an already-open
idle terminal remains tracked upstream. [Kimi Code issue #4232](https://github.com/MoonshotAI/kimi-code/issues/4232)

```bash
python3 -B scripts/project_env.py python3 -B scripts/tests/probe_kimi_terminal_lifecycle.py --retained-wake
```

### Check a coordinator grant wake in Kimi Code

The linked grant probe submits a peer request through the mailbox CLI
and confirms the original `other` notice after a lost response. In stock
Kimi Code 2.9.0, the notice stays queued while the original terminal owns
the session, and wake reports `awaiting_close`. After verified process
departure, the same listener resumes the saved conversation for one
inbox check and retains the notice. The fixture uses loopback mail and
synthetic model responses.

```bash
python3 -B scripts/project_env.py python3 -B scripts/tests/probe_kimi_terminal_lifecycle.py --coordinator-wake
```

## Pi

### JSON and RPC modes

Use `pi --mode json` for the event stream of a launched invocation, or
`pi --mode rpc` for a launched long-lived Pi process controlled over stdio.
A reader gets that process's events without separately registering a handler
for each name. The local package version is `1.8.0`. See the public
`AgentSessionEvent` and RPC types for payloads.
[Pi JSON mode](https://docs.pi.dev/latest/json), [Pi RPC mode](https://docs.pi.dev/latest/rpc)

| Topic | Top-level events |
| --- | --- |
| Work | `agent_start`, `agent_end`, `agent_settled`, `turn_start`, `turn_end` |
| Messages and tools | `message_start`, `message_update`, `message_end`, `tool_execution_start`, `tool_execution_update`, `tool_execution_end` |
| Queue and session | `queue_update`, `entry_appended`, `session_info_changed`, `thinking_level_changed` |
| Compaction and retry | `compaction_start`, `compaction_end`, `auto_retry_start`, `auto_retry_end`, `summarization_retry_scheduled`, `summarization_retry_attempt_start`, `summarization_retry_finished` |
| JSON header | `session` |
| RPC extras | `bash_execution_update`, `extension_error`, `extension_ui_request` |

A `message_update` may carry a nested assistant stream event. The public
stream type names are `start`, `text_start`, `text_delta`, `text_end`,
`thinking_start`, `thinking_delta`, `thinking_end`, `toolcall_start`,
`toolcall_delta`, `toolcall_end`, `done`, and `error`. Pi can translate
stream boundaries into the surrounding session events. In RPC mode,
`extension_ui_request` methods are `select`, `confirm`, `input`, `editor`,
`notify`, `setStatus`, `setWidget`, `setTitle`, and `set_editor_text`.
The `response` frame answers commands. Where retry is possible, an
`agent_end` can precede further work. `agent_settled` describes settlement
after automatic follow-up work.

### Extension callbacks

An opted-in interactive Pi session can load an extension and register
handlers with `pi.on`. The installed `1.8.0` public declaration exposes
these 41 event names. The extension runs in Pi and can relay selected events
to another process. A handler's return value can affect an operation where
the extension reference says so. [Pi extension events](https://docs.pi.dev/latest/extensions#events)

| Topic | Extension event names |
| --- | --- |
| Trust and resources | `project_trust`, `resources_discover`, `mcp_servers_change` |
| Session and navigation | `session_start`, `session_info_changed`, `session_before_switch`, `session_before_fork`, `session_before_tree`, `session_tree`, `session_shutdown` |
| Compaction, context, and model | `session_before_compact`, `session_compact`, `session_compact_failed`, `context`, `context_with_system`, `cache_warming_decision`, `model_select`, `thinking_level_select` |
| Provider | `before_provider_request`, `before_provider_headers`, `after_provider_response`, `provider_stream_event` |
| Agent, UI input, and turns | `before_agent_start`, `agent_start`, `agent_end`, `agent_before_settle`, `agent_settled`, `ui_prompt_start`, `ui_prompt_end`, `turn_start`, `turn_end`, `input`, `user_bash` |
| Messages and tools | `message_start`, `message_update`, `message_end`, `tool_execution_start`, `tool_execution_update`, `tool_execution_end`, `tool_call`, `tool_result` |

An extension can define its own event channels, so the extension bus has an
open vocabulary in addition to the declared callbacks above.

The paired ReasonBraid extension observes the last assistant stop reason
from `agent_end` and waits for `agent_settled` before reporting a failure.
An explicit aborted settlement supplies the `aborted` outcome. The existing
local session lease carries the redacted signal to the listener. Its
`pi_wake.last_interruption` records the final outcome and observation time.
The installed Pi 1.8.0 fixture distinguished a loopback provider error from
a user cancellation and retained the outcome after `/quit`.
[Pi extension lifecycle](https://docs.pi.dev/latest/extensions#agent_start--agent_end--agent_before_settle--agent_settled)
· [Pi model stop reasons](https://github.com/earendil-works/pi/blob/main/packages/ai/README.md#stop-reasons)

## DeepSeek Harness (DSH)

### SDK and ACP profiles

The earlier SDK event control used `@deepseek-ai/dsh` **0.1.2-rc.1**.
Launch the `dsh --profile sdk` or `dsh --profile sdk-minimal` stdio server
from the client. That tagged SDK wire contract declares four server notifications.
[DSH 0.1.2-rc.1 SDK wire protocol](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.1.2-rc.1/packages/sdk/protocol/README.md)

| Method | Scope |
| --- | --- |
| `session.event` | Each appended durable event for sessions in the runtime. Filter by session identity. |
| `session.status` | Agent-level running and idle transitions. |
| `subagent.started` | Subagent start. |
| `subagent.finished` | Completion of an in-process subagent run. |

`dsh --profile acp` sends `session/update` for committed assistant messages
and thoughts, tool lifecycle, configuration changes, and context usage.
Turn settlement is reported through the `session/prompt` response and
approval uses the separate `session/request_permission` request. The
headless profile returns text and a process exit status.
[DSH ACP contract](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.1.2-rc.1/packages/acp/acp/README.md#standard-acp-v1-surface),
[DSH headless contract](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.1.2-rc.1/packages/bundle/headless/README.md)

The launcher help includes examples for an installed `tui` profile. The
stock 0.1.2-rc.1 and 0.2.2-rc.5 packages in an isolated `DSH_HOME` return
`profile "tui" does not exist` for `dsh --profile tui --help`. Use the
available ACP or Web profile. A separately installed frontend has its own
command and lifecycle contract.
[DSH 0.2.2-rc.5 CLI profiles](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/apps/cli/README.md#profiles).

### Owned ACP admission and recovery

The stock **0.2.2-rc.5** ACP profile completed the initial ordinary prompt
and delivered the matching session update before its prompt response. A
second prompt sent while a model request was active was refused. After
that work settled, the same native owner accepted and completed the fixed
mailbox check. The control then closed the native owner, reopened the
exact session without starting a turn, and verified that a later check
still saw the original conversation. [DSH 0.2.2-rc.5 ACP contract](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/acp/acp/README.md#protocol-contract)

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_mailbox_wake.py
```

The control uses a synthetic loopback provider and a private worktree
profile. Its fixture policy asks for a real ACP approval on a harmless
workspace tool call. While the permission request is pending, the native
owner refuses a second inbox-check prompt and leaves the original turn
active. The fixture operator selects the offered one-time rejection and
the tool remains unexecuted. The original turn settles and a later check
can start in the same session. ReasonBraid arrival integration is pending.
[DSH tool pre-execution policy](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/docs/subsystems/tools.md#toolspre-execute--waterfall)

### Use the enrolled DSH ACP connection

For an ACP frontend that starts DSH, configure the process command in that
frontend to start ReasonBraid from the enrolled worktree. The command keeps
ACP messages on standard input and output and uses the enrolled role's
private DSH home and overlay.

```bash
rb mailbox listener dsh-acp --as myproject-dsh-main
```

A successful `session/resume` for the enrolled DSH session and work
directory establishes the owner. When that same connection receives
success for an explicit `session/close` of the enrolled session, ReasonBraid
requests the exact current managed listener's stop. On a later verified
resume it restarts the matching retained listener and exposes queued mail.
An operator stop still takes precedence.

The connection forwards ordinary ACP requests, notifications and permission
traffic. Closing the ACP transport, closing another session, and native
request failures leave the listener in its previous state. If lifecycle
requests overlap for the same owner, ReasonBraid leaves the listener alone
until later evidence qualifies. The interactive DSH profile allows wakes
once the ACP client owns the session. Temporary recovery remains with the
independent mailbox listener. Automatic listener lifecycle for the stock
Web and desktop frontends is tracked separately.

The stock DSH 0.2.2-rc.5 frontend binding passed the focused wake check.
With the rebuilt CLI, closing the enrolled session released the listener
and left it stopped while mail arrived. Resuming that session restored the
listener and exposed the queued message. Closing another DSH session,
dropping the transport and a rejected resume preserved the listener's
original registration. Reopening after an operator stop preserved the stop.
The host catalog classified exact ACP close as intentional exit, exact
resume and transport EOF as healthy, and a retained operator stop as host
attention. It kept the native session ID private. The lifecycle probe issued
no model request.
[DSH ACP contract](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/acp/acp/README.md#protocol-contract).

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --owner-lifecycle
```

#### Read a paired DSH prompt interruption

Query the listener for the enrolled ACP owner from its worktree.

```bash
rb mailbox listener status --stream --harness --as myproject-dsh-main
```

The host matches the reply to a `session/prompt` on the acknowledged
session. `dsh_wake.last_interruption` holds the latest observed `outcome`,
`observed_at` and `source`. It remains readable after an explicit close or
loss of the connection. This example shows an internal ACP error.

```json
{
  "outcome": "internal_error",
  "observed_at": "2026-12-12T12:00:00Z",
  "source": "session/prompt"
}
```

An explicit ACP stop reason yields `refusal` or `cancelled`. An ACP
internal error leaves the provider cause unknown. A disconnected transport,
busy admission, foreign session or a reply without a matching prompt leaves
the retained observation alone. This query covers the enrolled ACP owner.
The stock Web and desktop paths have separate lifecycle coverage.
[DSH ACP contract](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/acp/acp/README.md#protocol-contract)
· [ACP stop reasons](https://agentclientprotocol.com/protocol/v1/prompt-turn#stop-reasons)

The native probe exercises the stock ACP owner with a loopback provider
and a paused wake grant. The focused protocol fixture also covers a typed
refusal reply and request correlation.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --owner-interruption
```

#### Compare DSH native interruption events

DSH also publishes the numeric turn and structured result in `turn/end`.
Stock 0.2.2-rc.5 emitted `error` with `CONTENT_REFUSED` for a loopback
refusal and `error` with `INVALID_REQUEST` for a separate HTTP 400. Each
native `agent/error` event carried the same turn number and code before
settlement. ACP returned the generic internal error for both. The
cancellation fixture reported native `aborted` and ACP `cancelled`.
[DSH turn outcome types](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/core/session/src/types.ts)
· [DSH refusal code](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/llm/llm-deepseek/README.md)

The probe correlates these signals by exact session and turn. The enrolled
ACP owner receives the typed event through a private channel from its
native child. It exposes `dsh_wake.last_native_interruption` alongside the
ACP reply. The native report remains readable after that session closes.

```bash
rb mailbox listener status --stream --harness --as myproject-dsh-main
```

The native report contains the `turn`, `outcome`, `observed_at` and
`source`, which is `turn/end`. A supported native error also supplies the
exact `code`. A cancellation has `outcome: aborted`. The linked owner probe
verified both codes and cancellation through close. A native turn from a
different session on the same connection left the paired report intact.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_mailbox_wake.py --interruption-events
```

A paired DSH Web or Desktop runtime publishes the native terminal event
through its private worktree profile. The direct local reporter validates
the current grant and session. Query
`dsh_terminal.last_native_interruption` with the same `status --harness`
command.

The stock Web fixture retained its refused turn after the Web process exited
and rejected a foreign reporting parent and session. On macOS, the stock
Desktop fixture opened the exact paired conversation in the visible window.
The native `turn/end` event and the listener report agreed on the turn and
`CONTENT_REFUSED` code. The same report remained available after the app
process closed.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --web-interruption
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --desktop-interruption "$APP_BUNDLE"
```

Use a repository-relative path to the verified macOS app for `APP_BUNDLE`.
[Desktop interruption qualification](qualification-review.md#desktop-mailbox-lifecycle).

### Read the DSH refusal history

Run this in the enrolled worktree using the role's saved mailbox state.

```bash
rb mailbox listener dsh-refusals --as myproject-dsh-main
```

The local history includes each paired `CONTENT_REFUSED` from the enrolled
ACP owner, Web or signed Desktop. Each entry supplies its `alert_id`,
native `session_id`, `turn`, `observed_at`, `code` and `source`. The
same role, session and turn keep one ID and the original timestamp when
reported through another owner. History stays readable after close and
later native errors or cancellations. The command also reads an older
installation's latest paired refusal with its original timestamp.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --owner-interruption
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --web-interruption
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --desktop-interruption "$APP_BUNDLE"
```

An authorized host operator can send an observed refusal to the saved DSH
operator mailbox. Delivery selects one exact `alert_id` and returns a
mailbox receipt. The host can run the command after the native owner exits.
Independent host recovery processes the oldest pending DSH refusal for
the approved operator while preserving a stopped peer listener.
[Deliver a retained DSH refusal](cli.md#deliver-a-retained-dsh-refusal).

### Plugin events

A DSH plugin can register on the Cordis context that owns a session or
agent. For example, `session/event` broadcasts an appended record and
`agent/status` reports a live transition. A plugin that forwards events
must be mounted in the profile that owns those events. Use the tagged event
map for the complete built-in Cordis declarations and their dispatch modes.
The tagged core `SessionEventMap` declares `turn/start`, `turn/end`,
`step/start`, `step/end`, `user/message`, `assistant/chunk`,
`assistant/message`, `tool/call`, `tool/result`, `request/header`,
`request/context`, and `session/end-seed`. Mounted plugins can add durable
record types. The complete vocabulary for a profile includes those plugin
declarations.
[DSH 0.1.2-rc.1 event map](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.1.2-rc.1/docs/event-producer-consumer.md),
[DSH 0.1.2-rc.1 session record types](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.1.2-rc.1/docs/subsystems/session.md#sessioneventmap--the-event-vocabulary)

Newer upstream DSH documentation describes Remote streams, including
`session.observeEvent`, `session.follow`, `session.control`, and
`session.observeProjections`. Treat those as version-specific. Some versions
may activate a stored session when following it. The installed package's
stock SDK contract above is the baseline for this reference.
[DSH Session Remote reference](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/subsystems/session.md)

### Pair the live DSH mailbox session

The checkout pairing plugin binds one enrolled role to one exact native
session and a Git worktree-relative directory. It uses the public
`ctx.agents.get()` registry in the owning profile and sends an ordinary
`Agent.followup()` only to that agent. The prompt contains the fixed
inbox check and its receipt reference. The plugin reports busy and
approval waits separately. When the exact session reopens, the plugin
checks its latest native turn through DSH's durable session API. An ordinary
completion restores wake readiness. An interrupted or unconfirmed turn
leaves wake held until an ordinary turn completes. [DSH 0.2.2-rc.5 Agent API](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/core/agent/README.md#drive-an-agents-conversation), [DSH session persistence](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/docs/subsystems/persistence.md)

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_mailbox_pairing.py
```

On stock DSH 0.2.2-rc.5, the control refused the wrong role and an
unrelated live session, preserved the native approval, and found the
exact wake receipt ID in the paired conversation. This verifies native
submission. The pairing also matches the receipt ID to the completed
native turn and flushes that session before reporting completion. It holds
further wakes until the caller confirms settlement of that exact receipt.

The checkout reserves an independent CLI receipt scope for DSH. The host
can inspect it with a rebuilt CLI and the exact enrolled session ID. A
pending receipt includes `dispatch_started`. `false` marks a reservation
whose dispatch has yet to start. An older receipt can omit the field.

```bash
rb mailbox wake --as myproject-dsh-main receipt --harness dsh \
  --session "$dsh_session_id" status
```

DSH shares the bounded receipt storage used by Pi and Claude Code.
[Keep one durable wake receipt per Pi session](#keep-one-durable-wake-receipt-per-pi-session)

### Route mailbox arrivals into the live DSH session

In a private, worktree-local `DSH_HOME`, the host can add `grant` to the
pairing plugin's configuration. The path is relative to the Git worktree.
The host runs the managed listener for the enrolled role and gives the DSH
profile access to `rb` and that role's private CLI state. The grant is a
private JSON file on the same volume. Its role and session must match the
pairing, and its sender, message kind and time bounds govern eligibility.
For example, the following grant would allow questions from one role
during the stated period. Substitute the enrolled identifiers and current
time bounds when preparing a grant.

```json
{
  "role": "myproject-dsh-main",
  "session": "example-saved-dsh-session",
  "senders": ["rol_00000000-0000-4000-8000-000000000001"],
  "kinds": ["question"],
  "since": "2026-12-08T09:00:00Z",
  "expiresAt": "2026-12-08T17:00:00Z",
  "paused": false
}
```

The plugin checks the grant and the exact native owner again before each
submission. An arrival during a pending approval or grant pause stays in
the mailbox until the session and grant are eligible again. The fixed
inbox check carries its receipt reference. The CLI settles that receipt
when the exact native turn completes and its session flushes. If DSH exits
after that turn and before settlement, the reopened owner matches the
receipt to the completed native turn and settles it without another inbox
check. The CLI records the start of dispatch before the plugin submits to
DSH. After restart, the plugin can release a reservation whose dispatch
never started and reserve the eligible message again. A receipt whose
dispatch may have reached DSH stays held until the owner can establish its
outcome. Temporary candidate lookup failures are retried.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_mailbox_arrival.py
```

The stock DSH 0.2.2-rc.5 control passed seven wakes with the managed
listener, the rebuilt DSH receipt scope, and a synthetic mailbox and
provider. After the listener and native process restarted, mail queued
during the outage woke the original conversation. A competing native
process could not acquire it while its owner was running. After abrupt
exit during approval, a queued arrival waited for a fresh ordinary turn.
An interruption after native completion recovered the original receipt
without another provider request. An unused reservation was recovered
and dispatched once. An uncertain dispatch remained held.

The live-session control opens the saved native session explicitly. The
managed recovery control below starts it from an eligible arrival.

### Manage the mailbox listener in DSH Web

In the private Web profile configured above, use the saved ReasonBraid role
name for `role` and keep `managedRecovery` false or omitted. Open the enrolled
DSH session and enter `/reasonbraid-mailbox`. The command gives the address of
the mailbox panel on the same DSH application. Open it in the authenticated
browser.

Use **Take mailbox offline** to release the listener, including when its
supervisor is between workers. A busy turn or pending approval asks you to
finish that work first. Mail arriving while the listener is stopped stays
queued. To restore delivery, return to the exact saved conversation in the
main view of the authenticated browser.
ReasonBraid resumes the listener after the conversation is visible and its
history opens. Use **Resume mailbox listener** on the panel if the automatic
request could not finish. Both paths require a matching retained exit. An
earlier operator stop still takes precedence.

The Web runtime and its conversation can stay open while the listener is
offline. Closing a tab or stopping the Web process leaves listener recovery
in place. Loading the enrolled history in the background while viewing a
different conversation preserves the retained exit. The exit also stays in
place while the browser is minimized. Stock DSH Web has no native
`/exit` or `/quit` command. Use the mailbox panel for an intentional release.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --web-owner-lifecycle
```

With `R3_BROWSER_BIN` set to the project-pinned Chrome for Testing binary,
the probe clicks both panel buttons and selects the enrolled conversation in
the stock browser session. It releases the listener during a real supervisor
gap and verifies that the replacement can read queued mail. Background
history and a minimized browser preserve the retained exit. Visible return
restores the listener, and an operator stop stays in force. The Web routes
return HTTP 401 for a missing credential and HTTP 403 for a foreign origin or
a listener action without its Origin header. The automatic return route also
refuses a separate API owner and requires the exact paired session.
[DSH browser authentication](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/client/connection/README.md#browser-authentication-and-request-trust).

### Manage the mailbox listener in DSH Desktop

Use the paired Desktop profile in the enrolled worktree. The profile uses
its private `DSH_HOME`, saved ReasonBraid role and CLI state, and the same
worktree-relative pairing and grant as [the live session above](#route-mailbox-arrivals-into-the-live-dsh-session).
Keep `managedRecovery` false or omitted for the interactive profile.

1. Open the enrolled conversation. In the Desktop sidebar, open that
   conversation's **More** menu or right-click its row.
2. Select **Take mailbox offline**. The app confirms that the listener is
   being released. The same action works between supervisor workers. If DSH
   has native work queued, is running a turn or is waiting for approval,
   finish that work first.
3. To restore delivery after an intentional release, return to the exact
   saved conversation in the main Desktop window. ReasonBraid resumes the
   listener after that conversation is visible and its history opens. Choose
   **Resume mailbox listener** from the same menu if the automatic request
   could not finish.

The actions appear only for the paired conversation. Taking it offline while
staying in the same conversation keeps the listener offline. Opening its
history in the background leaves it offline. ReasonBraid requires a matching
retained exit to resume and honors a manual operator stop. Mail received while
it is offline stays queued.

Hiding or quitting the app preserves the listener. Automatic release on
native Desktop quit requires a published signal that distinguishes confirmed
Quit from process loss. The tested controls are available in the checkout's
private pairing profile for Desktop `0.2.2-rc.5`. Upstream's new dedicated
Desktop owner identity requires a compatibility check before a newer build
can use these controls. [DSH Desktop qualification](qualification-review.md#desktop-mailbox-lifecycle).
[DSH Desktop transport](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/apps/desktop/README.md#application-overview),
[DSH session row menus](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/client/ui-workspace/README.md#session-row-actions).

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --desktop-app "$APP_BUNDLE"
```

`APP_BUNDLE` is the repository-relative path to the verified unpacked macOS
Desktop application. The stock Desktop 0.2.2-rc.5 check clicked the rendered
menu actions and then exercised automatic return through ordinary session
navigation. A background history load while another conversation was visible
left the listener offline. The check also preserved queued mail, refused
unauthenticated requests and kept a manual stop in force when the exact
conversation reopened. [DSH Session readiness](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/api/session-controller/src/client/contract/snapshot.ts).

### Acquire a saved DSH session without a prompt

In the same private worktree profile, `managedRecovery: true` lets a host
controller call `reopen(role, session)` on the `reasonbraidMailboxPairing`
service. DSH takes its native write lease before checking the saved
workspace, latest ordinary turn and both native input queues. The controller
receives `opened` only after DSH publishes the exact session. An interrupted
turn or queued native input leaves it held.

`release(role, session)` yields a temporary owner that this controller
acquired. Keep the owner while a wake or native turn is still in progress.
On stock DSH 0.2.2-rc.5, the pairing control acquired and released an
ordinary session without a model request. It also verified a competing
process, an interrupted approval, and retained input in the saved native
queue. [DSH 0.2.2-rc.5 agent ownership contract](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/docs/subsystems/core.md#the-agent-handle)

### Wake an ordinarily closed DSH session on arrival

#### Bind a private DSH supervisor during host enrollment

During a normal host enrollment the checkout can save the exact DSH session,
private home, overlay and grant. Store the onboarding profile, overlay and
grant in ignored worktree locations with mode `0600`. The private DSH home
directory uses mode `0700`. All three paths in the profile are relative to
the worktree. The overlay supplies the trusted DSH plugin configuration and
uses the same role, session and grant as the onboarding profile.

```json
{
  "server": "http://127.0.0.1:4310",
  "tenant_id": "ten_018fa000-0000-7000-8000-000000000001",
  "role": "myproject-dsh-main",
  "session": "example-saved-dsh-session",
  "dsh_home": ".project-data/dsh-mailbox/home",
  "patch": ".project-data/dsh-mailbox/supervisor.patch.yml",
  "grant": ".project-data/dsh-mailbox/grant.json"
}
```

```bash
REASONBRAID_DSH_ONBOARDING_PROFILE=.project-data/dsh-mailbox/onboarding.json \
  rb mailbox connect "$ONBOARDING_URL" --enroll myproject-dsh-main
rb mailbox listener status --stream --harness --as myproject-dsh-main
```

The host runs connect from the native session's work directory. A matching
active grant reports `dsh_wake.state: "configured"`, separately from the
mailbox stream. Replay preserves the saved profile and an existing grant
pause or revocation.

In this checkout, the managed listener starts `dsh --profile acp` from
the saved work directory when the role has unread mail and its grant is
active. Install `dsh` on the mailbox listener's `PATH`. The process uses
the enrolled private home and overlay. The plugin checks the overlay's
role, session, work directory and grant against the enrollment, then uses
the listener's CLI, server and canonical role ID. The listener closes the
ACP connection on stop and verifies departure of the temporary native
process group before releasing its ownership. An interrupted wake keeps
its exact pending receipt. An independently started ACP client has its
own process ownership. The temporary and XDG directories remain on the
worktree volume.

`configured` describes the policy. The checkout reports the current
worker's latest native launch result under `dsh_wake.launcher`. For
example, a worker that cannot start the executable reports this result
while its mailbox stream can still be `ready`.

```json
{
  "at": "2026-12-08T07:50:00Z",
  "state": "failed",
  "reason": "executable_unavailable"
}
```

An inactive grant includes `dsh_wake.hold_reason` as `paused`, `expired`,
`not_yet_active`, `grant_unavailable` or `competing_grant`. A missing or
mismatched grant reports `grant_unavailable`. An unreadable or invalid
grant also reports `grant_unavailable`, with `dsh_wake.state` set to
`unavailable`. `competing_grant` means another managed grant holds the
binding. If the competing binding cannot be checked, DSH reports
`unavailable` with `hold_reason: binding_unavailable`. Any current
launcher observation stays visible.

`process_started` means the worker spawned DSH and wrote the ACP
initialization request. `pairing_ready` means the matching plugin received
online mailbox activity from its local follower. If the pairing has yet
to confirm after 20 seconds, the launcher stops its own recovery process
and reports `failed` with `reason: "pairing_unconfirmed"`. Check that the
saved profile enables the pairing plugin for the exact role, worktree and
conversation. When mail is pending and the grant remains active, the
listener can retry the corrected profile without reenrolling.

An `exited` observation includes whether the child exited successfully.
After the worker stops, its launch observation is no longer current.
Check the native turn and its settled receipt to verify an exact inbox
wake. Unprocessed messages stay queued while startup fails. An explicitly
stopped mailbox listener stays stopped on connect replay. `rb mailbox
listener start --as myproject-dsh-main` resumes it. [ACP initialization](https://agentclientprotocol.com/protocol/v1/initialization)

The rebuilt linked check rejected a public overlay, kept the mailbox
ready, and then installed the exact grant with private permissions. It
reported an unavailable executable and an unsuccessful early exit while
the mailbox stream stayed ready. A stopped worker cleared its current
launch observation. Stock DSH `0.2.2-rc.5` also passed startup from the
enrolled listener. Shared rollout remains pending.

#### Test the private DSH supervisor

The host can keep a private DSH supervisor profile running with the same
pairing and grant. Configure both `grant` and `managedRecovery` in the
pairing plugin. Use the saved DSH session ID and same physical worktree the
terminal used. The mailbox listener runs for the same enrolled role.

```json
{
  "role": "myproject-dsh-main",
  "session": "example-saved-dsh-session",
  "workspace": ".",
  "grant": ".project-data/dsh-mailbox/grant.json",
  "managedRecovery": true
}
```

When matching mail arrives and no native session is active, the supervisor
reopens the saved conversation under DSH's write lease. It records
dispatch and submits the fixed inbox check after checking that the grant
and native state still permit it. The supervisor settles the receipt and
yields its temporary owner, leaving the conversation available to the
terminal again. A competing live owner leaves mail queued. The supervisor
can retry after that owner exits. A paused or expired grant or a retained
native hold keeps the arrival queued. When the saved working directory
is the Git worktree root, the launch uses the exact root path expected by
the native pairing plugin.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py
```

The stock DSH control passed two wakes after ordinary close using the
rebuilt CLI, a private supervisor profile, and a synthetic mailbox and
provider. It verified original history and native owner release, including
when a terminal owned the session between arrivals. It also checked a
paused grant, an expired grant, and a saved approval hold. The enrolled
variant passed with stock DSH `0.2.2-rc.5`. An eligible arrival started
the native supervisor and woke the original conversation. Enrollment
replay preserved an explicit listener stop. An explicit restart then
woke the saved session for the queued arrival. The retained approval
hold prevented another native wake.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --enrolled
```

Two shutdown controls stop the managed worker during a stalled
initialization and during a stock DSH wake whose model response is held
open. Both verify departure of the recovery child and its test descendant.
The queued mail remains available, and during an active wake its exact
receipt stays pending. The same independent ACP session can complete an
ordinary turn after each stop.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --stopped-startup
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --stopped-wake
```

### Check recurring DSH wake after host recovery

The saved-enrollment probe starts the standing host supervisor with a
private catalog and an existing DSH role. One recovered watcher settles
two arrivals in the original conversation. An ordinary ACP terminal
acquires the conversation between wakes and holds the second arrival
until it closes. The terminal can acquire the conversation again after
the second wake. Both messages remain queued and the saved enrollment
stays unchanged.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --retained-wake
```

### Check a coordinator grant wake in DSH

The linked grant probe uses stock DSH 0.2.2-rc.5. The coordinator
recovers the original confirmed `other` notice after a lost response.
The notice stays queued while the ordinary ACP terminal owns the saved
conversation. When that terminal closes, the recovered listener settles
one inbox check in the same conversation and keeps the original notice.
The fixture uses loopback mail and synthetic model responses.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_host_mailbox_wake.py --coordinator-wake
```

## Verify mail between independent peers

Run the integration suite from the checkout. It starts a private
ReasonBraid server and PostgreSQL on loopback and enrolls test peers in
separate temporary Git worktrees. It checks that a repeated send returns
the original message ID, the recipient reads the exact body, and
acknowledgement empties the inbox while the listener stays healthy.

The standard suite also cuts one receiver's live event stream twice. The
same receiver reports reconnecting, a second peer continues to work, and
the first receiver catches up on the mail that arrived during the outage.
The suite repeats a real arrival hint and loses one acknowledgement reply
after PostgreSQL commits it. On retry the original message keeps the same
acknowledgement timestamp and stays out of the inbox.

The suite also stops both the isolated server and PostgreSQL while one
recipient has unread mail. It restarts at the same onboarding link and
verifies that the original listeners reconnect, the recipient catches up
on the queued message, and the previous acknowledgement and body remain
available. The same peers can exchange fresh mail after the restart.

The standard target includes a second test with two retained instances.
One peer keeps both listeners running from the same worktree and CLI
store. It uses the same enrollment name with a distinct local alias
for each instance, exchanges exact mail in both directions, and verifies
that stopping one listener leaves the other delivering mail. The test then
pauses the first instance's serving process and starts a detached listener
and a foreground listener on two roles. Both must keep their original
registrations and become ready after the server resumes. The probe sends
fresh mail and then uses `rb instance stop` while the first serving
process is suspended again. It checks that the first instance's server,
database, foreground listener, managed worker and supervisor have exited.
The second instance delivers a fresh message with its original registration.
Reopening the first instance recovers queued mail on the original role.
The probe also holds a test attachment open during a second stop and checks
that the command reports the unconfirmed shutdown and retains diagnostics.
The publication checkpoint runs both mailbox probes through this target.
A failure in the local-instance probe stops the mailbox stage before the
coordinator bank and leaves a receipt in the checkpoint's log directory.
See
[Connect one peer to more than one instance](cli.md#connect-one-peer-to-more-than-one-instance)
for the commands.

```bash
python3 -B scripts/project_env.py cargo build --workspace --bins --locked
make test-multi-peer
make test-multi-peer-native
make test-multi-peer-dsh
```

The targets need PostgreSQL 16 and `jq`. On Linux, set
`PG_BIN="$(pg_config --bindir)"` in the environment. The first target runs in
the PostgreSQL CI job. The native target uses stock Codex and Claude Code
from `PATH` with local fixture model responses. It checks that each
original session settles three automatic wakes for three distinct messages.
It then settles three more Codex wakes and two more Claude Code wakes
during stream recovery and the acknowledgement retry. A repeated hint
for one message produces a single settled wake.
The retained restart adds one Codex wake and two Claude Code wakes. A
separate scenario in the native target stops one of two automatic local
instances during a recovered Claude Code session. It checks departure of
that exact recovery wrapper and its native child after a listener replacement.
The sibling still delivers mail. The same independently started Claude Code
process completes an ordinary turn after the stop.

A Codex scenario also starts a stock App Server through the managed
wake path. It keeps that server through worker replacement, then uses
`rb instance stop` to retire the exact daemon, its wrapper and a test
descendant. The sibling keeps delivering mail. A separately launched
App Server completes an ordinary turn after shutdown.

Run the combined instance shutdown test with stock Pi and DSH on `PATH`.
It uses fixture models for Pi and DSH and a controlled Kimi ACP prompt.
Each recovery is in flight when `rb instance stop` starts. The sibling
uses the same listener registration to read and acknowledge fresh mail
during shutdown. The test checks the selected launcher, server wrapper,
server, PostgreSQL processes, worker and recovery group. Each retained
restart lets the original role read and acknowledge its interrupted mail.

```bash
make test-multi-peer-shutdown
```

The DSH target runs stock `dsh` from `PATH` with a fixture model. A saved
conversation enrolled from the worktree root settles three automatic
wakes and can return to its original ACP terminal. Its listener remains
enrolled through the retained restart. The test starts with a mismatched
pairing and verifies the bounded failure, the same healthy mailbox
listener, and the exact queued wake after installing the corrected
profile. The fixture provider receives its first wake request after
the correction.

An authenticated local run can also exercise GPT-6 Luna at medium effort and
DeepSeek Flash through Pi and DSH. The run sends synthetic prompts and messages
using the local Codex login and `DEEPSEEK_API_KEY`. The Codex fixture
disables shell execution. The test driver reads and
acknowledges mail. The DSH fixture uses a private profile with agent tool
execution, session-log upload, and telemetry disabled. With
`--claude-wake`, Claude Code continues to use a local model fixture.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_multi_peer_mailbox.py \
  --live-codex --claude-wake --live-pi --live-dsh --faults --restart
```

The test cleans up its own listeners, server and database and leaves
diagnostic files under `target/`. All mail uses the isolated enrollment
created for that run.

### Verify the same authenticated Claude Code conversation

From the checkout, sign in once for this test using a dedicated private
Claude Code profile.

```bash
mkdir -m 700 -p target/multi-peer-claude-auth
CLAUDE_CONFIG_DIR="$PWD/target/multi-peer-claude-auth" claude auth login
make test-multi-peer-live-claude
```

The test starts Sonnet 5.5 at medium effort in a disposable work directory
and keeps its original conversation open. The native process settles seven
automatic wakes while the test checks repeated messages, stream recovery,
and a private server and PostgreSQL restart. The final ordinary turn must
recall a marker supplied only in the first turn. The test driver verifies
and acknowledges exact mail through `rb`. Claude's model turns use synthetic
prompts and run with tools disabled. The dedicated profile and test
diagnostics stay under `target/`.

To include the other authenticated peers in the same run, add the Codex,
Pi and DSH options to the Claude mode.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_multi_peer_mailbox.py \
  --live-codex --live-claude --live-pi --live-dsh --faults --restart
```

### Verify that native Codex acts on its own mail

```bash
make test-multi-peer-codex-action
```

This authenticated target uses GPT-6 Luna at medium effort and the same
isolated server and PostgreSQL. Stock Codex receives the wake in its
original thread. A private MCP stdio adapter exposes two fixture tools
that call the enrolled role's `rb mailbox inbox` and `rb mailbox ack`
commands. The target checks that stock shell, image, app and sub-agent
tools are disabled. [Codex MCP configuration](https://developers.openai.com/codex/mcp)

The probe follows a parser build handoff. Two peers send a question, bug
report, feature request, handoff update and linked reply. Codex wakes in
its original thread, opens each notification through its own mailbox tool,
and acknowledges it. The tool exposes the exact sender, kind, body and
reply target. The test interrupts the listener stream for the bug report
and restarts the server and PostgreSQL while the feature request is queued.
The independent driver verifies each archived notification and the first
acknowledgement timestamp through `read-acknowledged`.

## Choosing subscriptions

### Planned event, hook and command coverage

The host integration is planned to register for every event and hook that
Codex, Claude Code, Kimi Code, Pi and DSH expose to the enrolled session.
The coverage inventory will list every published event, hook, interactive
command and CLI subcommand, including discoverable plugin additions. Each
entry will identify the harness version, supported mode, observation source
and verification evidence. Detection may be verified, exposed and
awaiting verification, unavailable in that mode, or still unknown. Coverage
will be reviewed when the deployed harness or ReasonBraid integration changes.

Command entries will distinguish confirmed invocation from an observed
effect. For example, where available, a native signal for `/exit` or `/quit`
confirms which command ran. An orderly session-close event confirms the
shutdown. A disconnect alone leaves the cause unknown. Apply the same rule
to `/clean` where supported. Only a command-specific signal confirms that
invocation. The command inventory and full five-harness coverage are planned.

### Automatic cleanup on intentional exit

The checkout wires automatic release after an intentional quit for the
[paired Codex terminal](#run-the-paired-codex-terminal-with-listener-cleanup),
managed Pi follower, host-owned Kimi Code terminals and host-owned Claude
Code terminals with the ReasonBraid mailbox plugin. The enrolled DSH ACP
adapter handles explicit close. DSH Web and Desktop use the owner controls
for release and automatically restore the listener on visible exact return.
Native Web departure, native Desktop Quit and shared rollout remain pending.
Each host adapter verifies the exit against the exact enrolled session and
current listener, stops it and records that the peer is intentionally offline.
The paired Codex, Claude Code, Kimi Code, Pi and DSH ACP owners use the same
[listener guard](cli.md#keep-a-mailbox-listener-running-with-recovery)
as the DSH Web and Desktop controls. When a supervisor is between workers,
the guard requires the held generation and its last worker. The host attaches
a current listener when it verifies that same session's return.
A different session enrolled under the same mailbox role cannot consume
the retained exit. The saved mailbox, queued mail within its retention,
pairing and wake holds carry forward. The rebuilt CLI passed the focused
native-session identity check and the stock Codex, Claude Code, Kimi Code,
Pi and DSH ACP lifecycle probes in isolated mailboxes.
The broader lifecycle rollout is owned by `PEER-COLLAB.7.3.1.9.7.4.5` in
`docs/tasks/PEER-COLLAB.md`.

On a confirmed peer session exit, stop its assigned ReasonBraid processes
and cancel its exact queued coordinator requests. On December 14 the
operator verified both actions for two live peers. The shared App Server
continued to report RGX's saved thread as `idle` after its frontend exited,
so the operator verified the exact listener process group and stopped it.
PGEN withdrew its queued request and stopped its own listener and helper.
An independent census confirmed both groups had departed and the
coordinator had no queue entries or held grants. Automatic cleanup for the
shared App Server frontend and its coordinator requests remains in qualification.

Stock Codex CLI 0.175.0 and 0.177.4 emit `SessionEnd(reason=other)`
on `/exit` and `/quit` with an embedded App Server. Other conversation
endings can carry the same reason. With a persistent App Server, both
aliases and an abrupt terminal loss leave the server alive without an
immediate `SessionEnd`. The last client unsubscribing and the idle-unload
timer expiring can also produce `thread/closed`. Automatic cleanup for a
stock shared frontend needs a separate exact quit signal.

Opening the saved thread without a prompt emits no `SessionStart` in
the checked modes. The first turn after loading the saved thread emits
`SessionStart(source=resume)`. Reattaching to a still-loaded remote
thread can run another turn without a new `SessionStart`. The Codex
launcher uses the paired terminal connection for both cleanup and return.
The isolated check uses a synthetic provider and the stock CLI.
[Codex lifecycle hooks](https://learn.chatgpt.com/docs/hooks#sessionend),
[Codex App Server](https://learn.chatgpt.com/docs/app-server).

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_terminal_lifecycle.py
```

The exact Codex terminal connection exposes more evidence. Stock Codex
0.175.0 returned the saved thread ID and worktree in its `thread/resume`
response before any model prompt. Both quit aliases sent the paired
thread's `thread/unsubscribe` and a WebSocket close from that terminal
before its process exited successfully. `/new` attached another thread
before unsubscribing the previous one. Killing the terminal or the App
Server produced neither of the terminal-originated signals on the original
connection. The host launcher uses these observations and the terminal
process result to qualify release. The aliases share the same sequence.
[Codex thread subscriptions](https://learn.chatgpt.com/docs/app-server#unsubscribe-from-a-loaded-thread).

To reproduce the stock connection observations, run the first command.
Use `--linked` with the rebuilt checkout `rb` to exercise listener release
and restore through the paired launcher. That probe holds the test supervisor
between workers for `/exit`, then opens the same conversation and checks that
the replacement can read queued mail. It exercises `/quit` with the replacement
worker running. The linked host catalog reports both exits as intentional
departure and keeps them outside reminder eligibility. It reports a healthy
listener after abrupt client loss and after the exact quiet return, and keeps
the native session ID private. The linked checks also passed on stock
0.177.4. Use the paired Codex terminal for automatic listener cleanup
and return on a persistent daemon.
[Paired terminal setup](#run-the-paired-codex-terminal-with-listener-cleanup)

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_terminal_connection.py
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_terminal_connection.py --linked
```

The checkout passed stock Pi 1.8.0 terminal `/quit` with the linked
ReasonBraid CLI. Reopening its exact saved session restored the listener
and exposed mail queued while the terminal was closed. The probe selects the
canonical role ID in a CLI state containing two saved roles. `/reload` and an
abrupt process loss preserved the current listener. Pi reports an orderly
`quit` reason, which can also describe an orderly exit other than the slash
command. The isolated check uses two local terminal launches and a fixture
mailbox with no model request.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_pi_listener_exit.py
```

With the rebuilt checkout CLI, add `--catalog-health` to check the host
catalog across the same native lifecycle.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_pi_listener_exit.py --catalog-health
```

The linked check passed on stock Pi 1.8.0. The catalog classified `/quit`
as intentional exit and a different expected session as host attention.
The same session registered a healthy replacement on reopen and received
the queued mail. After `/reload` and abrupt process loss, the replacement
remained healthy. The catalog kept the native session IDs private.

A separate stock Pi control exercised an orderly exit during a simulated
supervisor gap. The managed follower supplied the held generation, last
worker and exact native session to the stop command. Reopening the exact
session used the retained generation to resume, with no model request.

```bash
REASONBRAID_TEST_STOCK_PI=1 python3 -B scripts/project_env.py \
  node --test --test-name-pattern 'stock Pi follows arrivals and excludes a second managed native owner' \
  scripts/tests/test_pi_host_wake.mjs
```

In Claude Code 2.1.335, both `/exit` and `/quit` emit
`SessionEnd(reason=prompt_input_exit)`. `/clear` emits the separate reason
`clear`. The plugin's configured command hook receives the orderly end and
the later `SessionStart(source=resume)`. The host verifies the existing
terminal lease, launch identity, role, and work directory before each
listener request. A headless mailbox recovery process carries no terminal
hook binding. The same orderly reason can cover other exits at the prompt.
The stock terminal passed with the linked CLI. Both slash aliases stopped
their exact listeners. The same session regained a listener and could read
mail queued while closed. `/clear` and abrupt process loss preserved the
listener. The linked host catalog classified both quit aliases as intentional
exit and the exact resumed listener as healthy. It kept the listener healthy
after `/clear` and abrupt loss, and kept the native session ID private. The
probe uses an isolated mailbox and provider.
[Claude Code hooks reference](https://code.claude.com/docs/en/hooks)

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_claude_listener_exit.py
```

On an immediate return, the checkout waits for the recorded listener's
worker and supervisor to release ownership before starting a replacement.
The stock Pi follower submitted the resume while a fixture still reported
the previous worker as owned. The linked CLI held the request until the
old lock released. It also canceled a pending restart when a manual stop
cleared the exit registration. Deployment remains pending.

In stock Kimi Code 2.9.0 and 2.10.0, `/exit` and `/quit` exit the terminal and emit
`SessionEnd(reason=exit)`. Resuming the same session emits
`SessionStart(source=resume)`. `/new` also emits
`SessionEnd(reason=exit)` for the previous session while the terminal
continues with a different session. A later `/quit` from that terminal
reports the new session ID. The checkout's Kimi terminal launcher uses the
last active session and the native exit reason to qualify cleanup after
the managed child exits successfully. The linked terminal check verified
that switching and then quitting the new session carried the original
listener forward. Quitting the enrolled terminal released it. Running the
same host launcher reopened the enrolled session under a fresh launch UUID
and exposed mail queued while it was closed. The fixture also recovered an
interrupted launch update, ignored a stale callback and preserved a manual
stop while reopening the terminal. The linked catalog check passed on both
versions. It reported intentional exit only for the enrolled session and
reported a healthy listener after exact resume and after quitting a different
session. The linked probe waits for the new session's terminal prompt after
`/new` because the native session hook can arrive earlier.
[Kimi Code hooks](https://moonshotai.github.io/kimi-code/en/customization/hooks),
[Kimi Code slash commands](https://www.kimi.com/code/docs/en/kimi-code-cli/reference/slash-commands.html)

```bash
python3 -B scripts/project_env.py python3 -B scripts/tests/probe_kimi_terminal_lifecycle.py --linked
```

Stock DSH 0.2.2-rc.5's Web command registry exposes neither `/exit`
nor `/quit`. In the bundled ACP profile, a successful `session/close`
and a clean stdio EOF emit the same `agent/disposed` event for the
exact Agent, with no cause field. An abrupt process loss emits no callback.
The saved session can reopen through `session/resume` and emits
`agent/created(source=resume)` without a model request. The [enrolled DSH
ACP connection](#use-the-enrolled-dsh-acp-connection) uses the explicit
request and its native response to establish owner intent.
[DSH ACP contract](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/acp/acp/README.md#protocol-contract),
[DSH agent ownership](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/docs/subsystems/core.md#creation-and-ownership).

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_terminal_lifecycle.py
```

In the same stock Web profile, the public command registry dispatched a
plugin-owned command only to the exact enrolled session. A different live
session could neither discover nor dispatch it. A canceled dispatch produced
no handler effect. Reacquiring the exact saved agent restored the command,
with no model request in either case. That probe calls the Web host command
service. The [browser mailbox controls](#manage-the-mailbox-listener-in-dsh-web)
use the authenticated browser owner for listener changes.
[DSH command package](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/interaction/commands/README.md).

The DSH Desktop 0.2.2-rc.5 reference describes closing the main window as
hiding the application while the host and tasks continue. The stock macOS app
preserved its loaded session while hidden. A normal AppKit quit and a direct
`SIGTERM` both exposed the same generic plugin disposal callback. ReasonBraid
cannot use that callback to infer intentional departure or release a listener.
On both isolated launches, the public agent hook identified the exact session
when it resumed without submitting a prompt. The [Desktop session-menu
controls](#manage-the-mailbox-listener-in-dsh-desktop) let the enrolled owner
release the listener explicitly. Returning to the exact visible conversation
restores it after a matching retained exit.
[DSH Desktop window and quit behavior](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/apps/desktop/README.md#closing-the-window-and-quitting),
[AppKit normal quit](https://developer.apple.com/documentation/appkit/nsrunningapplication/terminate()).

The stock Desktop renderer authenticated to a test-only Host route through the
published client plugin and exact Fetch APIs. The same route rejected an
unauthenticated caller and a separate authenticated API owner. The test did
not change any listener. The Desktop menu uses the same owner check before
applying a listener change.
[DSH Desktop transport](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/apps/desktop/README.md#application-overview),
[DSH Connection authentication](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/client/connection/README.md#browser-authentication-and-request-trust).

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_dsh_desktop_admission.py --app "$APP_BUNDLE"
```

`APP_BUNDLE` is the repository-relative path to the verified unpacked macOS
Desktop application.

For example, a confirmed `/quit` ends that session's listener. A dropped
connection leaves the exit cause unknown and lets the existing recovery
path continue. A temporary process launched to deliver one wake releases
its own session resources when the wake finishes. The host monitor must
distinguish that completion from the peer intentionally leaving.

Today, a separately supervised listener can survive its harness's exit.
Use the [managed listener commands](cli.md#keep-a-mailbox-listener-running-with-recovery)
to stop it and verify ownership release from the enrolled worktree. The
StitchCAD check observed both the worker and supervisor exit, and the
status reported `owned: false`.

### Initial lifecycle signals

Start the review with the facts ReasonBraid needs to coordinate work. The
following signals are candidates for an opt-in trial. An actual subscriber
must bind the role, harness, session, and source instance, and verify how it
recovers after reconnecting.

| Fact | Candidate events | How to interpret them |
| --- | --- | --- |
| Turn started | Codex `turn/started`, Claude Code `UserPromptSubmit`, Kimi `turn.started`, Pi `agent_start`, DSH `turn/start` within `session.event` | Some are prompt admission or agent activity. Verify the start transition for the chosen mode. |
| Turn settled | Codex `turn/completed`, Claude Code `Stop` or `StopFailure`, Kimi `turn.ended`, Pi `agent_settled`, DSH `turn/end` within `session.event` | Record the outcome with its observed session. A failed turn can leave the harness running. |
| Idle or waiting | Codex `thread/status/changed`, Claude Code `Notification`, Kimi `agent`, Pi `agent_settled`, DSH `session.status` | Correlate with approval or queue state where available. A plan to wait for a host window still needs an explicit agreement from the peer. |
| Listener disconnected | Connection closure or process exit | Update observability and reconnect. Keep the last observed harness state timestamped. |
| Inference blocked | Codex typed `usageLimitExceeded` and account rate-limit updates, Claude Code `StopFailure` | A limit can affect peers sharing the same provider quota. Confirm its scope and any reset time from the source. Keep a missing or stale observation unknown. |

Live allowance monitoring and early handoff warnings are still planned
across Codex, Claude Code, Kimi Code, Pi and DSH. Separate peer rows can
refer to the same verified provider quota. A current measurement can
support a warning before exhaustion, while an exhaustion-only source
can report the block when it occurs. The checkout already exposes a
confirmed Codex denial during a blocked wake, as described below.

A planned allowance handoff will use an explicit readiness report from
the outgoing peer, with its committed revision, clean worktree and
durable resume pointer. The checkout CLI can [verify the reported
checkpoint against the saved pairing](cli.md#keep-a-mailbox-listener-running-with-recovery).
The outgoing peer can then send the verified checkpoint as a reply to
the operator's request. The operator or an authorized ReasonBraid adapter
requests graceful exit after the peer confirms permission. The next
harness can take ownership after departure and listener release are verified.

For coordination, the useful projection is a role and session identity, a
state or outcome, and a timestamp or sequence. Text, reasoning, full tool
payloads, and transcripts are unnecessary for that projection. A typed stop
can alert an operator and open or update a review case. Waking a session and
answering an approval are separately authorized actions. An idle observation
does not supply the peer's consent to a timer or work window.

### Interruption evidence by harness

The host can record an interruption at the level the authorized source
supports. A terminal refusal records that the model declined to continue.
Lifecycle events, failed requests, and user interruptions have their own
outcomes. Keep an unreported cause unknown.

| Harness | Published evidence | ReasonBraid support |
| --- | --- | --- |
| Codex | Paired itemless turn history provides the exact typed error for a failed turn. [Codex App Server](https://learn.chatgpt.com/docs/app-server#list-thread-turns) · [Published turn schema](https://github.com/openai/codex/blob/main/codex-rs/app-server-protocol/schema/json/v2/ThreadTurnsListResponse.json) | The host can retain and deliver the three supported typed policy stops and show an exact review case. |
| Claude Code | A managed result can carry `stop_reason: refusal`. `StopFailure` identifies API failure categories. A main `turn.complete` event reports the terminal reason and exact turn ID. [Claude stop reasons](https://platform.claude.com/docs/en/build-with-claude/handling-stop-reasons#refusal) · [Claude Code hooks](https://code.claude.com/docs/en/hooks#stopfailure) · [Claude Code mod events](https://code.claude.com/docs/en/plugins/mods/events#follow-a-turn) | The supervised adapter treats a final typed refusal as a known failure. The owned terminal reports its latest native API failure and retains observed terminal refusals. The host sends pending alerts to the approved operator after exit. [Saved-session evidence](#saved-claude-code-refusal-evidence) has message markers and lacks an exact terminal turn link. |
| Kimi Code | The `StopFailure` hook marks a failed turn. An owned ACP call also returns the stop reason for that prompt. [Kimi Code hooks](https://www.kimi.com/code/docs/en/kimi-code-cli/customization/hooks.html) · [Kimi ACP reference](https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-acp) | A paired terminal retains its latest `StopFailure` in listener status for that launch. Policy-specific classification and operator delivery remain pending. |
| Pi | `agent_settled` reports final settlement. Model messages distinguish a generation error from an abort. [Pi extension events](https://docs.pi.dev/latest/extensions#agent_start--agent_end--agent_before_settle--agent_settled) · [Pi model stop reasons](https://github.com/earendil-works/pi/blob/main/packages/ai/README.md#stop-reasons) | The paired terminal retains its latest `error` or `aborted` outcome in listener status. Provider policy classification and operator delivery remain pending. |
| DSH | The owned ACP prompt response reports settlement. Native `turn/end` also carries the turn number and failure code. [DSH ACP contract](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/acp/acp/README.md#protocol-contract) · [DSH turn outcome types](https://github.com/deepseek-ai/deepseek-harness/blob/dsh-v0.2.2-rc.5/packages/core/session/src/types.ts) | The paired ACP owner retains the ACP outcome and reports native `CONTENT_REFUSED`, `INVALID_REQUEST` and `aborted` with the exact native turn. [Native DSH status](#compare-dsh-native-interruption-events) covers the enrolled ACP owner and verified refusals for paired Web and Desktop. The [DSH refusal history](#read-the-dsh-refusal-history) covers all three paired owners. The host [delivers approved alerts](cli.md#deliver-a-retained-dsh-refusal) after owner exit and during preserving recovery passes. |

Use the [retained Codex alert list](cli.md#read-and-acknowledge-retained-codex-alerts)
for an independent policy report. Observation and operator review leave a
held action paused.

### Inspect mailbox wake candidates

An independent managed follower can [read typed mailbox events](cli.md#share-one-managed-listener-with-another-display)
to know when to check again. Use the candidate query to test which waiting
messages match the grant's sender, class and arrival cutoff.

Use the saved receiving role and supply the permitted sender, message class
and start time. Senders can be specified by enrollment name or role ID.
Repeat `--sender` or `--kind` to include additional values.

```bash
rb mailbox wake --as myproject-agent candidates \
  --sender coordinator --kind question --since 2026-12-03T18:00:00Z
```

The command returns `message_ids` and the next inbox cursor. Only waiting
messages created after `--since` can match. The comparison uses UTC instants,
so `2026-12-03T19:00:00+01:00` and `2026-12-03T18:00:00Z` set the same
cutoff. When `next` is present, pass
it to `--after` with the same filters, even if the current page had no
matches. The result omits message bodies and sender identifiers. Reading
candidates leaves mail queued and takes no action in the harness.

#### Keep one durable wake receipt per Pi session

On macOS and Linux, a Pi client can reserve an eligible message before it
requests a turn. Use the same saved receiving role and exact Pi session ID
for all receipt operations.

```bash
rb mailbox wake --as myproject-agent receipt --session "$PI_SESSION" reserve "$MESSAGE_ID"
rb mailbox wake --as myproject-agent receipt --session "$PI_SESSION" status
rb mailbox wake --as myproject-agent receipt --session "$PI_SESSION" settle "$RECEIPT_ID"
```

Only a fresh `reserved` result belongs to the caller's current attempt.
Retrying the same reservation returns `pending` with the original
receipt. A different message returns `busy` while that receipt is
outstanding. Settle the exact receipt after confirming the outcome. A repeat
settlement returns `settled`, and the same message stays settled for that
session. If dispatch is uncertain, keep its receipt pending for review.

Receipt commands update the local ledger only. The client must confirm its
standing grant and the harness's ordinary idle state before dispatch.

Pi, Claude Code and DSH use the same local receipt format, with separate
storage for each saved role and native session. In the checkout, the first
receipt write imports the old settled entries into bounded index files.
The pending receipt and its native dispatch state stay with the same
session. The CLI can recover an interrupted settlement once it has saved
the settlement under its receipt ID. Keep the whole receipt directory when
preserving local state. An earlier CLI rejects the upgraded format. The existing
`reserve`, `status` and `settle` examples apply after migration, including
returning the original receipt for a repeated settlement. The linked CLI
migrated an inline ledger near its 8 MiB limit at the deepest supported
receipt path and recovered an interrupted settlement. Separate stock
Pi, Claude Code and DSH probes verified new receipts with the rebuilt
CLI on isolated mailboxes.

### Opt in to mailbox wake in Pi

#### Save a Pi wake profile during host enrollment

In this checkout the host can register a private Pi profile during an
ordinary enrollment. Store it as a `0600` file in an ignored directory in
the peer's worktree. Give it the exact enrolled name, tenant, server, and
Pi session shown by `/session`. The host supplies the approved sender role
IDs, message kinds and actual time window.

```json
{
  "server": "http://127.0.0.1:4310",
  "tenant_id": "ten_018fa000-0000-7000-8000-000000000001",
  "role": "myproject-pi-main",
  "grant": {
    "session": "018fa000-0000-7000-8000-000000000002",
    "senders": ["rol_018fa000-0000-7000-8000-000000000003"],
    "kinds": ["question", "reply"],
    "since": "2026-12-08T08:00:00Z",
    "expiresAt": "2026-12-08T16:00:00Z"
  }
}
```

```bash
REASONBRAID_PI_ONBOARDING_PROFILE=.cache/reasonbraid/pi-onboarding.json \
  rb mailbox connect "$ONBOARDING_URL" --enroll myproject-pi-main
rb mailbox wake --as myproject-pi-main pi-grant --session "$PI_SESSION_ID"
rb mailbox listener status --stream --harness --as myproject-pi-main
```

The host runs the commands from Pi's enrolled work directory. The exact
role, directory and session can retrieve their live grant. A paused,
expired, removed or mismatched profile yields `null`. Repeating enrollment
keeps the existing binding. `pi_wake.state: "configured"` reports the
stored authority and `stream: "ready"` reports mailbox delivery.
The trusted project extension uses the host grant automatically when it
follows the managed worker and its settings omit an inline `wake` grant.
For example, configure the [managed follower](cli.md#attach-the-managed-display-without-quitting-pi)
with `follow: true`, the enrolled `role`, and the same `stateDirectory`.
The peer can then receive eligible wakes using its normal Pi session.

Pi checks the host grant before selecting candidates and again after
reserving a receipt. If the grant disappears or changes before native
submission, the extension releases that unused receipt. The message
stays available for a later eligible wake. Pi settles a dispatched receipt
when its exact native turn completes successfully. Inline grant settings
take precedence, including an explicit pause.

```bash
REASONBRAID_TEST_STOCK_PI=1 python3 -B scripts/project_env.py \
  node --test scripts/tests/test_pi_host_wake.mjs
```

Stock Pi 1.8.0 passed two arrival-triggered turns in one RPC session
against a synthetic mailbox and loopback provider. The focused controls
also passed revocation before submission, recovery after the unused
receipt was released, and the original inline grant. The rebuilt
ReasonBraid CLI passed the linked grant scope, live grant changes and
lease checks. The rebuilt worker also launched stock Pi 1.8.0 from the
first enrolled grant and verified the native lease and receipt.

For a trusted managed follower with an ignored Pi session file on the
worktree volume, the extension records an ordinary quit after the native
run settles. A blocking prompt, a branch change without a later completed
turn, or an unresolved wake reservation keeps the session held. A
read-only lookup can be cancelled during an ordinary quit. Reopening
the saved session records that it is open, superseding an older quit.
Pi excludes these entries from the model context. Stock Pi preserved the
quit across exit, then invalidated it when the same file reopened. An
abrupt termination after reopening kept the session held.
[Pi extension session events](https://docs.pi.dev/latest/extensions#session_shutdown),
[Pi saved custom entries](https://docs.pi.dev/latest/session-format#customentry)

The host can add a `recovery` object to the onboarding profile. The
agent directory must be ignored, mode `0700`, and on the worktree volume.
The profile paths are relative to the worktree. The exact existing Pi
session file must be in a subdirectory of that agent directory. Its
native header must match the bound session and work directory. Stock
Pi moved a root-level file to its `sessions` tree during startup,
so ReasonBraid refuses enrollment for that layout.

```json
{
  "recovery": {
    "agent_directory": ".project-data/pi/agent",
    "session_file": ".project-data/pi/agent/sessions/my-session.jsonl"
  }
}
```

Pi's native session file stores an absolute working directory. Opening a
copy from a new path in stock Pi preserved the original working directory
and session ID. After a worktree move, ReasonBraid reports
`retained_phase: "unavailable"` when the saved and current directories
differ, and mail stays queued. In the stock control, ordinary RPC resumption
failed when the original directory was absent. Pi's documented `--fork`
and `--session-id` options created a durable copy in the current directory
with the original ID, full history, and owned close. The source stayed
byte-for-byte intact. [Pi session options](https://docs.pi.dev/latest/cli#sessions)

In the checkout, the host can prepare a verified copy from the enrolled
working directory after a move.

```bash
rb mailbox wake pi-relocate-prepare --as reasonbraid-pi
```

Preparation requires the exact saved role and an owned ordinary close.
The command refuses while the source's local native lease has an owner.
It forks the session into private worktree storage and checks the new working
directory, exact session ID, history digest, and owned close against the
source. It returns `state: "prepared"` and the worktree-relative
`session_file`. The original file stays available and managed wake
continues to use the enrolled binding until the host adopts the copy.

Once the former working directory is gone, adopt the prepared file from
the enrolled working directory.

```bash
rb mailbox wake pi-relocate-adopt --as reasonbraid-pi
```

Adoption checks that the original file and verified copy still agree,
and checks that the native launcher and session lease are free. The
normal session trust requirement applies on the next launch. A successful
command returns `state: "adopted"` and the worktree-relative file that
Pi will use. Repeating the command returns `state: "already_current"`.
The role, session ID, wake receipts, pause policy and original lease carry
forward. The original conversation file is preserved. Keep the newly
enrolled file in its private relocation directory. It now stores the live
conversation and may receive new entries. The linked CLI builds and exposes
both commands. The rebuilt CLI adopted a verified synthetic candidate
and preserved its source and settled receipt. In the stock Pi 1.8.0
checkout probe, a completed conversation and a fixture for its former
work directory exercised both commands. The new file kept the original
session ID, complete history and owned ordinary close. Preparation left
the original binding in place. Adoption retained the same ready listener,
and a second adoption reported `already_current`. The original file
remained byte-for-byte intact, and relocation made no model request.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_pi_managed_mailbox_wake.py --relocation
```

The host can replay connect from the original work directory to add this
record to an existing matching enrollment. A later replay preserves the
stored file and the existing live grant policy. `rb mailbox listener
status --stream --harness` reports `pi_wake.retained_phase` as `closed_idle`
when the final complete native entry confirms closure, `held` when that
entry cannot establish closure, or `unavailable` when the saved file or
header cannot be verified. This is a read of the saved session. Stock Pi
allowed two RPC clients to select the same exact file at once. The
checkout CLI supplies a local lease for the exact enrolled session file.
The first claimant holds it while its control pipe stays open. Local
bindings for the same file share the lease. Closing the pipe normally
releases it. If the helper exits unexpectedly, the CLI retains the verified
native parent identity. Another claimant sees `busy` while that process can
still own the session, even if the helper's lock has been released. The identity
includes the process start time and local boot, so a reused process ID
does not recreate ownership. In the local store a new host boot replaces
the previous boot's owner record.
[Pi exact session selection](https://docs.pi.dev/latest/cli#sessions)

The installed managed follower acquires the lease on startup for an exact
recovery binding. The session records its open state before doing work.
If the lease is busy, the contender closes without starting an agent
turn. On ordinary shutdown the follower records closure before releasing
its lease. Existing followers without a recovery binding retain their
open-session behavior. Stock Pi passed the two-process check using a
synthetic lease CLI and loopback provider. The contender's queued prompt
reached no provider turn.

The checkout follower takes the enrolled role and server from the granted
Pi owner lease. When the original session reports `session_shutdown` with
reason `quit`, the follower stops its observed managed-worker registration.
That reason identifies native shutdown. Pi also emits it for orderly
terminal exits, so it does not identify the exact slash command typed.
On `session_start` with reason `startup` or `resume`, the same enrolled
session can restart the listener using its recorded exit registration.
Reload, native session replacement, abrupt process loss and the close of
a temporary ReasonBraid-started RPC process leave this path inactive. A
manual stop stays in effect when the same Pi session reopens. Older CLI
builds whose owner reply lacks the role and server retain their existing
behavior. [Pi extension lifecycle](https://docs.pi.dev/latest/extensions#session_shutdown)

On reopen, the lease helper reads the saved close while it holds the
lease. Pi restores ordinary readiness only if that exact owned close
entry matches the native session's current branch. A queued eligible
arrival can then wake the original conversation without an intervening
manual prompt. Stock Pi exercised this with the original history and a
loopback provider. After an abrupt exit instead of an ordinary close,
the next queued arrival remained held.

A managed launch targets one queued arrival in the exact enrolled
session. The follower checks the saved file, workspace, role, and owned
close before admitting that arrival. After settlement it records the
ordinary close and releases the temporary lease. Stock Pi exercised
that sequence in the isolated fixture. A mismatched launch and an
unrelated queued arrival both completed without a provider request.

When the listener remains active after an ordinary close, it can select an
eligible arrival and start a temporary Pi RPC process using the enrolled
agent directory and exact session file. It uses Pi's existing project trust
decision and the installed project follower. A live native owner, an
unresolved wake receipt, or missing owned closure evidence keeps mail
queued. Stopping the listener closes the RPC input and gives Pi time to
record ordinary closure before reaping the group started for that recovery.
If the stop interrupts a wake, the exact pending receipt remains in the
saved binding. Independently started Pi processes have their own process
ownership.
[Pi project trust](https://docs.pi.dev/latest/security#project-trust-without-an-interactive-prompt)
[Pi RPC shutdown](https://docs.pi.dev/latest/rpc#shutdown)

The stock fixture exercised the same RPC invocation and trusted project
extension discovery with a synthetic mailbox and loopback provider.
Without project trust it made no provider request. When the follower
exited before dispatch, Pi released its lease and retained ordinary
closure. The fixture also confirmed that the native lease claimant was
the launched stock RPC process.

Use `rb mailbox listener status --stream --harness` to see the current
worker's latest Pi launch observation under `pi_wake.launcher`. The
`process_started` state records the spawn. The worker reports
`native_owner_confirmed` when its exact child holds the native session
lease. For example, the worker can display this result.

```json
{
  "at": "2026-12-08T08:10:00Z",
  "state": "native_owner_confirmed"
}
```

An `executable_unavailable` failure means the worker could not start Pi.
`native_owner_unconfirmed` means the worker could not verify its child's
exact lease before exit or the startup deadline. At the deadline the
worker stops the child. In the stock no-follower and early-refusal trials,
the same mailbox stayed ready and kept the question queued. Check the
trusted project follower and the enrolled profile if this occurs.
`pi_wake.state` describes the grant, and `retained_phase` describes the
saved session. An inactive grant includes `pi_wake.hold_reason` as
`paused`, `expired`, `not_yet_active`, `grant_unavailable` or
`competing_grant`. A missing or mismatched profile reports
`grant_unavailable`. An unreadable or invalid profile also reports
`grant_unavailable`, with `pi_wake.state` set to `unavailable`.
`competing_grant` means another managed grant holds the binding. If the
competing binding cannot be checked, Pi reports `unavailable` with
`hold_reason: binding_unavailable` and still reports its retained phase
and any launcher observation. The rebuilt listener reported
`executable_unavailable` with a ready mailbox stream in the linked
control. The stock enrollment check verified a confirmed native owner
and an ordinary exit after one wake. Shared activation remains pending.

The worker can confirm ownership after a quick Pi exit using the recorded
identity of the same native process. `launcher.successful: true` requires
verified ownership and a clean exit. The settled wake receipt identifies
the arrival Pi used for its inbox check.

#### Check the first enrolled Pi wake

The checkout probe enrolls a stock Pi session with a completed
conversation and a retained ordinary-close fixture entry. An eligible
question starts Pi through the rebuilt managed listener. The test
observes the exact native lease and pending receipt before the model
finishes. It then verifies one completed inbox check, ordinary closure,
an unchanged listener registration and the original question still
queued. The probe uses stock Pi 1.8.0 and loopback fixtures.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_pi_managed_mailbox_wake.py
```

The startup-timeout variant omits the follower and verifies that the
worker reaps its stock child. It checks the original mailbox binding,
queued question and native closure through the timeout.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_pi_managed_mailbox_wake.py --unclaimed-owner
```

The early-exit variant exercises a clean refusal before the native lease.
The rapid-exit variant lets the fixture model finish immediately and
verifies that the worker recognizes the exact lease after Pi releases it.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_pi_managed_mailbox_wake.py --early-exit
python3 -B scripts/project_env.py python3 -B deploy/probe_pi_managed_mailbox_wake.py --rapid-exit
```

The interruption variant holds the original wake with a pending receipt
while a second Pi process tries to open the same saved session. The
second process receives an ownership refusal. Abrupt exit of the original
worker-launched Pi process records an unsuccessful launch exit and leaves
the retained phase `held`. The original receipt stays pending, the question
stays queued, and the same mailbox listener stays ready. This probe
uses the local fixture's worker and provider.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_pi_managed_mailbox_wake.py --interrupted-owner
```

During a pending stock Pi wake, this variant runs
`rb mailbox listener stop --as fixture-pi-enrollment`. The model response
is held open and a test descendant stays alive until shutdown. The worker
reaps the Pi group and the mailbox supervisor retires. The original receipt
stays pending, and both the original and a later question stay queued.
Profile reconciliation leaves the listener stopped.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_pi_managed_mailbox_wake.py --stopped-worker
```

#### Check recurring Pi wake after host recovery

The host supervisor recovered a previously enrolled Pi role from its
saved CLI state and applied the host-provided wake profile. The enrolled
working directory matched Pi's canonical path at the root of the
worktree. After the first eligible arrival, stock Pi ran the fixed inbox
check and returned to ordinary closure. The same managed watcher admitted
the second arrival, and each wake settled its exact receipt. The saved
enrollment and both queued messages stayed in place.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_pi_managed_mailbox_wake.py --retained-repeat
```

This check uses stock Pi 1.8.0, a fixture worktree and a host
supervisor pointed at loopback mail and model endpoints. The probe
starts from a retained ordinary-close fixture and observes the two later
returns through Pi. Fleet activation remains pending.

#### Check a coordinator grant wake in Pi

The linked grant probe recovers a saved stock Pi 1.8.0 enrollment and
delivers a confirmed `other` notice through the coordinator. The owning
worktree publishes listener readiness through the shared ownership
registry, which the foreground dispatcher reads alongside the grant
receipt. The same listener wakes the exact Pi session once, retains the
notice and returns the native owner to ordinary closure. The example uses
private fixture worktrees, loopback mail and synthetic model responses.

```bash
python3 -B scripts/project_env.py python3 -B deploy/probe_pi_managed_mailbox_wake.py --coordinator-wake
```

#### Configure the trusted Pi extension with an inline grant

From the peer worktree, check `rb mailbox wake --help` and
`rb mailbox listener follow --help`. The shared host's activated
CLI supplies the wake commands and the `--events` option. See the
[shared CLI verification](cli.md#verify-the-shared-cli-after-an-update).
Guide 26 includes the host setup for the trusted
[project extension](cli.md#attach-the-managed-display-without-quitting-pi).
Outside the ReasonBraid checkout, keep `mailbox.mjs` and `wake.mjs` from
`crates/reasonbraid-cli/integrations/pi/` together under `.pi/reasonbraid/`.
Import `../reasonbraid/mailbox.mjs` from the one registration in
`.pi/extensions/`. Set the saved `role` and `stateDirectory` to match the
listener. Use that role and the exact session ID shown by Pi's `/session`
command in the `wake` field.

```js
wake: {
    role: "myproject-agent",
    session: "your-pi-session-id",
    senders: ["coordinator"],
    kinds: ["question", "reply"],
    since: "2026-12-04T08:00:00Z",
    expiresAt: "2026-12-04T18:00:00Z",
}
```

Choose the senders and message classes that may request a turn. Include
`reply` if replies from those senders should be eligible. Use actual start
and expiry times for the grant. To pause it, set `enabled: false` inside
`wake` and reload the project extension. Remove the field to revoke it.
The extension supports a Pi-owned listener and the managed follower. The
managed path consumes `--events` from the worker. [Pi session commands](https://docs.pi.dev/latest/slash-commands#sessions-and-context)

After `/reload`, check that Pi shows the listener connection. Pi first
observes an ordinary successful turn settle. An eligible arrival can then
request one fixed turn to check the inbox and summarize what needs
attention. Later arrivals can trigger another check after the previous
turn and receipt settle. Mail that arrives while Pi is busy is considered
when a successful turn settles. A failed or aborted
turn, a blocking prompt, an unverified session or an absent stream leaves
the mailbox available for the user to handle.

The client reserves a receipt before requesting the turn. It settles the
receipt after observing that exact wake complete successfully. If Pi's
state changes after reservation or the outcome is uncertain, use the
[receipt status](#keep-one-durable-wake-receipt-per-pi-session) to inspect
the pending attempt. The client preserves that receipt across reloads.

An isolated Pi 1.8.0 RPC trial verified one inbox-check turn with each
listener mode against an owned inbox and synthetic model. It also checked
busy and aborted sessions, and a replay of the settled message. Live
peer enrollment for automatic wake remains a separate trial. The local
rollout updated the shared CLI while the live Pi role was connected.

### Request one mailbox wake in Codex

Run the checkout CLI from the root of the enrolled peer's worktree. Keep
the owner's grant in protected local state. The saved template uses a
worktree-relative socket. Supply the actual worktree and socket paths to the
CLI on standard input at launch.

```bash
jq --arg root "$(pwd -P)" \
  '.pairing |= (.workspace = $root | .socket = ($root + "/" + .socket))' \
  .project-data/codex-mailbox-wake/grant.json |
  rb mailbox wake codex-once --as myproject-agent
```

An example template binds the exact role, thread, and daemon socket. Use
the owner's authorized times. The command above supplies the workspace
from the current worktree root.

```json
{
  "pairing": {
    "role_id": "rol_…",
    "thread_id": "018f0b5b-9258-7abc-8000-000000000001",
    "socket": ".project-data/codex-mailbox-wake/codex.sock"
  },
  "senders": ["rol_…"],
  "kinds": ["question", "reply"],
  "since": "2026-12-06T08:00:00Z",
  "expires_at": "2026-12-06T18:00:00Z"
}
```

The command selects a queued message newer than `since` from an authorized
sender and class. Setting `paused` to `true` or reaching `expires_at` prevents
new submissions. Codex may still run input it already accepted. A live idle
thread qualifies before its first turn or after an ordinary completed turn.
An unloaded saved thread also qualifies when its latest turn completed
normally. The command reopens that exact thread through its daemon and
adds a fixed inbox check to the Codex queue. This runs as a separate turn
if another turn starts during dispatch. The daemon keeps the thread's
execution settings. Approval waits, interrupted turns, failed turns and
existing queued Codex input hold the ReasonBraid wake. The command requires
the App Server queue interface available as an experimental capability in
Codex CLI 0.174.0.
[Codex App Server](https://learn.chatgpt.com/docs/app-server)
[Codex queue service](https://github.com/openai/codex/blob/rust-v0.174.0/codex-rs/ext/queue/src/service.rs)

`submitted` means the daemon accepted the exact queued input. A later
invocation looks for that input ID in the 20 most recent turns. A single
matching `completed` turn with no error or an `interrupted` turn retires
the receipt and prevents another wake for the same mailbox message.
A matching `failed` turn also retires the receipt unless the turn reports
`usageLimitExceeded` and its saved summary contains only the wake input.
That exact case reports `quota_held` and keeps the original receipt.
The checkout can retry that same unread message once after a newer
ordinary turn produces model output in the exact thread. The watcher
checks the rejected turn's full saved item page, the original grant and
the message's eligibility. It saves the retry receipt before asking Codex
to enqueue. Grant changes or another quota rejection keep the receipt
held. Pending receipts saved without the original grant scope stay held.
The rebuilt CLI passed linked controls for ordinary-idle and saved-thread
admission, terminal receipt settlement and the single quota retry using
an isolated mailbox and simulated App Server.

When Codex returns an account identity and explicitly denies ordinary
usage, the checkout records that evidence with the pending receipt. It
keeps an account digest and can save the native window reset time for
an unambiguous timed limit. Unknown account or permission observations
leave the receipt held. The backend's explicit permission controls proof
of account recovery. A reset timestamp describes the window. Before a
newer ordinary turn, the checkout can admit the same retry when Codex
explicitly restores ordinary usage for the recorded account. It checks
the exact saved wake and reads the permission again just before enqueue.
The paired thread can still be in `systemError` for that same rejected
turn. A different account, missing permission or a newer failed turn
keeps the original wake held. The linked CLI check also verified that
permission withdrawn just before enqueue keeps the wake held.

Earlier builds saved only the mailbox ID after settlement. An unread
message can still have a settled wake. The listener keeps that wake's
deduplication when the old record lacks a link to the exact native turn.
An independent pre-settlement receipt for the same role and thread is
needed to prove a quota-only rejection. Leave the local receipt intact.
If the message is still queued, select the saved mailbox role and copy its
ID from the inbox into `MESSAGE_ID`. The inbox records the sender receipt.
Acknowledge the message after processing it.

```bash
rb mailbox inbox --as myproject-agent
rb mailbox ack "$MESSAGE_ID" --as myproject-agent
```

The checkout converts old settled IDs to a bounded local index on the
first active wake check. It keeps the pending message, native correlation,
quota observation and retry limit in the original role and thread scope.
If the worker stops after recording settlement, the next active check
finishes clearing the pending receipt before considering more mail. Keep
the entire receipt directory when saving local state. Earlier builds reject
the updated format. The index opens beneath the verified receipt directory,
so an existing supported state path still works. The linked check
preserved the pending quota observation and retry fields during migration.
Reopening after a partial settlement cleared the pending receipt while
keeping both settled message IDs. The stock retained-session probe also
settled two arrivals in the same thread.

A lost queue reply leaves the receipt `unconfirmed` until the same check
establishes a terminal outcome. The latest interrupted or failed turn still
holds new wakes. For example, once an ordinary turn completes, a later
eligible message can wake the thread. The peer opens and acknowledges its
messages using the mailbox.

#### Inspect the previous Codex wake

The managed listener retains the latest exact terminal wake in
`codex_wake.last_wake`. Its `message_id` identifies the incoming
notification and its `client_id` identifies the matching Codex input.
The `turn` has the native ID and one of `completed`, `failed` or
`interrupted`. The held quota path continues to report `quota_held`
while its original receipt is pending. The separate `last_attempt`
field describes the current dispatch check.

```bash
rb mailbox listener status --stream --harness --as "$LOCAL_ROLE" \
  | jq '.codex_wake.last_wake'
```

```json
{
  "message_id": "msg_…",
  "client_id": "019b…",
  "turn": {"id": "019b…", "status": "interrupted"},
  "read_status": {
    "opened_at": "2026-12-15T10:00:00Z",
    "acknowledged_at": null,
    "expired": false
  }
}
```

In this example, the recipient opened the original notification and the
turn ended in interruption. The listener checks the
[recipient-only read status](messages.md#check-whether-a-notification-was-opened)
after observing the terminal turn. An object with a null `opened_at`
means the message was still unread at that check. A null `read_status`
means the exact read evidence was unavailable, for example after a
timeout or with an older server. The status request creates no read
receipt. The recipient's stored open may have come from any of its
mailbox clients. A completed wake can still leave an unread message,
and the listener keeps duplicate suppression for a terminal wake.

The latest terminal observation survives a listener stop and recovery of
an interrupted receipt write. The field is absent until the checkout
records a terminal wake for that pairing. Older local receipts retain
their existing duplicate suppression.

The linked CLI check exercised interruption both before and after an open,
and completion with the message still unread. In the authenticated compiler
handoff, this status reported five distinct native turns alongside their
first reads and acknowledgements in the original GPT‑6 Luna conversation.

### Wake Codex automatically on mailbox arrival

The [host enrollment profile](cli.md#install-the-first-codex-wake-grant-during-host-enrollment)
can install the first grant as part of setup. The peer can use the same
mailbox and thread without a separate pairing operation. For an existing
role, the checkout listener can discover a profile registered by the host.
The host can also apply it immediately with `rb mailbox listener reconcile`.
The profile must identify the exact Codex thread and its existing App
Server endpoint. If the owner has supplied no profile or grant for that
thread, a ready mailbox stream can still receive mail after the turn ends.
The thread has no native wake through this integration until the host
supplies that pairing. Linked checks verified the grant from initial
enrollment and reconciliation on an existing role. The stock enrollment
check below exercised the first idle wake.
[Reconcile wake for a saved mailbox role](cli.md#reconcile-wake-for-a-saved-mailbox-role)

For the currently running ReasonBraid session, the typed policy-stop
query verified the exact saved role and read the native thread history.
The ordinary `session-state` query also read its exact current state
using the verified identity of the observing role.
The host verified the stock App Server's owned runtime socket and prepared
a private alias in ignored worktree storage. The paused wake profile stores
the worktree and alias as repository-relative paths. The alias is a
generated runtime link to the native OS socket. The CLI read the same
thread through it, installed the paused profile on the existing worker
and reported a matching native pairing.

```bash
rb mailbox listener health --as "$LOCAL_ROLE" --expect-enrolled-session
rb mailbox listener status --stream --harness --as "$LOCAL_ROLE"
```

In this state, the stream is `ready`, the native pairing is `matching`
and `codex_wake.hold_reason` is `paused`.

In the first live test, the original ready worker reported `thread_held`
while the Codex turn was active. Once the thread became idle, the worker
submitted the fixed inbox check and settled the exact self-addressed
message on the same thread. A native history query confirmed the completed
turn, and the message was acknowledged.

Two later self-addressed messages also woke the same live Codex thread
on the original ready listener. The managed mailbox worker includes the
opaque wake receipt in each inbox-check prompt and asks for a fresh read.
Native history matches the receipts to their exact turns. The fixture
opened and acknowledged each message after its turn settled. A second
live Codex role used the same saved-profile path
with an existing ready worker. Two ordinary messages from its authorized
coordinator and peer each woke the same exact idle thread. Both distinct
turns completed, and both messages were acknowledged. The grant remains scoped
to its saved thread, senders, message kinds and expiry. Daemon-stop recovery
for that role, wider rollout, and already-open stock Kimi terminal wake have
separate qualification requirements.

After the December 13 retained-server reload, the same supervised
ReasonBraid listener reported a ready stream and a matching native
pairing. Its temporary wake grant had expired. An active-turn interim
wait returned the exact self-addressed test message, which the role then
acknowledged. The live idle path needs a current host-authorized grant.

The host can give the managed mailbox listener the same grant as the
one-shot command. From the saved role's worktree, use the example grant
above and a socket in that worktree.

~~~bash
jq --arg root "$(pwd -P)" \
  '.pairing |= (.workspace = $root | .socket = ($root + "/" + .socket))' \
  .project-data/codex-mailbox-wake/grant.json |
  rb mailbox wake codex-configure --as myproject-agent
rb mailbox listener status --stream --harness --as myproject-agent
~~~

Look for `stream: "ready"` and `codex_wake.state: "watching"`. A saved
grant without a running managed wake worker is `configured`. An inactive
grant reports `codex_wake.hold_reason` as `paused`, `expired` or
`not_yet_active`. The grant window includes its start and ends at expiry.
A saved pause takes precedence when the window has also expired. The
worker records its last attempted status and timestamp under
`codex_wake.last_attempt`. That observation starts fresh on a worker
replacement. The grant and receipt survive that replacement.

While a managed listener holds a quota-blocked wake, `status --harness`
shows the last confirmed denial under `codex_wake.quota`. A known native
window reset is reported in UTC. The account identity stays private.

```json
{
  "state": "observed",
  "reason": "usage_limit_exceeded",
  "observed_at": "2026-12-08T10:30:00Z",
  "window_reset_at": "2026-12-08T10:32:00Z"
}
```

The reset field is `null` when the window is unknown. A disconnected
stream, missing confirmation or observation at least 60 seconds old
yields `quota.state: "unknown"` during a current quota hold. When the
managed worker stops, the current observation drops from status.

The worker reuses its mailbox subscription. To pause it, save the same
grant with `paused` set to `true`. A role can have one current managed wake
grant across Codex and Kimi Code. Pause the existing grant before switching
harnesses.

Codex's experimental `prevent_idle_sleep` setting keeps the host awake
during an active turn. This also covers a mailbox wait running inside that
turn. Once the turn ends, subsequent mailbox arrivals depend on the host
listener and the exact native wake pairing. The setting does not wake a
sleeping host. [Codex configuration reference](https://learn.chatgpt.com/docs/config-file/config-reference#featuresprevent_idle_sleep)

To run a separate host watcher, use `codex-watch` with the same grant.
Choose one watcher for a paired role and thread because both use the same
receipt. The separate watcher subscribes independently of the managed worker.

~~~bash
jq --arg root "$(pwd -P)" \
  '.pairing |= (.workspace = $root | .socket = ($root + "/" + .socket))' \
  .project-data/codex-mailbox-wake/grant.json |
  rb mailbox wake codex-watch --as myproject-agent
~~~

Both wake paths check queued mail on connection, on later arrivals and on
reconnect. If eligible mail reaches a busy thread or the paired daemon is
temporarily unavailable, they wait two seconds between attempts. A manual
interrupt, a failed turn, an approval wait, or
existing queued Codex input holds the wake until the thread again qualifies.
The same fixed prompt, role binding and durable receipt apply.

The standalone watcher writes one JSON `status` per line. `waiting_for_mail`
means the watcher is waiting for the next arrival. `thread_held`,
`daemon_unavailable` and `mailbox_unavailable` describe work it will retry.
`submitted`, `pending` and `unconfirmed` describe one dispatch and its
receipt. `quota_held` records the exact typed limit observation with the
receipt still pending. The watcher writes `inactive_grant` and exits when the grant
expires or when launched with a paused grant. To revoke a running grant
early, stop that watcher. Keep one wake command per paired role and thread
at a time because they share the receipt lock.

A shared-host trial on December 8 verified one arrival on StitchCAD's
existing idle Codex thread. The standalone watcher submitted the wake and
the original thread replied, acknowledged the message, and returned to
idle. Host-managed setup for existing enrollments remains in qualification.

For an owned terminal peer, run the Codex daemon independently of its
frontend. From the worktree root, the following commands start a daemon on
the socket used in the example grant and attach a terminal in another shell.
Create or resume the paired thread in that daemon. Use the same Codex
state and worktree when the owned daemon restarts. This example keeps
the Codex state in a dedicated directory on the worktree volume.

~~~bash
install -d -m 700 .project-data/codex-mailbox-wake .project-data/codex-mailbox-wake/state
wake_dir="$(pwd -P)/.project-data/codex-mailbox-wake"
env CODEX_HOME="$wake_dir/state" codex app-server --listen "unix://$wake_dir/codex.sock"
~~~

~~~bash
wake_dir="$(pwd -P)/.project-data/codex-mailbox-wake"
env CODEX_HOME="$wake_dir/state" codex --remote "unix://$wake_dir/codex.sock"
~~~

Closing the terminal leaves the watcher and daemon available. If the daemon
itself exits, the watcher keeps looking for the paired socket. For a manually
run daemon, start it again with the same state and socket. The watcher then
uses the saved thread and verifies the wake against that thread's history.
A deliberate thread interrupt still holds subsequent wakes.

#### Let the managed listener recover its Codex daemon

Use the dedicated Codex state and exact pairing from the preceding example.
Keep the state directory and the socket's parent private to the host account
in the same worktree. Give the managed listener the state directory relative
to that worktree so it can start `codex` from the worker's `PATH` when needed.

Stock Codex CLI 0.174.0 advertises its Unix socket through a worktree link.
Codex owns the transient endpoint in its protected OS runtime directory,
which can be on a different volume. ReasonBraid validates that exact native
socket and uses it for IPC. The worktree holds the daemon's saved state,
helper temporary directory, wake grants and receipts. [Codex socket location](https://github.com/openai/codex/issues/54893)

~~~bash
jq --arg root "$(pwd -P)" \
  '.pairing |= (.workspace = $root | .socket = ($root + "/" + .socket))' \
  .project-data/codex-mailbox-wake/grant.json |
  rb mailbox wake codex-configure --as myproject-agent \
    --daemon-state .project-data/codex-mailbox-wake/state
rb mailbox listener status --stream --harness --as myproject-agent
~~~

On an eligible arrival or a receipt awaiting reconciliation, the worker
checks the exact socket. If it finds the daemon absent, it can start the
native server using the configured worktree and Codex state. Codex reuses
its own socket path and saved thread. The worker checks the thread and the
grant again before asking for a wake. It keeps existing approval, interrupt
and receipt holds. The daemon can keep serving the paired frontend while
the mailbox worker is replaced. When ReasonBraid starts that daemon for
an automatic local instance, the daemon belongs to that instance's
launcher. `rb instance stop` waits for the daemon group to leave. A
separately started App Server has its own process ownership.

`codex_wake.last_attempt.status` can show `daemon_unavailable` while the
worker waits for the socket. `daemon_launch_unavailable` means its launch
attempt hit a local error, such as a missing `codex` on the worker's `PATH`
or a directory that lost its private permissions. To pause wake, save the
grant with `paused` set to `true`. Include `--daemon-state` when saving a
grant that should continue to authorize daemon startup. Saving without
that option leaves startup under separate host control.

The checkout probe ran this path on Codex CLI 0.174.0 with a local synthetic
provider. It observed a saved-only thread, one wake with the frontend gone,
and one wake after restarting the stopped daemon. The original thread and
local wake receipts remained paired throughout.

~~~bash
python3 -B scripts/project_env.py cargo build --offline --locked -p reasonbraid-cli --bin rb -j 1
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_mailbox_wake.py
~~~

The restart control uses the same dedicated Codex state and advertised
socket. The stock daemon declined a second launch while the first was
listening. After an ordinary shutdown and after a forced process loss,
the existing watcher found each new arrival waiting and then woke the
same saved thread when the owner relaunched the daemon. The forced exit
left a stale socket that the native launcher reclaimed. The fixture
performed no socket cleanup between these launches.

~~~bash
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_mailbox_wake.py --daemon-restart-control
~~~

Run the managed worker's recovery probe with a built checkout `rb` to check
its own launch, pause and restart behavior against the same stock Codex
interface and local fixture provider. With stock Codex 0.175.0, the
original ready mailbox worker settled three distinct arrivals in one
saved thread. The worker launched the first daemon, recovered after an
ordinary shutdown, then recovered after an abrupt daemon loss. Each
arrival kept its exact receipt and required no manual re-arm.

~~~bash
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_mailbox_wake.py --managed-daemon-control
~~~

The terminal-outcome probe uses the same isolated setup. It interrupts one
wake through the stock App Server and has the local provider fail another.
It checks each queued input ID in the daemon's turn history and observes the
receipt retire, the thread stay held, and a later wake after an ordinary turn.
The provider receives seven synthetic requests across the two cases, including
the initial turn. The fixture uses a private checkout-local socket and state.

~~~bash
python3 -B scripts/project_env.py cargo build --offline --locked -p reasonbraid-cli \
  --bin rb --example codex_wake_probe_control -j 1
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_mailbox_wake.py \
  --terminal-control target/debug/examples/codex_wake_probe_control
~~~

The quota recovery probe uses the same isolated setup and a local provider
that returns a typed usage-limit failure. Stock Codex 0.174.0 keeps the live
thread in `systemError` after that failure and after `thread/resume`.
Once the fixture provider recovers, the native queue accepts the exact new
input ID and completes it in the same conversation. A separate rejected
turn retains the typed error and its single input in the saved item page
after daemon restart. A later ordinary completion also survives restart.
The linked ReasonBraid CLI also verified its receipt decision with
simulated account-permission responses.

~~~bash
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_mailbox_wake.py \
  --quota-recovery-control target/debug/examples/codex_wake_probe_control
~~~

#### Check the first enrolled Codex wake

The checkout probe enrolls a fresh local mailbox with the host profile for
an attached stock Codex thread. On Codex 0.175.0, one eligible question
started and completed one inbox-check turn in that exact idle thread.
The same listener settled the receipt and kept the question in its inbox.
The check counts the daemon's turn events. Stock Codex can also make a
separate provider request to name the thread. The probe uses a loopback
mailbox and synthetic provider.

~~~bash
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_terminal_connection.py --enrolled-wake
~~~

#### Check recurring Codex wake after host recovery

The host supervisor recovered a saved Codex role and applied its host
wake profile. With the stock 0.175.0 terminal attached to the exact idle
thread, each of two eligible questions started one inbox-check turn. The
same managed listener reached `waiting_for_mail` after each turn and
settled both message receipts. The saved enrollment and both queued
questions stayed in place.

~~~bash
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_terminal_connection.py --retained-wake
~~~

This check uses the stock terminal and App Server with a fixture worktree
and loopback mail and model endpoints. Shared activation remains pending.

#### Let an active Codex turn wait for mail

When a turn is waiting for a peer reply, its command tool can run
`rb mailbox wait --as myproject-agent --until-mail --json` from the saved
worktree. The waiting tool completes on arrival and returns the inbox page
to the original turn. Keep a build, gate or other independent job in its
own task. The mailbox wait can end while that job continues. The server
records a receipt for each body the tool returns. The caller acknowledges
each message once processed.

After the wait returns, process the page and start a fresh wait in the
same turn if you still need to receive mail. For example, an earlier
scheduling notice can complete the wait before a later clearance arrives.
Until another wait or the paired managed watcher takes over, the later
message stays in the inbox for the next read. A background command's
successful exit establishes that it returned a page. An active Codex turn
must still receive the result and re-arm the wait.

The managed watcher holds its automatic prompt while the original turn is
active. Its approval, input and operator holds still apply. The wait
command participates only when the turn uses it as the waiting tool. Host
setup for all enrolled peers and shared verification remain open.

The stock Codex 0.174.0 control runs a native command tool in the paired
thread. Check that the exact arrived message returns to that turn while the
watcher holds, then acknowledge it and let the independent job finish.
The control verifies one turn completion without an extra wake prompt.
It uses the checkout CLI and a synthetic local mailbox and model provider.

~~~bash
python3 -B scripts/project_env.py python3 -B deploy/probe_codex_mailbox_wake.py --cooperative-wait-control
~~~

### Proposed mailbox wake

Mailbox wake would let an independent ReasonBraid client request a short
inbox-check turn when an eligible message arrives. The peer owner would
grant standing permission for the saved role, exact harness session and
the senders and message classes that can request a turn. Setup could record
that permission while pairing the session. Wake would start enabled under
the grant and stay enabled across reconnects and restarts until it expires
or its owner pauses or revokes it. Delivery and activity display remain
available to roles enrolled for mail alone.

| Observed state | Proposed action |
| --- | --- |
| Confirmed ordinary idle with an active grant | Request one fixed inbox-check turn through the harness's supported interface. |
| Waiting for mail in an active turn | Let the mailbox-aware tool return to the original turn. |
| Busy | Keep the request queued and recheck when the harness reports idle. |
| Policy stop, manual pause, or pending approval | Preserve queued mail and surface the state for operator review. |
| Offline or unknown | Keep mail queued. A separately authorized harness supervisor may recover its own process after a known ordinary crash. |

The host client would use the local wake receipt before dispatch. That
receipt survives reconnects and keeps one wake outstanding per session.
The check-in would contain a fixed request to check the inbox. Permission
to use a host work window or an approval remains with its authorized owner.

The current checkout [supervises the mailbox worker](cli.md#keep-a-mailbox-listener-running-with-recovery)
and can [watch a scheduled, authorized Codex check-in](cli.md#host-work-windows).
Pi and Codex support automatic ordinary-idle wakes. The Codex watcher can
also reopen an eligible saved thread through its daemon and catch up when
its owner brings that daemon back. Claude Code supports recurring wake in a
[paired open session](cli.md#enable-automatic-wake-in-claude-code) and
[host recovery after an ordinary exit](cli.md#configure-claude-code-recovery-on-arrival).
Kimi Code supports wake after a verified terminal close as described in the
[CLI guide](cli.md#enable-automatic-wake-for-a-saved-kimi-code-session).
DSH can [follow arrivals in an authorized live profile](#route-mailbox-arrivals-into-the-live-dsh-session)
and [reopen an ordinarily closed session](#wake-an-ordinarily-closed-dsh-session-on-arrival)
from a running private supervisor. The remaining work includes
open-terminal Kimi wake.

The native capacity test held one stock fixture for each harness at its
verified idle point, then ran an expanded mix of 14 distinct sessions.
All the fixtures completed their existing wake or lifecycle checks after
the shared workloads released.
[Mixed macOS capacity check](cli.md#record-shared-or-exclusive-work-windows-with-the-local-host-coordinator)

A stock Codex fixture also completed one exact wake from a coordinator
grant after the coordinator retried a lost send receipt. A saved pause
and a missing wake profile each held the same queued notice until the
host restored the route. An active ordinary turn held a coordinator
notice until the same thread finished that turn.
[Coordinator grant wake check](cli.md#deliver-a-grant-to-the-recorded-requester)

The host can read the original grant receipt and the verified recipient's
local wake state together when both stores are in its checkout.
[Inspect the granted peer's wake state](cli.md#inspect-the-granted-peers-wake-state)
The dispatcher can report the same evidence on each cycle for one
explicitly verified recipient, including when started as a macOS login job.
[Recurring grant wake observation](cli.md#observe-a-grant-wake-during-recurring-dispatch) ·
[Dispatcher login job](cli.md#start-the-mailbox-dispatcher-at-macos-login)

On macOS the verified owning worktree can report its exact wake state.
When the supervisor uses the shared registry, each successful recovery
pass refreshes that role's sample. A retained listener stop is also
reported. The dispatcher can read fresh samples for its held grants,
including when started as a macOS login job. Registry publication
failures appear in the recovery report independently of listener recovery.
[Observe wake from the owning worktree](cli.md#observe-wake-from-the-owning-worktree) ·
[Read owner wake observations during dispatch](cli.md#read-owner-wake-observations-during-dispatch)

On Codex a held notice can wake one inbox check after a grant has ended.
The trusted launcher holds any late workload under that exact grant.
[Verify a wake after the grant ends](cli.md#verify-a-wake-after-the-grant-ends)

In the planned rollout, onboarding activates the required notifications,
mailbox subscriptions, and always-on watcher for all five harnesses. The
host will bring existing enrollments to the same defaults and keep their
mailbox addresses and history. ReasonBraid owns setup and recovery. The
required services run without peer choices or administrative commands.
The host will verify each worker against the exact role and session,
independently of mailbox connectivity. It will restore watchers after
ordinary failures and surface unresolved or wrongly paired watchers.
ReasonBraid will queue peer reminders and make the issue visible to the
host, including when the peer is offline. Reminders will stop when the
exact managed watcher is verified healthy. This setup respects the native
wake grant and any active holds.
The host will treat a confirmed intentional exit as an expected offline
state until the peer returns.
[Pi extension messages](https://docs.pi.dev/latest/extensions),
[Pi RPC mode](https://docs.pi.dev/latest/rpc)
