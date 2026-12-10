"""Verify and open host mailbox paths within the selected Git worktree."""

from contextlib import contextmanager
import os
from pathlib import Path
import stat
import subprocess
import sys

from harness_private_store import Directory, ROOT


def git_at_worktree(path, *arguments):
    env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
    env.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
    return subprocess.run(["git", *arguments], cwd=path, env=env, capture_output=True,
                          stdin=subprocess.DEVNULL, timeout=5)


def require_named_worktree(path, root):
    if not os.path.samestat(root.check(), path.stat(follow_symlinks=False)):
        raise ValueError("The current Git worktree changed during inspection.")


@contextmanager
def current_worktree():
    """Anchor the host's explicitly selected current Git worktree."""
    if sys.platform not in ("darwin", "linux"):
        raise ValueError("Worktree supervision requires macOS or Linux.")
    path = Path.cwd()
    device = ROOT.stat().st_dev
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
    with Directory(fd, device, "", private=False) as root:
        try:
            marker = os.stat(".git", dir_fd=root.fd, follow_symlinks=False)
        except FileNotFoundError as error:
            raise ValueError("Start at the exact Git worktree root.") from error
        if (not (stat.S_ISDIR(marker.st_mode) or stat.S_ISREG(marker.st_mode))
                or marker.st_uid != os.geteuid() or marker.st_dev != device):
            raise ValueError("The current Git worktree marker must be an owned same-volume file or directory.")
        result = git_at_worktree(path, "rev-parse", "--show-toplevel")
        if result.returncode != 0 or result.stdout != os.fsencode(path) + b"\n":
            raise ValueError("Start at the exact Git worktree root.")
        require_named_worktree(path, root)
        yield path, root


def local_path(value, worktree=None):
    if not isinstance(value, str) or not value:
        raise ValueError("a catalog path must be a nonempty string")
    path = Path(value)
    if path.is_absolute() or ".." in path.parts:
        raise ValueError("catalog paths must be relative to the repository")
    root = ROOT if worktree is None else worktree[0]
    return root / path


@contextmanager
def worktree_root(worktree=None):
    if worktree is None:
        with Directory.root() as root:
            yield ROOT, root
        return
    path, root = worktree
    require_named_worktree(path, root)
    yield path, root
    require_named_worktree(path, root)


@contextmanager
def worktree_directory(path, worktree=None, *, private=False):
    with worktree_root(worktree) as (root_path, root):
        relative = path.relative_to(root_path).as_posix()
        if relative == "." and not private:
            yield root
        else:
            with root.walk(relative, private=private) as directory:
                yield directory


def require_ignored_paths(worktree, *paths):
    if worktree is None:
        return
    with worktree_root(worktree) as (root_path, _):
        for path in paths:
            relative = path.relative_to(root_path).as_posix()
            result = git_at_worktree(root_path, "check-ignore", "--quiet", "--", relative)
            if result.returncode != 0:
                raise ValueError(f"Generated worktree paths must be Git-ignored: {relative}.")
