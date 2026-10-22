#!/usr/bin/env python3
"""Record a scoped loader diagnostic, never a compiler or security verdict.

Run through scripts/project_env.py. The operator supplies an existing build
library below target/; each run owns a fresh same-volume receipt directory.
Only loading/discovery is exercised, not procedural-macro entry points.
The optional compiler arm emits metadata into its own fresh receipt directory.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import signal
import stat
import subprocess
import tempfile
import time


ROOT = Path(__file__).resolve().parents[4]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--library", required=True)
    parser.add_argument("--label", required=True, choices=("sandbox", "native"))
    parser.add_argument("--compiler", action="store_true")
    args = parser.parse_args()
    relative = Path(args.library)
    if (not relative.parts or relative.is_absolute() or ".." in relative.parts
            or relative.parts[0] != "target"):
        parser.error("library must be repository-relative below target/")
    library = ROOT / relative
    for parent in (library, *library.parents):
        if parent == ROOT:
            break
        if parent.is_symlink() or parent.stat().st_dev != ROOT.stat().st_dev:
            parser.error("library path must stay on the repository volume without links")
    if library.suffix != ".dylib" or not stat.S_ISREG(library.stat().st_mode):
        parser.error("library must be a regular dylib")
    custody = ROOT / "target" / "peer_quarantine_r0750"
    if custody.is_symlink():
        parser.error("receipt directory must not be a link")
    custody.mkdir(exist_ok=True)
    if not custody.is_dir() or custody.stat().st_dev != ROOT.stat().st_dev:
        parser.error("receipt directory must stay on the repository volume")
    run = Path(tempfile.mkdtemp(prefix=f"load-{args.label}-", dir=custody))
    print(run.relative_to(ROOT), flush=True)
    started = time.monotonic()
    with (run / "events.jsonl").open("x", encoding="utf-8") as events:
        def record(phase: str, **fields: object) -> None:
            events.write(json.dumps({"phase": phase, "pid": os.getpid(),
                                    "label": args.label,
                                    "elapsed_seconds": time.monotonic() - started,
                                    **fields}, sort_keys=True) + "\n")
            events.flush()
            os.fsync(events.fileno())

        with library.open("rb") as held:
            if not 0 < os.fstat(held.fileno()).st_size <= 256 * 1024 * 1024:
                record("library_refused", detail="library size is outside the bounded probe")
                return 2
            digest = hashlib.file_digest(held, "sha256").hexdigest()
            record("before_compiler" if args.compiler else "before_ctypes",
                   library=str(relative), bytes=os.fstat(held.fileno()).st_size,
                   sha256=digest, producer_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest())
            toolchain = Path(os.environ["RB_READONLY_TOOLCHAIN"])
            if args.compiler:
                source = run / "probe.rs"
                source.write_text("#![allow(unused_imports)]\n#[macro_use]\nextern crate probe_macro;\n")
                command = [str(toolchain / "bin" / "clippy-driver"),
                           str(toolchain / "bin" / "rustc"), "--sysroot", str(toolchain),
                           "--crate-name", "rb_validation_probe", "--crate-type", "lib",
                           "--edition", "2021", "--emit", "metadata", "-D", "warnings",
                           "--extern", f"probe_macro={relative}",
                           "-L", "dependency=target/debug/deps", "--out-dir",
                           str(run.relative_to(ROOT)), str(source.relative_to(ROOT))]
                with (run / "compiler.log").open("xb") as output:
                    child = subprocess.Popen(command, cwd=ROOT, stdout=output,
                                             stderr=subprocess.STDOUT, start_new_session=True)
                    record("compiler_started", child_pid=child.pid, command=command)
                    try:
                        code = child.wait(timeout=30)
                    except subprocess.TimeoutExpired:
                        record("compiler_timeout", limit_seconds=30, child_pid=child.pid)
                        os.killpg(child.pid, signal.SIGTERM)
                        try:
                            child.wait(timeout=5)
                        except subprocess.TimeoutExpired:
                            os.killpg(child.pid, signal.SIGKILL)
                            child.wait()
                        record("compiler_reaped", return_code=child.returncode)
                        return 124
                held.seek(0)
                if hashlib.file_digest(held, "sha256").hexdigest() != digest:
                    record("library_changed")
                    return 2
                record("compiler_exit", return_code=code)
                return code if code >= 0 else 128 - code
            import ctypes

            record("ctypes_ready")
            host = toolchain.name.split("-", 1)[1]
            standard = list((toolchain / "lib" / "rustlib" / host / "lib").glob("libstd-*.dylib"))
            if len(standard) != 1:
                record("sdk_refused", candidates=len(standard))
                return 2
            try:
                sdk = ctypes.CDLL(str(standard[0]), mode=ctypes.RTLD_GLOBAL)
                record("sdk_ready")
                if not os.path.samestat(library.stat(), os.fstat(held.fileno())):
                    record("library_changed")
                    return 2
                loaded = ctypes.CDLL(str(library))
                held.seek(0)
                if hashlib.file_digest(held, "sha256").hexdigest() != digest:
                    record("library_changed")
                    return 2
                record("library_loaded", handle_present=bool(loaded._handle),
                       sdk_handle_present=bool(sdk._handle))
            except OSError as error:
                record("load_error", error=str(error))
                return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
