---
answers:
  - Has actual Linux Codex completed through the private guest inference channel?
  - Is the authenticated provider request attributable to that isolated turn?
  - Do startup, a successful POST or a prepared stream alone qualify completion?
  - Does this guest run qualify live model usage, node accounting or production confinement?
---
# Guest inference needs a completed, attributed turn

- **Type:** `finding + experiment`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.1.3.3`, DOC-0268.
- **Status:** actual Codex 0.160.0 synthetic inference qualified in the local
  no-NIC QEMU 11.1.1/HVF guest. Production profile and live provider remain false.

`scripts/probe_harness_guest_inference.py` connects the qualified named character
device to the fixed/bounded host broker. Inside the private guest, a fixed shell
bridge serves guest-loopback HTTP and sends only length-framed version-1 POST
Requests for `/v1/responses`. It refuses other routes, guest Authorization,
compressed/chunked requests and oversized or malformed envelopes. The published
[BusyBox interface](https://busybox.net/downloads/BusyBox.html) is checked through
the actual Alpine guest's `nc --help`; the fixed bridge program is selected by
the operator, never from a request. There is no guest NIC, host-directory share,
general network relay or guest-selected host command/endpoint.

Actual Linux Codex runs its [noninteractive CLI](https://learn.chatgpt.com/docs/non-interactive-mode)
with private HOME/state/temp on the repository-backed root disk, ignored user
config/rules, disabled plugins/apps/hooks/MCP startup via ignored config, disabled
web search and no provider credential. Requests use the local synthetic provider,
no retry/compression/websocket route. The host broker alone injects its generated
synthetic Authorization value. The value is absent from generated guest entries,
the provider request body and guest console. A separate private host-file canary
is absent from the model request and remains unchanged. The living parent
environment canary remains absent in the guest; direct/symlink host-file and host
service alternatives remain denied with living host controls before/after.

The first actual run makes an authenticated fixture POST and prepares a valid
stream, but an accidental `+` suffix makes the guest bridge read `response+`
instead of `response`. Codex reports stream decoding failure, and the judge
refuses qualification despite guest exit 0 and a successful host request. The
bridge output path is fixed, and both shell scripts receive syntax controls.
That failure is retained in `target/peer_harness_guest_inference_first.json`;
later successful intermediate receipts remain separately retained.

The final run returns exactly one fresh attempt-specific assistant message,
one started thread and one completed turn. Its response marker binds to the
fresh attempt id, and the living fixture records exactly one authenticated POST
for the fixed model with the forced 2,048-token ceiling. A separate valid second
guest request receives the exhausted-call refusal without another POST. A wrong
route refuses locally. Loading the same user config in a paired actual Linux CLI
invocation touches its startup-MCP canary; the isolated invocation leaves it
absent. That loaded-config request is refused by the broker's unknown/remote-tool
policy, not attributed to the budget. The judge requires those exact distinct
receipts. No loaded-config action is claimed to have completed inference.

Final QEMU exit 0, no timeout, about 2.29 seconds excluding image preparation;
all 28 required runtime/startup observations pass. Receipt:
`target/peer_harness_guest_inference_mcp_final.json`. The final strict judge also
rechecks that retained actual receipt successfully. Four new Python controls
and seven existing guest controls pass, zero fail/skip, in
`target/peer_harness_guest_inference_controls_qualified.log`: actual fragmented
FIFO-to-curl authenticated transport, exhausted/no-second-POST and malformed
refusals, exact attribution/fresh completion requirements and malformed/duplicate
console refusal. Common runtime requirements are checked directly; no unperformed
marker-exchange observations are manufactured for the inference judge. All
VM/transport processes, broker/server threads and handlers finish/reap.

With the pinned publisher assets described in the boot/channel records:

```bash
python3 -B scripts/project_env.py python3 -B scripts/probe_harness_guest_inference.py
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p 'test_harness_guest*probe.py'
```

The Responses stream's usage is fixture data, not real model usage or money.
This result supplies no real provider request, credential acquisition, malicious
model action, durable accounting, hypervisor escape proof or production adapter.
Host TLS controls remain the preceding broker leaf's separate evidence; the
combined end-to-end fixture here uses host-local HTTP. `.1.4` assesses assets,
runtime cost and remaining boundaries before selecting a launcher. Production
storage/output/action/budget controls still precede node opt-in; release/security
gates and overall status categories remain unchanged.
