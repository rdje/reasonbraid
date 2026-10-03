---
answers:
  - Which isolated harness profile is selected for the first node integration?
  - How much storage did the qualified guest experiment actually retain?
  - Which platforms and runtime versions have actual evidence?
  - What must still be qualified before the real node can opt in?
---
# The guest profile is a conditional operator choice

- **Type:** `decision + assessment`
- **Date:** `2026-10-03`
- **Owner:** `PEER-COLLAB.4.3.2.2.1.4`, DOC-0269.
- **Status:** select the no-NIC/private-channel Codex guest as the first
  conditional implementation candidate. Production qualification remains false.

The native experiment does not confine inference to an exact endpoint. The
guest experiment does complete actual Codex through one host-authenticated,
fixed/bounded synthetic broker without a NIC or host-directory share. Select
that demonstrated mechanism for the first opt-in implementation, subject to the
remaining executable prerequisites below. This adds no default VM dependency to
the fake node and does not attach existing repository-agent sessions. The host
node retains workload/provider credentials and repository authority; the guest
gets only authorized bounded attempt content and its private disk.

Actual evidence is local Darwin/arm64, QEMU 11.1.1/HVF, Alpine 3.24.2/aarch64,
public Linux Codex 0.160.0 and host curl 8.7.1. The probe configures 2 GiB guest
memory, one CPU and a 1 GiB private root disk plus a read-only driver image.
These are configured resources, not measured peak RSS. TCG, Linux hosts, Intel
macOS, Windows, Claude and different runtime versions have no equivalent actual
qualification in this experiment; the initial launcher must refuse unsupported
profiles before starting a workload rather than fall back to broad host access.
Version changes require revalidation; no hypervisor escape proof is claimed.

`scripts/assess_harness_guest.py` rechecks the completed actual inference judge,
binds the external receipt to the producer's exact attempt receipt, rehashes all
three publisher assets through held descriptors and inventories regular/FIFO
attempt artifacts. Every path prefix and artifact must be free of symlinks and
on the repository device. This read-only census starts no VM or provider.

| Captured storage on 2026-10-03 | Logical bytes | Allocated file-block bytes |
| --- | --- | --- |
| Three shared pinned publisher assets | 248,267,526 | 248,274,944 |
| One completed retained attempt, including boot images/logs | 1,266,903,299 | 667,131,904 |
| Private root disk, included in that attempt | 1,073,741,824 | 473,956,352 |

Allocation uses `st_blocks * 512`, the [documented file-block measure](https://docs.python.org/3/library/os.html#os.stat_result.st_blocks),
separately from logical size. It excludes directory/filesystem metadata and is
not a proof of exclusive physical extents, peak RAM, preparation time, SLO or
production per-attempt cost. This retained sample's QEMU duration is 2.287
seconds excluding preparation. No projection to concurrent production load or
live provider price follows from it. The pinned assets plus this retained
attempt account for about 873 MiB of file-block allocation; that footprint must
be visible to an operator before selecting the optional profile.

Reproduce the captured census with the retained actual receipt:

```bash
python3 -B scripts/project_env.py python3 -B scripts/assess_harness_guest.py \
  target/peer_harness_guest_inference_mcp_final.json
```

`target/peer_harness_guest_assessment_final.json` holds exact file rows and sums.
Two controls pass, zero fail/skip: independently known binary/sparse-file bytes,
native block totals, symlink/path/type/digest refusal and unqualified receipt
refusal. Log: `target/peer_harness_guest_assessment_controls_final.log`. The
producer, script and pinned assets make this capture reproducible; its numbers
remain a dated sample, never a hand-maintained declaration of current storage.

## Required implementation order

| Boundary still due | Executable owner and acceptance |
| --- | --- |
| Prepared runtime and private same-volume storage | `.4.3.2.2.2.1`: fixed operator-owned assets/profile, protected owner/mode/ACL and held-path validation, no symlink/mount escape; unsafe/unsupported/missing state refuses. Bound preparation and attempt storage without deleting evidence or global/shared caches. |
| Real endpoint and credential boundary | `.4.3.2.2.2.2`: fixed operator-selected TLS endpoint/model, just-in-time local credential reference outside the guest/argv, no subscription-login relay; strict text/function input semantics prevent provider-side URL/tool fetch paths. Fixture scope stays explicit; real credential acquisition needs its own authority/access. |
| Authoritative receipts and admitted spend | `.4.3.2.2.2.3`: host broker records provider IDs/usage for the exact attempt, finite aggregate calls/tokens/bytes/deadline; guest console/body cannot authorize settlement. Missing receipts remain conservative unknown, failed/cancelled admitted calls retain charge, no automatic ambiguity retry. |
| Trusted launcher lifecycle | `.4.3.2.2.2.4`: bounded host logs/console/structured output and process cleanup, fixed guest config/channel, actual startup/refusal/cancellation; no credential-sensitive diagnostic emission. No unlimited console file or unbounded image preparation becomes a production guarantee. |
| Compiled-in adapter integration | `.4.3.2.2.2.5`: existing SDK contract and supervisor, truthful capability/incarnation facts, fake compatibility and focused strict Rust lint/conformance. Imported tools or a read-only declaration never substitute for runtime evidence. |
| Actual hostile-model action boundary | `.4.3.2.3`: model-directed permitted actions and denied host/network/config alternatives through the actual profile; reconcile the doctrine's current premises. |
| Both node budgets and operator selection | `.4.3.3`: central and local denials start zero children, journal and recovery boundaries preserved, operator-only opt-in; no peer-selected endpoint/profile/credential. |
| Live qualification | `.4.3.4`: separate authorized bounded provider receipt and truthful cost confidence; the present synthetic usage is test data. |

These requirements preserve `ROADMAP.md` §§11, 14 and 16 and DOC-0260; they do
not reinterpret resolver ADR-018 as a harness certification or claim the
downloaded-plugin ladder from ADR-027 for arbitrary code. Reusing verified public
CLI/OS binaries is not an implementation-source inspection, detached signature
or secure-boot proof. No Rust runtime adapter, node option, live provider,
release/security gate or overall status category changes in this assessment.
