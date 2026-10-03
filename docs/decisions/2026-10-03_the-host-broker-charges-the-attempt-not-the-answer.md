---
answers:
  - Has the typed inference broker made an actual bounded request?
  - Where does the experimental provider credential enter the transport?
  - Do a TLS refusal and an in-flight cancellation restore a call allowance?
  - Does host broker qualification prove an actual guest harness turn?
---
# The host broker charges the attempt, not the answer

- **Type:** `finding + experiment`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.1.3.2`, DOC-0267.
- **Status:** bounded host transport qualified against synthetic loopback
  fixtures. Actual guest inference and production integration remain unqualified.

`scripts/harness_inference_broker.py` accepts one length-framed version-1 JSON
request. The host policy fixes a literal loopback fixture IP/port, POST,
`/v1/responses` and model. Guest data supplies neither destination nor host
command. Unknown routes/fields, duplicate or non-finite JSON, remote provider
tools, untyped local function names and oversized requests refuse before
dispatch. The initial list-valued function name raised TypeError; the new
typing check refuses it. Every fixture-CA path prefix must be repository-local,
same-volume and free of symlinks; the initial lexical check admitted a directory
symlink. The local pre-fix witnesses are retained under
`target/harness-gateway-probes/broker-before/`.

Defaults are one call, 2 MiB request, 1 MiB response and at most 2,048 output
tokens; configuration has finite upper bounds and an absolute monotonic deadline.
Malformed, expired, pre-cancelled or exhausted requests consume no call and make
no POST. Once an attempt is admitted, its call is charged before transport:
TLS failure, host launch failure, upstream refusal and in-flight cancellation
retain that charge. No retry or redirect is enabled. This prototype has an
in-memory counter, not the node's durable reservation or accounting machinery.
Production integration must preserve the existing supervisor's irreversible
dispatch and both budget gates.

The installed public curl interface supplies a total transfer deadline and
ongoing response-size bound. The [curl manual](https://curl.se/docs/manpage.html)
documents that the size bound covers unknown-length transfers from 8.4.0;
the broker refuses older/unrecognized versions. The actual local transport is
`/usr/bin/curl` 8.7.1. Disable ambient curl configuration and proxy routing, allow
only HTTP/HTTPS, use the fixed endpoint and no redirects/retries. A synthetic
Authorization header enters only the host child's stdin/config, never argv or
environment. All request/output/temp files live in private repository-backed
attempt storage; installed curl/OS libraries are read-only toolchain inputs.

Eight controls pass with actual curl and living synthetic HTTP/TLS fixtures.
They verify the authenticated POST, forced output ceiling, argv/environment
credential absence, second-call denial and malformed pre-dispatch refusals.
Unknown-length oversized output, redirect responses and a Unicode-escaped
credential reflection are refused. Only SSE bodies cross the response boundary;
upstream headers and diagnostic text do not. Cancellation and a total deadline
terminate/reap an already-started request. The host's private synthetic TLS
fixture, generated through the public [OpenSSL req interface](https://docs.openssl.org/3.6/man1/openssl-req/),
succeeds with the selected CA and IP name; another CA or a wrong IP certificate
fails before any POST. A forced child-launch OSError returns only the fixed
public refusal and retains its conservative charge.

Reproduce the controls:

```bash
python3 -B scripts/project_env.py python3 -B -m unittest discover \
  -s scripts/tests -p test_harness_inference_broker.py
```

Final result: eight pass, zero fail/skip in
`target/peer_harness_broker_controls_final.log`. The earlier misplaced TLS test
block fails import and is retained separately; it supplies no qualification.
All fixture handlers, server threads and transport children finish/reap. This
result is host-side protocol/transport evidence: `.1.3.3` must still bind it to
the actual guest channel and complete a real Codex turn with an attributed
fixture request. No real API key/provider, credential acquisition, general
secret-transform filter, CA-path race proof, durable accounting, hostile-model
action, hypervisor escape proof or production launcher is qualified here.
No runtime adapter, release/security gate or overall status category changes.
