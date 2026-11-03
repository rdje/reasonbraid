# Serial-bootstrap checkpoint diagnosis — November 3, 2026

Owner: `PEER-COLLAB.4.4.13.2.2.2.2.2.1` / R1196.
Actual results and acceptance live in the owning change record. Fresh historical
custody: `target/checkpoint_serial_bootstrap_2026-11-03/`.

Run the native diagnostic from the repository root:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/checkpoint_2026_11_03/serial_exchange.py
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/checkpoint_2026_11_03/serial_exchange.py --trace
```

The first ordinary socket-pair contrast narrows the claim. The transferred-slot
contrast uses the unchanged fixed test receiver, actual ordered rights, original
socket pairs and pipes, capacity1/8, exact bytes and EOF reports. Immediate close,
shutdown-and-close and shutdown-with-original-retention are distinct observations.
Three retained attempts per capacity are selected; this is a diagnostic, not an
all-host stability or product qualification. Read each actual child status and
exchange result: driver exit0 alone is never the verdict. `--trace` uses an owned
wrapper around the unchanged receiver's exact reads and records actual socket
metadata/results; tracing can affect scheduling. It changes no production factory.

The installed Python interpreter and native local socket/process APIs are
necessary external toolchain inputs. All project outputs stay on the repository
volume. The test-only driver owns and consumes each child and endpoint, including
bounded-error cleanup; it grants no source work, native receipt or Node authority.

The earliest four observations suggested shutdown alone fixed premature EOF.
`native-exchange-final.log` falsified that hypothesis. Preserve that reversal;
the repair instead holds actual sockets through the peer report and child exit.
The accidental `fixed-repeat-1.log` uses the OLD unchanged full-feature binary
26c6fecc3837f55f and is another baseline failure, never a repaired result.
`actual-fixed-repeat-{1,2}.log` names the new focused binary9512dccc364d69f2
printed by Cargo in `fixed-focused.log`. Native command receipts distinguish them.
