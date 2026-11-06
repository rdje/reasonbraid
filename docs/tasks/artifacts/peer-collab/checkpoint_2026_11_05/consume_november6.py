#!/usr/bin/env python3
"""Consume the frozen November 6 checkpoint attempt; never launch or retry it."""

import hashlib
import json
from pathlib import Path
import re


ROOT = Path(__file__).resolve().parents[5]
RUN = ROOT / "target/checkpoint/20261106T054433Z-65419997-xvemgjqi"
GUARD = ROOT / "target/checkpoint-retry_2026-11-06/retry-eeghl58u"


def main():
    summary = json.loads((RUN / "summary.json").read_text())
    receipts = [json.loads(line) for line in (RUN / "receipts.jsonl").read_text().splitlines()]
    guard = json.loads((GUARD / "receipt.json").read_text())
    assert summary["clean_tree"] and not summary["skipped"]
    assert summary["result"] == "stopped" and summary["stopped_at"] == "02-check"
    assert [(r["step"], r["rc"]) for r in receipts] == [("01-build", 0), ("02-check", 2)]
    assert all(r["revision"] == summary["revision"] and r["clean_tree"] for r in receipts)
    assert guard["reason"] == "completed" and guard["child_exit"] == 1
    assert guard["ram_policy"] == "above90_three_increasing_v1"
    logs = {}
    for receipt in receipts:
        path = RUN / receipt["log"]
        data = path.read_bytes()
        logs[receipt["step"]] = {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}
    text = (RUN / "02-check.log").read_text()
    outcomes = re.findall(
        r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;.*$",
        text, re.MULTILINE,
    )
    failures = re.findall(r"^---- (.+) stdout ----$", text, re.MULTILINE)
    assert set(failures) == {
        "a_replayed_decision_dispatches_however_old_the_first_delivery_was",
        "host_budget_holds_are_finite_atomic_frozen_and_restart_conservative",
    }
    assert len(failures) == 2
    assert text.count('value: "one delivery cursor carried conflicting authorization"') == 2
    totals = dict(zip(("passed", "failed", "ignored"),
                      (sum(int(row[i]) for row in outcomes) for i in (1, 2, 3))))
    assert totals["failed"] == 2
    memory = [json.loads(line) for line in (GUARD / "events.jsonl").read_text().splitlines()]
    memory = [row for row in memory if row["kind"] == "memory"]
    used = [100 * (row["total_bytes"] - row["available_bytes"]) / row["total_bytes"]
            for row in memory]
    browser = json.loads((ROOT / "target/ci-browser/mac-arm64-j_p5jqdd/browser.json").read_text())
    assert browser["version_verified"] and browser["exit_code"] == 101
    assert all(c["state"] == "reaped" for c in browser["children"])
    assert [(c["phase"], c["exit_code"]) for c in browser["children"]] == [
        ("download", 0), ("version", 0), ("command", 101),
    ]
    assert "handoff: OK" in (GUARD / "handoff-after-checkpoint.log").read_text()
    result = {"revision": summary["revision"], "summary": summary,
              "receipts": receipts, "logs": logs, "rust_summary_count": len(outcomes),
              "rust_totals": totals, "failures": failures,
              "memory_samples": len(memory), "observed_used_percent": [min(used), max(used)],
              "guard_reason": guard["reason"], "guard_child_exit": guard["child_exit"],
              "steps03_through08_ran": False, "causal_or_publication_authority": False}
    (GUARD / "consumed-review.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
