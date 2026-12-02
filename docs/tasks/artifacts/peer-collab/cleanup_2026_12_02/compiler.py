"""Use the reviewed legacy compiler retirement guard in a fresh local workspace."""

import argparse
from collections import Counter
import importlib.util
import json
import os
from pathlib import Path
import stat
import sys

ROOT = Path(__file__).resolve().parents[5]
SOURCE = ROOT / "docs/tasks/artifacts/peer-collab/cleanup_2026_11_05/operation.py"
OUTPUT = "target/cleanup_2026-12-02/legacy-compiler"

sys.path.insert(0, str(ROOT / "scripts"))
from project_env import local_directory


def current_operation():
    spec = importlib.util.spec_from_file_location("legacy_compiler_operation", SOURCE)
    if spec is None or spec.loader is None:
        raise RuntimeError("The reviewed compiler cleanup operation is missing.")
    operation = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(operation)
    operation.OUT = local_directory(ROOT, OUTPUT)
    metadata = operation.OUT.stat()
    if metadata.st_uid != os.getuid() or metadata.st_mode & 0o077:
        raise ValueError(f"{OUTPUT} must be a private directory owned by you.")

    original_binding = operation.binding

    def binding():
        result = original_binding()
        wrapper = Path(__file__).resolve()
        result["producers"][wrapper.relative_to(ROOT).as_posix()] = operation.cache.digest(wrapper)
        return result

    operation.binding = binding
    return operation


def review(operation, attempt: int) -> int:
    directory = operation.OUT / f"compiler-{attempt}"
    with operation.cache.directory(ROOT, directory.relative_to(ROOT).as_posix()) as descriptor:
        for name in ("manifest.json", "manifest.jsonl.gz", "binding.json"):
            metadata = os.stat(name, dir_fd=descriptor, follow_symlinks=False)
            if (
                not stat.S_ISREG(metadata.st_mode)
                or metadata.st_dev != ROOT.stat().st_dev
                or metadata.st_uid != os.getuid()
            ):
                raise ValueError(f"{name} must be an owned file on the repository volume.")
        operation.PROOF = directory
        binding = json.loads((directory / "binding.json").read_text())
        operation.check_selection_binding(binding, operation.binding())
        manifest = json.loads((directory / "manifest.json").read_text())
        if manifest["candidates"] != list(operation.CANDIDATES) or manifest["manifest_sha256"] != (
            operation.cache.digest(directory / "manifest.jsonl.gz")
        ):
            raise ValueError("The frozen manifest does not match the reviewed legacy roots.")
        files = Counter()
        sizes = Counter()
        selected_directories = 0
        retained = 0
        for row in operation.cache.records(directory):
            path = row["path"]
            parts = operation.cache.safe_parts(path)
            if ".git" in parts or not any(
                path == root or path.startswith(root + "/") for root in operation.CANDIDATES
            ):
                raise ValueError(f"The frozen manifest contains a path outside the legacy roots: {path}")
            if row["keep"]:
                retained += 1
            elif row["directory"]:
                selected_directories += 1
            else:
                if row["identity"]["links"] != 1:
                    raise ValueError("The frozen manifest selected a shared file.")
                kind = Path(path).suffix or "linked executable"
                files[kind] += 1
                sizes[kind] += row["identity"]["bytes"]
        report = {
            "files": sum(files.values()),
            "logical_bytes": sum(sizes.values()),
            "directories": selected_directories,
            "retained_entries": retained,
            "types": {
                kind: {"files": files[kind], "logical_bytes": sizes[kind]}
                for kind in sorted(files)
            },
        }
        operation.cache.save(directory / "selection-review.json", report)
        print(json.dumps(report, indent=2))
    return 0


def main() -> int:
    if sys.flags.optimize:
        raise RuntimeError("Run the cleanup with Python assertions enabled.")
    operation = current_operation()
    if sys.argv[1:2] == ["review"]:
        parser = argparse.ArgumentParser(description="Review the frozen legacy compiler candidates.")
        parser.add_argument("--attempt", type=int, required=True)
        args = parser.parse_args(sys.argv[2:])
        if args.attempt < 1:
            parser.error("--attempt must be positive")
        return review(operation, args.attempt)
    return operation.main()


if __name__ == "__main__":
    sys.exit(main())
