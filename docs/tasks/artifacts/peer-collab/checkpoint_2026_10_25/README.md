# Checkpoint currency baseline — October 25, 2026

Owner: `PEER-COLLAB.4.3.2.2.2.3.38.1`, DOC0312.
Named original: `b7709ada7db55dbe2cfc2b7aa017c1772c056716`.
Custody: `target/checkpoint_currency_2026-10-25/`.

The original baseline is immutable. baseline.py refuses a changed revision,
changed source inputs or an existing output namespace. It inspects the actual
public checkpoint list, parses current CI with the installed Ruby YAML reader,
and invokes only Make dry-runs. It never executes a checkpoint step, compiler,
PG collection, browser or remote CI. The Ruby/Python/Make/Git executables are
read-only installed tool inputs; all generated data stays in the repository.

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/checkpoint_2026_10_25/baseline.py
```

That command is a replay of the named original, not a check of later repaired
code. Read existing evidence before any replay. The successful baseline driver
finds two desired assertion failures: missing required browser wrapper and
missing complete-reference build. Seven existing wiring checks pass. It does
not report two failed native tests or a count of historically skipped outcomes.
The repaired-plan copy is counterfactual only. Three plan faults and three
malformed public-list copies demonstrate the predicates' refusal behavior.

The source bank holds twelve inputs and the exact producer identity; command
stdout/stderr and all four actual exits are retained. Original checkpoint/PG
child-directory identities stay exact. Focused Git histories prove that the
checkpoint source is unchanged since its October 2 introduction, when CI already
contained the browser launcher. The complete-reference CI change is October 24.
Neither a whole-history audit nor current full-CI qualification follows.

After the book's baseline note changes, the newly owned publish_reference.py
uses a separate publication namespace. Its owner/output-path delta against the
qualified DOC0311 producer has an exact inverse. It preserves that producer and
all old evidence, checks the same unchanged 521 runtime inputs and API archive,
uses the exclusive writer lock and index-last publication, and qualifies the
current complete book graph with four copied faults. It does not rerun an old
checkpoint main or claim fresh Rustdoc. Run it only after the narrative renderer
has finished; another standalone make book afterwards replaces the composed API
with instructions and needs a separately owned composition.

Repair, actual full local CI and push/remote consumption are distinct children
.38.2, .38.3 and .38.4, each committed separately. The external read-only root
watch is .39; no external app or repository is changed by this baseline.
