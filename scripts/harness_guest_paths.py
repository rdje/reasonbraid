"""Bounded lexical guest paths/targets, never host lookup or extraction.

Root '.' is a relative archive-root representation; the caller still admits it
only for a directory. Symlink targets remain literal payload after validation.
"""

from harness_private_store import Refused

MAX_NAME = 1024
MAX_DEPTH = 32


def bounded_ascii(value):
    if (type(value) is not str or not 0 < len(value) <= MAX_NAME
            or "\\" in value or any(ord(c) < 32 or ord(c) > 126 for c in value)):
        raise Refused("bounded guest path alphabet required")
    return value


def archive_name(value):
    name = bounded_ascii(value)
    while name.startswith("./"):
        name = name[2:]
    # Check before trailing-slash/root normalization: '/' must not become '.'.
    if name.startswith("/"):
        raise Refused("absolute guest archive entry refused")
    name = name.rstrip("/")
    if name in ("", "."):
        return "."
    parts = name.split("/")
    if len(parts) > MAX_DEPTH or any(part in ("", ".", "..", ".git") for part in parts):
        raise Refused("guest archive path components refused")
    return name


def link_target(name, target):
    """Return lexical guest-root location, retaining caller's literal target.

    No host filesystem read/write, path resolution or symlink following occurs.
    The trusted caller provides an already-normalized guest entry name.
    """
    if archive_name(name) != name:
        raise Refused("normalized guest link entry required")
    bounded_ascii(target)
    parts = [] if target.startswith("/") else name.split("/")[:-1]
    for part in target.split("/"):
        if part in ("", "."):
            continue
        if part == "..":
            if not parts:
                raise Refused("guest link escapes root")
            parts.pop()
        elif part == ".git":
            raise Refused("guest link Git target refused")
        else:
            parts.append(part)
        if len(parts) > MAX_DEPTH:
            raise Refused("guest link depth refused")
    return "/" + "/".join(parts)
