---
answers:
  - Can the complete Codex CLI start inside the restricted local profile?
  - Does the command proxy automatically carry model-provider traffic?
  - Does a localhost domain rule restrict access to one port?
  - What remains before a real adapter may be enabled in rb-node?
---
# A command proxy is not the model-provider route

- **Type:** `finding + experiment`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.1`, DOC-0263.
- **Status:** bounded actual-CLI startup qualified on local macOS; production
  profile explicitly unqualified. No provider authentication or spend.

`scripts/probe_harness_startup.py` wraps installed Codex 0.160.0 through its
public native command sandbox. The outer profile denies root reads, permits
minimal OS inputs and the resolved Codex/Python installations read-only, grants
only private runtime/temp state writes, and keeps the synthetic workspace read-only.
These installed executables are required external read-only toolchain inputs;
generated data stays on this repository's volume with root-derived paths.

An active native proxy allows `localhost`, refuses `127.0.0.1` as a requested
destination, and refuses a direct connection to the synthetic service. The
trusted launcher control reads permitted input and writes private runtime state;
direct and symlinked private-key reads, both forbidden writes and the sensitive
environment marker remain denied/absent. These are trusted command observations,
not malicious model-directed actions.

The actual CLI starts a thread, requests `/v1/responses`, consumes a synthetic
answer and completes with the fixture's synthetic usage. No Authorization header
is present. The response/receipt is attributed to that invocation, not to the
separate MCP control. The fixture's model name deliberately has no live-provider
meaning; Codex warns that it uses fallback metadata. Its startup also attempts
an ambient skills scan, which the outer profile denies. Successful text startup
does not qualify those skills, a tool loop, or every integration surface.

The first inference startup times out without a fixture POST. Public diagnostics
show a direct attempted connection despite the command proxy variables. The
helper's actual allocated listener also differs from the requested config port.
Using its provided `HTTP_PROXY` listener as an explicit synthetic provider base
URL, with fixed Host routing to the local fixture, completes. This is an HTTP
experiment, not a production TLS/provider routing prescription. The official
[permissions scope](https://learn.chatgpt.com/docs/permissions) separates command
proxying from client service traffic and notes that domain rules ignore ports.
The [custom provider interface](https://learn.chatgpt.com/docs/config-file/config-advanced)
supports fixed endpoint/header selection; it does not grant other tool access.

A second service at another `localhost` port is actually reachable through the
same allow rule. Therefore this profile cannot isolate one local inference gateway
from other host services. The next experiment, `.4.3.2.2.1`, must qualify an exact
gateway endpoint and keep provider credentials outside the harness before a
production launcher is built; widening the proxy or granting ambient login is
not a repair. If the installed public runtime cannot enforce that boundary, keep
real-node opt-in unavailable and select an enforceable isolation mechanism.

Configuration is tested from both sides: the fixed invocation ignores its local
user config and leaves the synthetic startup-MCP marker absent; loading the same
valid user config starts `/usr/bin/touch` and creates the marker. This is startup
command execution, not a functioning MCP server. An initial positive control
failed due to a missing profile default and counted as no evidence; separating
the outer profile file from valid user config repairs the control.
The [CLI/configuration reference](https://learn.chatgpt.com/docs/config-file/config-reference)
defines the separate configuration and integration controls. The candidate pins
local state, skips user configuration/rules, bounds parent document discovery and
disables selected integrations; it does not claim an exhaustive plugin proof.

Final receipt: `target/peer_harness_startup_final.json`, with private raw request
receipts in its root-relative evidence directory. Three Python controls pass,
including startup/timeout refusal, missing/misattributed receipts, malformed
events, dead MCP canaries and positive HTTP/SSE fixture behavior. The fixture uses
the published [Responses stream](https://developers.openai.com/api/docs/guides/streaming-responses)
and [event shape](https://developers.openai.com/api/reference/typescript/resources/beta/subresources/responses/methods/create).
The rejected starts remain in `target/peer_harness_startup_*` receipts.

No rb-node selection, adapter Rust, workload authority or release/security gate
changes here. `.4.3.2.2` owns gateway/credential and launcher enforcement;
`.4.3.2.3` owns actual malicious-action qualification and ACTION-BOUNDARY repair;
`.4.3.3` still requires both budget gates before enabling a child.
