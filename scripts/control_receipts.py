"""Conservative same-unit reuse for explicitly reviewed deterministic controls.

Unknown/native/VM/network controls always run. Initially reviewed controls are
the isolated change-view and task-acceptance banks. Declare their entire
project input closure here; changes to this runner invalidate every receipt.
"""

from __future__ import annotations

import base64
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import shutil
import stat
import subprocess
import sys
import sysconfig
import tempfile

from project_env import local_directory

CACHEABLE = {
    "test_change_views.py": (
        "scripts/tests/test_change_views.py", "scripts/build_change_views.py",
        "scripts/leaf_reader.py", "scripts/project_env.py",
    ),
    "test_task_acceptance.py": (
        "scripts/tests/test_task_acceptance.py", "scripts/check_task_acceptance.sh",
        "scripts/leaf_reader.py", "scripts/project_env.py",
        ".doctrine/conditional_evidence.txt", ".doctrine/code_paths.txt",
        ".doctrine/acceptance_labels.txt", ".doctrine/evidence_tokens.txt",
    ),
}
RUNNER_INPUTS = ("scripts/control_receipts.py", "scripts/check_script_controls.py",
                 "scripts/run_python_tests.py")
MAX_RECEIPT = 4 * 1024 * 1024


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def file_identity(path: Path) -> tuple:
    with path.open("rb") as source:
        before = os.fstat(source.fileno())
        body = source.read()
        after = os.fstat(source.fileno())
    def stamp(info):
        return (info.st_dev, info.st_ino, info.st_mode, info.st_size,
                info.st_mtime_ns, info.st_ctime_ns)
    if not stat.S_ISREG(before.st_mode) or stamp(before) != stamp(after):
        raise ValueError("control input changed while fingerprinting")
    return (*stamp(after), digest(body))


def fingerprint(root: Path, module: str, command: list[str], *, staged: bool) -> str | None:
    if module not in CACHEABLE:
        return None
    inputs = {}
    for name in (*RUNNER_INPUTS, *CACHEABLE[module]):
        path = root / name
        if path.is_symlink() or not path.resolve().is_relative_to(root.resolve()):
            raise ValueError(f"control input escapes repository: {name}")
        if path.stat().st_dev != root.stat().st_dev:
            raise ValueError(f"control input leaves repository volume: {name}")
        inputs[name] = file_identity(path)
        if staged:
            indexed = subprocess.run(["git", "show", f":{name}"], cwd=root,
                                     capture_output=True, check=True).stdout
            if digest(indexed) != inputs[name][-1]:
                raise ValueError(f"control input differs from the staged version: {name}")
    head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=root,
                          capture_output=True, check=True).stdout.decode().strip()
    tools = {}
    for tool in ("python3", "git", "bash", "awk", "sed", "grep", "sort", "cut",
                 "paste", "tail", "cat", "mktemp", "rm", "dirname", "tr", "wc",
                 "head", "chmod", "mkdir"):
        found = shutil.which(tool)
        if not found:
            raise ValueError(f"control runtime missing: {tool}")
        tools[tool] = file_identity(Path(found).resolve())
    # Read-only installed Python runtime, including the unittest implementation.
    # Exclude packages the reviewed standard-library-only control cannot import.
    library = Path(sysconfig.get_path("stdlib"))
    stdlib = {}
    for directory, children, files in os.walk(library):
        children[:] = sorted(d for d in children if d not in {"site-packages", "__pycache__"})
        for name in sorted(files):
            if name.endswith(".py"):
                path = Path(directory) / name
                stdlib[str(path.relative_to(library))] = file_identity(path)
    # Hook index/prefix plumbing is represented by the verified input blobs and
    # HEAD. Other environment values are hashed, never saved as plaintext.
    env = {k: v for k, v in os.environ.items() if k not in {"GIT_INDEX_FILE", "GIT_PREFIX", "_"}}
    state = {"inputs": inputs, "command": command, "head": head, "tools": tools,
             "python": sys.version, "stdlib": stdlib, "platform": tuple(platform.uname()),
             "python_loader": {"cache_prefix": sys.pycache_prefix,
                               "dont_write_bytecode": sys.dont_write_bytecode,
                               "isolated": sys.flags.isolated,
                               "ignore_environment": sys.flags.ignore_environment,
                               "no_site": sys.flags.no_site},
             "environment": env, "root": (root.stat().st_dev, root.stat().st_ino),
             "identity": (os.getuid(), os.geteuid())}
    return digest(json.dumps(state, sort_keys=True).encode())


def load(root: Path, key: str | None, command: list[str]) -> bytes | None:
    if key is None:
        return None
    directory = local_directory(root, "target/control-receipts")
    path = directory / f"{key}.json"
    try:
        info = path.stat()
        if (path.is_symlink() or not stat.S_ISREG(info.st_mode)
                or info.st_dev != root.stat().st_dev or info.st_size > MAX_RECEIPT):
            return None
        value = json.loads(path.read_text())
        if (value["key"] != key or value["args"] != command
                or type(value["returncode"]) is not int or value["returncode"] != 0):
            return None
        elapsed = value["elapsed_seconds"]
        if type(elapsed) not in {int, float} or not math.isfinite(elapsed) or elapsed < 0:
            return None
        output = base64.b64decode(value["output"], validate=True)
        if digest(output) != value["output_sha256"]:
            return None
        return output
    except (OSError, ValueError, KeyError, TypeError):
        return None


def save(root: Path, key: str | None, command: list[str], output: bytes, elapsed: float) -> None:
    if key is None:
        return
    value = json.dumps({"key": key, "args": command, "returncode": 0,
                        "elapsed_seconds": elapsed, "output": base64.b64encode(output).decode(),
                        "output_sha256": digest(output)}) + "\n"
    if len(value.encode()) > MAX_RECEIPT:
        return
    directory = local_directory(root, "target/control-receipts")
    fd, name = tempfile.mkstemp(prefix="receipt-", dir=directory)
    path = Path(name)
    with os.fdopen(fd, "w") as out:
        try:
            out.write(value)
            out.flush()
            os.replace(path, directory / f"{key}.json")
        finally:
            if path.exists() and os.path.samestat(path.stat(), os.fstat(out.fileno())):
                path.unlink()
