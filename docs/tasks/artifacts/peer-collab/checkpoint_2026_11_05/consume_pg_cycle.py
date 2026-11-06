#!/usr/bin/env python3
"""Consume the frozen PostgreSQL-stopped cycle without rerunning its commands."""

import hashlib
import json
from pathlib import Path
import re


ROOT = Path(__file__).resolve().parents[5]
RUN = ROOT / "target/checkpoint/20261106T140245Z-c092ae23-x6_wj66z"
GUARD = ROOT / "target/checkpoint-retry_2026-11-06/cycle-3pmmwfzy"
PG = ROOT / "target/pg-tests/run-eajwek0g"


def outcomes(text):
    return re.findall(
        r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;.*$",
        text, re.MULTILINE,
    )


def totals(rows):
    return dict(zip(("passed", "failed", "ignored"),
                    (sum(int(row[i]) for row in rows) for i in (1, 2, 3))))


def main():
    summary = json.loads((RUN / "summary.json").read_text())
    receipts = [json.loads(line) for line in (RUN / "receipts.jsonl").read_text().splitlines()]
    guard = json.loads((GUARD / "receipt.json").read_text())
    scope = json.loads((GUARD / "scope.json").read_text())
    assert summary["clean_tree"] and not summary["skipped"]
    assert summary["result"] == "stopped" and summary["stopped_at"] == "04-pg-demo"
    assert [(r["step"], r["rc"]) for r in receipts] == [
        ("01-build", 0), ("02-check", 0), ("03-python", 0), ("04-pg-demo", 101),
    ]
    assert all(r["revision"] == summary["revision"] and r["clean_tree"] for r in receipts)
    assert scope["revision"] == summary["revision"]
    assert guard["reason"] == "completed" and guard["child_exit"] == 1
    logs = {}
    texts = {}
    for receipt in receipts:
        data = (RUN / receipt["log"]).read_bytes()
        texts[receipt["step"]] = data.decode("utf-8")
        logs[receipt["step"]] = {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}
    rust = outcomes(texts["02-check"])
    python = re.search(r"^Ran (\d+) tests in ([0-9.]+)s$", texts["03-python"], re.MULTILINE)
    assert python and re.search(r"^OK$", texts["03-python"], re.MULTILINE)
    pg_rows = []
    pg_logs = []
    for path in sorted(PG.glob("command-*.log"), key=lambda p: int(p.stem.split("-")[1])):
        data = path.read_bytes()
        rows = outcomes(data.decode("utf-8"))
        assert len(rows) == 1, path
        pg_rows.extend(rows)
        pg_logs.append({"path": str(path.relative_to(ROOT)), "outcomes": rows,
                        "bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()})
    assert pg_rows == outcomes(texts["04-pg-demo"])
    assert len(pg_rows) == 12 and totals(pg_rows)["failed"] == 1
    failed = (PG / "command-12.log").read_text()
    assert re.findall(r"^---- (.+) stdout ----$", failed, re.MULTILINE) == []
    assert "test the_largest_result_a_node_can_produce_is_accepted" in failed
    assert 'kind: BrokenPipe' in failed and 'unknown field `work_kind`' in failed
    pg_receipt = json.loads((PG / "runner.json").read_text())
    assert pg_receipt["state"] == "stopped"
    assert pg_receipt["command_log"] == str((PG / "command-12.log").relative_to(ROOT))
    assert "handoff: OK" in (GUARD / "handoff-after-checkpoint.log").read_text()
    memory = [json.loads(s) for s in (GUARD / "events.jsonl").read_text().splitlines()]
    memory = [r for r in memory if r["kind"] == "memory"]
    used = [100 * (r["total_bytes"] - r["available_bytes"]) / r["total_bytes"] for r in memory]
    browsers = []
    for name, code in (("mac-arm64-p_zmhxo3", 0), ("mac-arm64-wb2053e8", 101)):
        path = ROOT / "target/ci-browser" / name / "browser.json"
        record = json.loads(path.read_text())
        assert record["state"] == "completed" and record["exit_code"] == code
        assert record["version_verified"] and all(r["state"] == "reaped" for r in record["children"])
        browsers.append({"receipt": str(path.relative_to(ROOT)), "exit_code": code})
    result = {"revision": summary["revision"], "summary": summary, "receipts": receipts,
              "logs": logs, "rust_summary_count": len(rust), "rust_totals": totals(rust),
              "python_tests": int(python[1]), "python_seconds": float(python[2]),
              "pg_totals": totals(pg_rows), "pg_logs": pg_logs, "browsers": browsers,
              "memory_samples": len(memory), "observed_used_percent": [min(used), max(used)],
              "native_handoff": "OK", "quiet_window_released_at": "2026-11-06T14:22:12Z",
              "steps05_through08_ran": False, "original_causes_open": True,
              "cycle_authority_remains": True, "publication_authority": False}
    (GUARD / "consumed-review.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
