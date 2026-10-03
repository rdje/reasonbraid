---
answers:
  - Does a read-only Codex sandbox hide a node's workload key?
  - Does declaring tool_support false disable a harness's internal tools?
  - What did the restricted-read command profile actually qualify?
  - When may rb-node expose real-adapter selection?
---
# Read-only harness commands still read host data

- **Type:** `finding + decision`
- **Date:** `2026-10-03`
- **Status:** `active` — offline command-profile measurement only.
- **Owner / source:** `PEER-COLLAB.4.3.1`, DOC-0262; enforcement and full-harness
  qualification are owned next by `.4.3.2`, before node opt-in in `.4.3.3`.

The installed versions are Codex `0.160.0` and Claude Code `2.1.288`. Local state
was selected under `target/harness-boundary-probes` for the retained version/help
receipts; no authentication file or live credential was inspected. These versions
are not newly live-qualified adapters. The historical live records remain dated
at Codex `0.153.4` / Claude `2.1.263`.

The current [Codex non-interactive interface](https://learn.chatgpt.com/docs/non-interactive-mode)
still documents JSONL, ephemeral runs and configuration controls. The
[CLI reference](https://learn.chatgpt.com/docs/developer-commands?surface=cli)
defines `--sandbox` for model-generated commands and exposes the public command
sandbox helper. Thus the adapter's declaration is not an OS boundary.
The [permissions specification](https://learn.chatgpt.com/docs/permissions)
supports restricted reads with minimal runtime roots and workspace rules;
[sandboxing](https://learn.chatgpt.com/docs/sandboxing) describes native enforcement.
Claude's [CLI reference](https://code.claude.com/docs/en/cli-reference) and installed
help retain restricted/empty-tool controls and document separate MCP/configuration
controls. No complete Claude runtime confinement is measured here.

`scripts/probe_harness_boundary.py` runs only the installed Codex public helper
and a trusted synthetic child, never a provider. The ordinary read-only mode
reads an owner-private synthetic node-key file by direct path and through a
workspace symlink, inherits a synthetic environment marker and executes
`/usr/bin/true`. Writes and connection to the local listening canary are denied.
No other repository or actual secret is accessed.

The restricted candidate denies root reads, admits minimal OS runtime and the
resolved Python installation as explicit read-only toolchain input, admits only
the private workspace as read-only, disables network and filters the child
environment. The child reads its permitted input and executes its positive
subprocess control, while direct/redirected private reads, both writes,
environment marker and local connection are denied. The first candidate could
not launch the symlinked interpreter (exit 71), which proves no confinement;
resolving that installed executable enabled the positive control. One tracked
judge control refuses failed startup, denied permitted input and redirected leaks.

Receipt: `target/peer_harness_boundary_final.json`; version/help receipt:
`target/harness-boundary-probes/help-receipt.json`. Generated paths are runtime
derived on this repository's volume. The instrument explicitly refuses other
host platforms rather than implying Linux qualification.

**Selected next experiment:** enforce a restricted-read boundary around the
complete harness, with a private per-attempt workspace, fixed local launch/config
and explicit environment. Qualify actual startup/config/MCP/plugin behavior,
provider network access and separate credential containment before opt-in.
Retain the adapter's original narrow inner flags; they cannot substitute for
the outer boundary. A failed or unsupported profile refuses before dispatch.
Model-directed commands remain possible inside permitted confines, so the
action-boundary qualification must cover that surface and cannot infer absence
from `tool_support: false`.

This does not qualify a complete harness, provider authentication or live usage;
it grants no repository-write authority and promotes no release/security gate.
