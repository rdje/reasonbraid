---
answers:
  - What does an original staged guest call offer contain?
  - Can a guest-call digest or copied scope authorize provider execution?
  - Does encoding a staged call renew its original preparation lifetime?
---
# Original staged guest call metadata

Owner: PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.1; REASONBRAID-REPAIR-0840.

Context: a00d7587/R0839 host-selected policy follows original protected request/
FIFO foundations. Broker2 is split into metadata codec1, Rust policy decoder2
and explicitly versioned original broker/channel lifecycle3. Original Node hold3,
fixed protected producer/Dispatch/completion4, uncertain custody5, execution/
reply/outer join4 and native4.4 remain separate. Existing protocol1 does not
accept any execution grant. Current roadmap14/17.4/adapter contracts preserved.

Decision: new harness_guest_call parses an exact bounded protocol2 guest_call
payload. Required fields: scope_id, sequence, work, request_bytes, output_tokens,
request_sha256. Reuse strict JSON, scope identifier, canonical relative paths,
4096-byte private payload bound and existing InputLimits2MiB/2048. Sequence is
positive through i64MAX; digest is lowercase64hex. Frozen slotted labels have
value-free repr. Unknown/missing/duplicate/nonfinite/type/extent/path data refuse.
A raw label encoder length-prefixes validated data; it establishes no source.

GuestRequestInput.offer_frame derives original work/body extent/output cap and
SHA256 under before/after original metadata checks and original deadline/cancel.
It sends no body/model/endpoint/key, does no socket/process/credential I/O and
cannot renew work time. A final source/cancel change refuses before return.
Metadata inspection after expiry remains allowed for cleanup. Encoding may repeat:
no once, replay, channel, original Node authority, hold, marker, usage or outer
result is inferred from data/hash. Trusted callers must retain original owners;
this is not isolation against adversarial Python inside the host process.

Focused python3 -B -m unittest discover -s scripts/tests -p
 test_harness_guest_call.py final818f29 exit=0/full,4tests0.138s; raw/result
 target/guest_call_codec_2026-10-26/final-1. Initial8c8a66 also passes; final
 follows unused-import cleanup only. Actual protected files/missing key+open spy
 and no-runtime spy verify exact length/hash/body/output association and
 immutable repr. Negative matrix covers strict data and exact upper sequence/
 extent boundary. Equal-byte replacement/closed/actual expiry/original cancel
 and encoding-time source/cancel changes refuse, preserving original files.
No Node/provider/VM or broad-native qualification, no repeated larger bank.

Book/live/task/INDEX/pointer sync; unchanged protocol1/public wire/SDK/schema/
commands/macros. No general lesson; scoped fact is promoted here.

Final pages46631c/book64187f/historical API cachebfc99e/diff5ef32e
exit=0 sequentially; no fresh rustdoc/full CI or source changes after final check.
