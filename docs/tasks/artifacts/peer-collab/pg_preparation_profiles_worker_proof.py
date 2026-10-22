"""Qualify the two published profiles worker requirements with owned PG data."""

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import stat
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
from project_env import ROOT, local_directory, project_environment, toolchain_directory
import run_pg_tests as runner

TESTS = (
    "the_r2_acquisition_persists_the_served_document_s_own_evidence",
    "the_r2_mismatch_refusal_persists_neither_snapshot_nor_derivation",
)
SUMMARY = re.compile(
    r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; "
    r"(\d+) measured; (\d+) filtered out;", re.MULTILINE,
)


def write_json(path, value):
    pending = path.with_suffix(".next")
    pending.write_text(json.dumps(value, indent=2) + "\n")
    os.replace(pending, path)


def pin(path):
    with path.open("rb") as stream:
        before = os.fstat(stream.fileno())
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
        after = os.fstat(stream.fileno())
    assert (before.st_ino, before.st_size, before.st_mtime_ns) == (
        after.st_ino, after.st_size, after.st_mtime_ns,
    ), "artifact changed while hashing"
    assert stat.S_ISREG(after.st_mode) and after.st_dev == ROOT.stat().st_dev
    return {"path": path.relative_to(ROOT).as_posix(), "bytes": after.st_size,
            "sha256": digest, "mode": after.st_mode & 0o777}


def verify_case(path, name, present, missing_relative):
    text = path.read_text()
    summaries = list(SUMMARY.finditer(text))
    assert len(summaries) == 1, "one completed native summary required"
    summary = list(summaries[0].groups())
    expected = ["ok", "1", "0", "0", "0"] if present else ["FAILED", "0", "1", "0", "0"]
    assert summary[:5] == expected, summary
    starts = list(re.finditer(r"^test (\S+) \.\.\. ", text, re.MULTILINE))
    assert len(starts) == 1 and starts[0].group(1) == name, "exact intended test required"
    statuses = re.findall(r"^(ok|FAILED|ignored)\s*$", text[starts[0].end():summaries[0].start()], re.MULTILINE)
    assert statuses == ["ok" if present else "FAILED"], statuses
    if not present:
        assert "the extraction worker is absent at" in text
        assert missing_relative in text, "refusal must name the controlled missing worker"
    return {"summary": summary, "named_result": {name: statuses[0]},
            "scope": "one exact native test; other profiles cases intentionally filtered"}


def main():
    custody = local_directory(ROOT, "target/peer_pg_preparation_r0752")
    bank = json.loads((custody / "fixed_v2_inputs.json").read_text())

    def verify_sources():
        for name, expected in bank["inputs"].items():
            actual = pin(ROOT / name)
            assert {key: actual[key] for key in ("bytes", "sha256")} == expected, name

    progress = {"driver_pid": os.getpid(), "producer_sha256": pin(Path(__file__))["sha256"],
                "phase": "preflight", "cases": [], "qualified": False,
                "scope": "four exact profiles worker controls, not the full profiles suite"}
    cluster = None
    code = 1
    handlers = {sig: signal.getsignal(sig) for sig in runner.TERMINAL_SIGNALS}

    def record():
        write_json(custody / "worker_proof_progress.json", progress)

    def preparation_started(pid):
        progress.update({"phase": "workspace-preparation", "preparation_pid": pid})
        record()

    try:
        for sig in runner.TERMINAL_SIGNALS:
            signal.signal(sig, runner.interrupted)
        verify_sources()
        ambient = dict(os.environ)
        environment = project_environment(ROOT, ambient, toolchain_directory(ROOT, ambient))
        progress["preparation_command"] = ["cargo", "build", "--workspace", "--bins", "--locked"]
        record()
        prepared = runner.run_command(progress["preparation_command"], environment, started=preparation_started)
        progress["preparation_exit"] = prepared.returncode
        record()
        assert prepared.returncode == 0, "required full preparation failed"
        worker = ROOT / "target/debug/reasonbraid-extract"
        assert not worker.is_symlink() and worker.is_file(), "prepared worker must be a local regular file"
        worker_pin = pin(worker)
        missing_parent = local_directory(ROOT, "target/peer_pg_preparation_r0752/controlled_worker")
        missing = missing_parent / "absent-extractor"
        assert not missing.exists() and not missing.is_symlink()
        missing_relative = missing.relative_to(ROOT).as_posix()
        progress.update({"worker_after_preparation": worker_pin,
                         "missing_worker_relative": missing_relative, "phase": "cluster-start"})
        record()
        cluster = runner.Cluster(ROOT, runner.pg_tools(environment), environment)
        progress.update({"cluster": cluster.relative, "port": cluster.port})
        record()
        cluster.start()
        progress["postgres_pid"] = cluster.process.pid
        for present in (True, False):
            for name in TESTS:
                label = ("present-" if present else "missing-") + str(TESTS.index(name) + 1)
                cluster.env["R2_WORKER_BIN"] = str(worker if present else missing)
                command = ["cargo", "test", "--locked", "-p", "reasonbraid-server", "--test", "profiles",
                           "--", name, "--exact", "--nocapture", "--test-threads=1"]
                progress.update({"phase": "case-running", "current_case": label,
                                 "current_test": name, "current_command": command})
                record()
                print(f"worker-proof: running {label} {name}", flush=True)
                cluster.receipt["command"] = "worker-proof " + label + " " + name
                try:
                    observed = cluster.run_test_command(command)
                except (OSError, runner.RunnerError):
                    cluster.unsafe_cleanup = True
                    raise
                cluster.receipt.update({"command_exit": observed,
                                        "state": "ready" if observed == 0 else "command-failed"})
                cluster.record()
                source = ROOT / cluster.receipt["command_log"]
                retained = custody / f"worker_{label}.log"
                shutil.copyfile(source, retained)
                row = {"label": label, "test": name, "worker_present": present,
                       "expected_exit": 0 if present else 101, "observed_exit": observed,
                       "command": command, "raw": pin(retained)}
                progress["cases"].append(row)
                record()
                assert observed == row["expected_exit"], f"unexpected native exit in {label}"
                row.update(verify_case(retained, name, present, missing_relative))
                assert pin(worker) == worker_pin, "prepared worker changed during the matched cases"
                assert not missing.exists() and not missing.is_symlink()
                verify_sources()
                progress["phase"] = "case-qualified"
                record()
        progress["qualified"] = True
        code = 0
    except KeyboardInterrupt:
        code = 130
        progress["error"] = "interrupted; owned cleanup required"
    except (AssertionError, OSError, ValueError, runner.RunnerError, subprocess.TimeoutExpired) as error:
        progress["error"] = str(error)
        print(f"worker-proof: refused: {error}", file=sys.stderr, flush=True)
    finally:
        with runner.uninterrupted_cleanup():
            if cluster:
                try:
                    # The expected negative controls remain stopped evidence.
                    cluster.finish(False)
                    progress["cluster_stopped"] = True
                except (OSError, runner.RunnerError) as error:
                    code = 1
                    progress["qualified"] = False
                    progress["cleanup_error"] = str(error)
            progress.update({"phase": "complete", "driver_exit": code})
            record()
            write_json(custody / "worker_proof_result.json", progress)
        for sig, handler in handlers.items():
            signal.signal(sig, handler)
    print(json.dumps({"qualified": progress["qualified"], "driver_exit": code,
                      "cases": len(progress["cases"]), "cluster": progress.get("cluster")}), flush=True)
    return code


if __name__ == "__main__":
    raise SystemExit(main())
