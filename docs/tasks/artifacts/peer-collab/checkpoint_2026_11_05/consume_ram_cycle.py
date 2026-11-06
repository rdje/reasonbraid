#!/usr/bin/env python3
"""Consume the RAM-interrupted clean cycle without inventing missing receipts."""

from fractions import Fraction
import hashlib
import json
from pathlib import Path
import re


ROOT = Path(__file__).resolve().parents[5]
RUN = ROOT / "target/checkpoint/20261106T062546Z-a44e21ee-jem7b9ew"
GUARD = ROOT / "target/checkpoint-retry_2026-11-06/cycle-hxarlnwc"
BROWSER = ROOT / "target/ci-browser/mac-arm64-3x73tf__/browser.json"


def main():
    summary = json.loads((RUN / "summary.json").read_text())
    receipts = [json.loads(line) for line in (RUN / "receipts.jsonl").read_text().splitlines()]
    guard = json.loads((GUARD / "receipt.json").read_text())
    assert summary["clean_tree"] and not summary["skipped"]
    assert summary["result"] is None and summary["stopped_at"] is None
    assert summary["passed"] == ["01-build"]
    assert [(r["step"], r["rc"]) for r in receipts] == [("01-build", 0)]
    assert receipts[0]["revision"] == summary["revision"] and receipts[0]["clean_tree"]
    assert guard["reason"] == "ram_rising_above_90" and guard["child_exit"] == -15
    assert guard["ram_policy"] == "above90_three_increasing_v1"
    memory = [json.loads(line) for line in (GUARD / "events.jsonl").read_text().splitlines()]
    memory = [r for r in memory if r["kind"] == "memory"]
    def fraction(row):
        return Fraction(row["total_bytes"] - row["available_bytes"], row["total_bytes"])
    final = [fraction(r) for r in memory[-3:]]
    assert len(final) == 3 and all(r > Fraction(9, 10) for r in final)
    assert final[0] < final[1] < final[2]
    browser = json.loads(BROWSER.read_text())
    assert browser["state"] == "preflight"
    assert [(r["phase"], r["state"]) for r in browser["children"]] == [("download", "started")]
    assert "exit_code" not in browser["children"][0]
    assert "handoff: OK" in (GUARD / "handoff-after-stop.log").read_text()
    logs = {}
    for name in ("01-build.log", "02-check.log"):
        data = (RUN / name).read_bytes()
        logs[name] = {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}
    text = (RUN / "02-check.log").read_text()
    assert "cargo clippy --all-targets --all-features -- -D warnings" in text
    assert "ci_browser.py --timeout 5400 -- cargo test --all" in text
    assert not re.search(r"^\s*Running (unittests|tests/)|^test result:", text, re.MULTILINE)
    post = json.loads((GUARD / "post-stop-memory.json").read_text())
    result = {
        "revision": summary["revision"], "scope": "interrupted; no full checkpoint pass",
        "actual_receipts": receipts, "driver_summary": summary, "guard": guard,
        "logs": logs, "memory_samples": len(memory),
        "final_three_used_percent": [float(100 * r) for r in final],
        "observed_used_percent": [float(100 * min(map(fraction, memory))),
                                  float(100 * max(map(fraction, memory)))],
        "browser_receipt": str(BROWSER.relative_to(ROOT)),
        "browser_download_terminal_status": "not recorded; preserve started receipt",
        "post_stop_used_percent": [r["used_percent"] for r in post],
        "step02_completion_receipt": "absent", "steps03_through08_ran": False,
        "rust_test_results_captured": False, "native_handoff": "OK",
        "original_causes_open": True, "cycle_authority_remains": True,
    }
    (GUARD / "consumed-review.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
