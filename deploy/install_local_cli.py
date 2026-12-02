#!/usr/bin/env python3
"""Install the prepared CLI on this user's existing PATH."""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]


def owned_directory(path: Path, device: int | None = None) -> None:
    info = path.lstat()
    if (not stat.S_ISDIR(info.st_mode) or info.st_uid != os.geteuid()
            or info.st_mode & 0o022 or (device is not None and info.st_dev != device)
            or os.path.lexists(path / ".git")):
        raise ValueError(f"Expected an owned directory at {path}.")


def on_path(directory: Path) -> bool:
    entries = (Path(value) for value in os.get_exec_path() if value)
    return any(entry.is_absolute() and entry.resolve() == directory for entry in entries)


def check_launcher(directory: Path, binary: Path) -> Path:
    owned_directory(directory)
    if not on_path(directory):
        raise ValueError(f"{directory} is not on PATH. Select an existing PATH directory with --bin-dir.")
    if any(parent != ROOT and os.path.lexists(parent / ".git")
           for parent in (directory, *directory.parents)):
        raise ValueError("Select a PATH directory outside other Git worktrees.")
    launcher = directory / "rb"
    if os.path.lexists(launcher) and not (launcher.is_symlink() and launcher.readlink() == binary):
        raise ValueError(f"A different rb already exists at {launcher}.")
    selected = shutil.which("rb")
    if selected and Path(selected).resolve() != binary:
        raise ValueError(f"PATH currently selects a different rb at {selected}.")
    return launcher


def publish_cli(source: Path, binary: Path) -> str:
    device = ROOT.stat().st_dev
    for path in (source.parent.parent, source.parent):
        owned_directory(path, device)
    info = source.lstat()
    if (not stat.S_ISREG(info.st_mode) or info.st_dev != device
            or info.st_uid != os.geteuid() or info.st_mode & 0o022 or not os.access(source, os.X_OK)):
        raise ValueError("Prepare an executable ReasonBraid CLI in target/debug/rb first.")
    binary.parent.parent.mkdir(mode=0o700, exist_ok=True)
    owned_directory(binary.parent.parent, device)
    binary.parent.mkdir(mode=0o700, exist_ok=True)
    owned_directory(binary.parent, device)
    if os.path.lexists(binary) and not stat.S_ISREG(binary.lstat().st_mode):
        raise ValueError("The local CLI installation path is already in use.")

    fd, name = tempfile.mkstemp(prefix=".rb-install-", dir=binary.parent)
    prepared = Path(name)
    try:
        with os.fdopen(fd, "wb") as output, source.open("rb") as candidate:
            shutil.copyfileobj(candidate, output)
            output.flush()
            os.fchmod(output.fileno(), 0o700)
            os.fsync(output.fileno())
        help_result = subprocess.run(["rb", "mailbox", "wait", "--help"],
                                     executable=prepared, capture_output=True, timeout=5, check=False)
        if help_result.returncode or b"Usage: rb mailbox wait" not in help_result.stdout:
            raise ValueError("The prepared CLI did not provide the mailbox wait command.")
        with prepared.open("rb") as stream:
            fingerprint = hashlib.file_digest(stream, "sha256").hexdigest()[:12]
        os.replace(prepared, binary)
        return fingerprint
    finally:
        prepared.unlink(missing_ok=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin-dir", type=Path, default=Path.home() / ".local" / "bin",
                        help="An existing directory on your PATH")
    args = parser.parse_args()
    binary = ROOT / ".project-data" / "bin" / "rb"
    try:
        if not args.bin_dir.is_absolute() or args.bin_dir.is_symlink():
            raise ValueError("Select an absolute PATH directory that is not a symlink.")
        launcher = check_launcher(args.bin_dir.resolve(), binary)
        fingerprint = publish_cli(ROOT / "target" / "debug" / "rb", binary)
        if not launcher.is_symlink():
            launcher.symlink_to(binary)
        selected = shutil.which("rb")
        if selected is None or Path(selected).resolve() != binary:
            raise ValueError("Your PATH does not select the installed CLI.")
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"Could not install rb. {error}", file=sys.stderr)
        return 1
    print(f"ReasonBraid CLI {fingerprint} is ready. Run rb mailbox --help.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
