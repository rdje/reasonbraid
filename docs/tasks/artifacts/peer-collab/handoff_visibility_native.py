"""Qualify the public handoff census with native visibility and one owned holder.

Run with Python -B from the repository. --hold-for-control briefly keeps the
holder alive for a separate restricted invocation; release the unique directory
named by target/handoff_visibility_r0754/active_native.json within 45 seconds.
No host permissions or policy are changed. Failed evidence is retained.
"""

from pathlib import Path
import argparse
import hashlib
import json
import os
import signal
import subprocess
import sys
import tempfile
import time


ROOT = Path(__file__).resolve().parents[4]
CHECKER = ROOT / "scripts/check_no_background_jobs.sh"
PARENT = ROOT / "target/handoff_visibility_r0754"


def pin(path):
    data = path.read_bytes()
    return {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--hold-for-control", action="store_true")
    args = parser.parse_args()
    assert PARENT.resolve().is_relative_to(ROOT)
    PARENT.mkdir(parents=True, exist_ok=True)
    assert PARENT.stat().st_dev == ROOT.stat().st_dev
    run = Path(tempfile.mkdtemp(prefix="native-", dir=PARENT))
    report = {"qualified": False, "commands": [], "checker": pin(CHECKER),
              "producer": pin(Path(__file__)), "run": str(run.relative_to(ROOT))}

    def save():
        (run / "result.json").write_text(json.dumps(report, indent=2) + "\n")

    def call(argv):
        child = subprocess.Popen(
            argv, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            text=True, start_new_session=True,
        )
        try:
            stdout, stderr = child.communicate(timeout=30)
        except BaseException as error:
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            stdout, stderr = child.communicate(timeout=5)
            report["commands"].append({
                "argv": argv, "exit": child.returncode, "stdout": stdout,
                "stderr": stderr, "interruption": type(error).__name__,
            })
            save()
            raise
        item = {"argv": argv, "exit": child.returncode,
                "stdout": stdout, "stderr": stderr}
        report["commands"].append(item)
        save()
        return item

    try:
        own = call(["ps", "-p", str(os.getpid()), "-o", "pid=,lstart=,args="])
        assert own["exit"] == 0 and own["stdout"].split()[0] == str(os.getpid())
        assert call(["bash", "scripts/check_no_background_jobs.sh"])["exit"] == 0
        assert call(["bash", "scripts/check_no_background_jobs.sh", "--self-test"])["exit"] == 0
        with CHECKER.open("rb") as held:
            child = subprocess.Popen(
                [sys.executable, "-B", "-c", "import sys; sys.stdin.buffer.read(1)"],
                cwd=ROOT, stdin=subprocess.PIPE, pass_fds=(held.fileno(),),
                start_new_session=True,
            )
            try:
                identity = call(["ps", "-p", str(child.pid), "-o", "pid=,lstart=,args="])
                assert identity["exit"] == 0 and identity["stdout"].split()[0] == str(child.pid)
                visible = call(["lsof", "-a", "-p", str(child.pid), "-d",
                                str(held.fileno()), "-Fpfn"])
                assert visible["exit"] == 0
                assert "p" + str(child.pid) in visible["stdout"].splitlines()
                assert "n" + str(CHECKER) in visible["stdout"].splitlines()
                blocked = call(["bash", "scripts/check_no_background_jobs.sh"])
                assert blocked["exit"] == 1
                assert any(line.split() and line.split()[0] == str(child.pid)
                           for line in blocked["stdout"].splitlines())
                report["holder"] = {"pid": child.pid, "identity": identity}
                save()
                if args.hold_for_control:
                    (PARENT / "active_native.json").write_text(json.dumps({
                        "run": report["run"], "holder": report["holder"],
                    }, indent=2) + "\n")
                    print("HOLDER_READY " + report["run"], flush=True)
                    deadline = time.monotonic() + 45
                    while not (run / "release").exists():
                        if time.monotonic() >= deadline:
                            raise TimeoutError("separate control did not release the owned holder")
                        time.sleep(0.05)
            finally:
                try:
                    child.communicate(input=b"x", timeout=5)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.communicate(timeout=5)
                report["holder_exit"] = child.returncode
                save()
            assert child.returncode == 0
        assert call(["bash", "scripts/check_no_background_jobs.sh"])["exit"] == 0
        assert report["checker"] == pin(CHECKER)
        report["qualified"] = True
        save()
        print("QUALIFIED " + report["run"])
    except BaseException as error:
        report["error"] = f"{type(error).__name__}: {error}"
        save()
        raise


if __name__ == "__main__":
    main()
