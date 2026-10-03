#!/usr/bin/env python3
"""Finite public-format census of pinned tar distributions, no extraction."""

from collections import Counter
import hashlib
import json
import os
import sys
import tarfile
import time
import uuid

from harness_guest_assets import ASSETS
import harness_gzip_stream as gzip_stream
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_runtime_profile import PinnedAsset
from probe_harness_gzip_stream import NAMES

MAX_ENTRIES = 8192
MAX_METADATA = 16384
MAX_EXPANDED = 512 * 1024 * 1024
METADATA_TYPES = (b"x", b"g", b"L", b"K")
PUBLIC_TYPES = (b"0", b"\0", b"1", b"2", b"5")


class Observed:
    def __init__(self, source):
        self.source, self.count, self.hasher = source, 0, hashlib.sha256()

    def read(self, size):
        if type(size) is not int or not 0 <= size <= gzip_stream.CHUNK:
            raise store.Refused("bounded census read required")
        data = self.source.read(size)
        self.count += len(data)
        self.hasher.update(data)
        if self.count > MAX_EXPANDED:
            raise store.Refused("census expansion refused")
        return data

    def exact(self, size):
        if type(size) is not int or not 0 <= size <= gzip_stream.CHUNK:
            raise store.Refused("bounded census field required")
        result = bytearray()
        while len(result) < size:
            data = self.read(size - len(result))
            if not data:
                raise store.Refused("truncated census field")
            result.extend(data)
        return bytes(result)

    def skip(self, size):
        if type(size) is not int or not 0 <= size <= MAX_EXPANDED - self.count:
            raise store.Refused("bounded census body required")
        while size:
            data = self.exact(min(size, gzip_stream.CHUNK))
            size -= len(data)


def pax_keys(data):
    keys, offset = set(), 0
    while offset < len(data):
        separator = data.find(b" ", offset, min(len(data), offset + 10))
        if separator < 0 or not data[offset:separator].isdigit():
            raise store.Refused("PAX census record length refused")
        size = int(data[offset:separator])
        if not separator - offset + 3 <= size <= len(data) - offset:
            raise store.Refused("PAX census record extent refused")
        row = data[separator + 1:offset + size]
        key, equals, _ = row[:-1].partition(b"=")
        if row[-1:] != b"\n" or not equals or not 0 < len(key) <= 128:
            raise store.Refused("PAX census keyword refused")
        try:
            name = key.decode("ascii")
        except UnicodeError as error:
            raise store.Refused("PAX census keyword encoding refused") from error
        if any(not (c.isalnum() or c in "_.-") for c in name):
            raise store.Refused("PAX census keyword alphabet refused")
        keys.add(name)
        if len(keys) > 32:
            raise store.Refused("PAX census keyword count refused")
        offset += size
    return keys


def raw_census(reader):
    source = Observed(reader)
    types, dialects, keys = Counter(), Counter(), set()
    count, max_metadata, body_bytes, binary_numeric = 0, 0, 0, 0
    while True:
        header = source.exact(512)
        if header == b"\0" * 512:
            if source.exact(512) != b"\0" * 512:
                raise store.Refused("two-block tar end marker required")
            tail = 1024
            while True:
                data = source.read(gzip_stream.CHUNK)
                if not data:
                    break
                if any(data):
                    raise store.Refused("nonzero tar end padding refused")
                tail += len(data)
            if source.count % 512:
                raise store.Refused("aligned tar padding required")
            break
        count += 1
        if count > MAX_ENTRIES:
            raise store.Refused("raw tar census entry limit reached")
        try:
            member = tarfile.TarInfo.frombuf(header, "utf-8", "strict")
        except (tarfile.HeaderError, UnicodeError, ValueError) as error:
            raise store.Refused("public tar header census refused") from error
        if member.type not in PUBLIC_TYPES + METADATA_TYPES:
            raise store.Refused("unmeasured tar census type refused")
        raw_type = header[156:157]
        if raw_type != member.type:
            raise store.Refused("raw/public type census disagreement")
        types[raw_type.hex()] += 1
        dialects[header[257:265].hex()] += 1
        binary_numeric += int(any(header[offset] & 128 for offset in (100, 108, 116, 124, 136)))
        if len(dialects) > 4 or not 0 <= member.size <= MAX_EXPANDED - source.count:
            raise store.Refused("bounded tar census dialect/size required")
        if member.type in METADATA_TYPES:
            if member.size > MAX_METADATA:
                raise store.Refused("tar census metadata bound reached")
            max_metadata = max(max_metadata, member.size)
            data = source.exact(member.size)
            if member.type in (b"x", b"g"):
                keys.update(pax_keys(data))
                if len(keys) > 32:
                    raise store.Refused("archive PAX key bound reached")
        else:
            body_bytes += member.size
            source.skip(member.size)
        source.skip(-member.size % 512)
    return {"raw_headers": count, "types_hex": dict(types), "magic_version_hex": dict(dialects),
            "pax_keywords": sorted(keys), "maximum_metadata_body_bytes": max_metadata,
            "binary_numeric_headers": binary_numeric, "nonmetadata_body_bytes": body_bytes,
            "trailing_zero_bytes": tail, "decoded_bytes": source.count,
            "decoded_sha256": source.hasher.hexdigest(), "gzip": reader.receipt()}


def canonical_guest_name(name):
    """Census normalization only, never resolve/create a host pathname."""
    if not isinstance(name, str) or not 0 < len(name.encode("utf-8")) <= 1024:
        raise store.Refused("bounded guest census name required")
    while name.startswith("./"):
        name = name[2:]
    name = name.rstrip("/")
    if name in ("", "."):
        return "."
    if name.startswith("/") or "\\" in name or any(ord(c) < 32 or ord(c) > 126 for c in name):
        raise store.Refused("guest census name alphabet refused")
    parts = name.split("/")
    if len(parts) > 32 or any(part in ("", ".", "..", ".git") for part in parts):
        raise store.Refused("guest census path components refused")
    return name


def guest_link_target(name, target):
    """Lexical guest-root assessment only; preserve the literal archive target.

    Absolute targets start at the guest root. Relative targets start at the
    containing guest directory. No host path lookup or symlink following occurs.
    """
    if (not isinstance(target, str) or not 0 < len(target.encode("utf-8")) <= 1024
            or "\\" in target or any(ord(c) < 32 or ord(c) > 126 for c in target)):
        raise store.Refused("bounded guest link alphabet required")
    parts = [] if target.startswith("/") else name.split("/")[:-1]
    for part in target.split("/"):
        if part in ("", "."):
            continue
        if part == "..":
            if not parts:
                raise store.Refused("guest link escapes root")
            parts.pop()
        elif part == ".git":
            raise store.Refused("guest link Git target refused")
        else:
            parts.append(part)
        if len(parts) > 32:
            raise store.Refused("guest link depth refused")
    return "/" + "/".join(parts)


def logical_census(reader):
    source = Observed(reader)
    types, pax, seen, symlink_paths = Counter(), set(), {}, set()
    count, max_name, max_link, total_body, max_body, absolute_links, parent_links, hardlinks = (0,) * 8
    examples = []
    with tarfile.open(fileobj=source, mode="r|", bufsize=gzip_stream.CHUNK,
                      stream=True, encoding="utf-8", errors="strict") as archive:
        for member in archive:
            count += 1
            if count > MAX_ENTRIES:
                raise store.Refused("logical tar census entry limit reached")
            name = canonical_guest_name(member.name)
            if name in seen:
                raise store.Refused("duplicate logical census name refused")
            if member.type not in PUBLIC_TYPES or member.sparse is not None:
                raise store.Refused("logical census type/sparse refused")
            if not 0 <= member.size <= MAX_EXPANDED or not 0 <= member.mode <= 0o7777:
                raise store.Refused("logical census size/mode refused")
            if len(member.linkname.encode("utf-8")) > 1024 or len(member.pax_headers) > 32:
                raise store.Refused("logical census link/PAX bound reached")
            seen[name] = member.type
            types[member.type.hex()] += 1
            pax.update(member.pax_headers)
            if len(pax) > 32:
                raise store.Refused("logical census PAX count refused")
            max_name = max(max_name, len(member.name.encode("utf-8")))
            max_link = max(max_link, len(member.linkname.encode("utf-8")))
            total_body += member.size
            max_body = max(max_body, member.size)
            if total_body > MAX_EXPANDED:
                raise store.Refused("logical census body total refused")
            if member.issym():
                guest_link_target(name, member.linkname)
                symlink_paths.add(name)
                absolute_links += int(member.linkname.startswith("/"))
                parent_links += int(".." in member.linkname.split("/"))
                if (member.linkname.startswith("/") or ".." in member.linkname.split("/")) and len(examples) < 8:
                    examples.append({"name": name, "target": member.linkname})
            if member.islnk():
                target = canonical_guest_name(member.linkname)
                if target not in seen or seen[target] not in (b"0", b"\0") or target == name:
                    raise store.Refused("forward/nonregular hardlink census refused")
                hardlinks += 1
        # Public streaming iterator stops at tar EOF, not necessarily gzip EOF.
        while source.read(gzip_stream.CHUNK):
            pass
    symlink_ancestors = sum(any("/".join(name.split("/")[:i]) in symlink_paths
                                for i in range(1, len(name.split("/")))) for name in seen)
    return {"logical_entries": count, "types_hex": dict(types), "pax_keywords": sorted(pax),
            "maximum_name_bytes": max_name, "maximum_link_bytes": max_link,
            "file_body_bytes": total_body, "maximum_file_body_bytes": max_body,
            "absolute_symlinks": absolute_links, "parent_relative_symlinks": parent_links,
            "backward_regular_hardlinks": hardlinks, "entries_beneath_symlink": symlink_ancestors,
            "guest_link_targets_lexically_within_root": True,
            "link_examples": examples, "decoded_bytes_read": source.count,
            "decoded_sha256": source.hasher.hexdigest(),
            "gzip": reader.receipt(), "strict_parser_qualified": False}


def worker(name):
    if name not in NAMES:
        raise store.Refused("fixed publisher tar census input required")
    result = {"name": name, "input_bytes": ASSETS[name][0], "input_sha256": ASSETS[name][1]}
    with store.Directory.root() as root, root.walk("target/harness-gateway-probes/assets", private=True) as assets:
        with PinnedAsset(assets, name, ASSETS[name]) as asset:
            for kind, census in (("raw", raw_census), ("logical", logical_census)):
                asset.check(); os.lseek(asset.fd, 0, os.SEEK_SET)
                with os.fdopen(os.dup(asset.fd), "rb") as source:
                    reader = gzip_stream.Reader(source, compressed_bytes=asset.size,
                                                maximum_expanded_bytes=MAX_EXPANDED,
                                                deadline=time.monotonic() + 35, cancel=lambda: False)
                    result[kind] = census(reader)
                asset.check()
    print(json.dumps(result, sort_keys=True))


def histogram(value, allowed, total):
    return (isinstance(value, dict) and set(value) <= allowed
            and all(gzip_stream.integer(count, 1, MAX_ENTRIES) for count in value.values())
            and sum(value.values()) == total)


def qualifies(result):
    try:
        if (result["scope"] != "native-pinned-tar-contract-census" or result["launch_qualified"] is not False
                or result["strict_parser_qualified"] is not False or result["host_profile"] != "darwin-27.0-arm64"
                or type(result["vm_children"]) is not int or result["vm_children"] != 0
                or type(result["provider_calls"]) is not int or result["provider_calls"] != 0
                or set(result["assets"]) != set(NAMES)):
            return False
        for name in NAMES:
            row = result["assets"][name]
            child, archive = row["child"], row["archive"]
            if (archive["name"] != name or type(archive["input_bytes"]) is not int
                    or archive["input_bytes"] != ASSETS[name][0] or archive["input_sha256"] != ASSETS[name][1]
                    or child["outcome"] != "completed" or type(child["child_exit"]) is not int or child["child_exit"] != 0
                    or child["direct_child_reaped"] is not True or child["group_signals_confirmed"] is not True
                    or child["output_complete"] is not True or child["strength"] != "monitored"
                    or child["accounting_scope"] != "trusted-direct-process" or child["hard_caps"] is not False
                    or child["final_cpu_observed"] is not True or child["launch_qualified"] is not False
                    or row["stderr_empty"] is not True
                    or type(child["sample_count"]) is not int or child["sample_count"] < 2
                    or child["cpu_guard_seconds"] != 30 or child["footprint_guard_bytes"] != 256 * 1024 * 1024
                    or not monitor.finite(child["cpu_observed_seconds"], 0, 30)
                    or type(child["footprint_max_observed_bytes"]) is not int
                    or not 0 < child["footprint_max_observed_bytes"] < 256 * 1024 * 1024
                    or child["peak_memory_bytes"] is not None or child["process_tree_cpu_seconds"] is not None
                    or child["process_tree_memory_bytes"] is not None):
                return False
            raw, logical = archive["raw"], archive["logical"]
            for key in ("raw_headers", "decoded_bytes", "nonmetadata_body_bytes", "trailing_zero_bytes"):
                if not gzip_stream.integer(raw[key], 1, MAX_EXPANDED):
                    return False
            for key in ("logical_entries", "decoded_bytes_read", "file_body_bytes", "maximum_file_body_bytes"):
                if not gzip_stream.integer(logical[key], 1, MAX_EXPANDED):
                    return False
            if (not gzip_stream.integer(raw["raw_headers"], 1, MAX_ENTRIES)
                    or not gzip_stream.integer(logical["logical_entries"], 1, MAX_ENTRIES)
                    or logical["strict_parser_qualified"] is not False
                    or raw["nonmetadata_body_bytes"] != logical["file_body_bytes"]
                    or raw["decoded_bytes"] != logical["decoded_bytes_read"]
                    or raw["decoded_sha256"] != logical["decoded_sha256"]
                    or not isinstance(raw["decoded_sha256"], str) or len(raw["decoded_sha256"]) != 64
                    or any(c not in "0123456789abcdef" for c in raw["decoded_sha256"])
                    or raw["decoded_bytes"] % 512 or raw["trailing_zero_bytes"] < 1024):
                return False
            for census in (raw, logical):
                frame = census["gzip"]
                if (frame["complete"] is not True or frame["refused"] is not False
                        or frame["launch_qualified"] is not False or type(frame["compressed_read_bytes"]) is not int
                        or frame["compressed_read_bytes"] != ASSETS[name][0]
                        or type(frame["expanded_bytes"]) is not int or frame["expanded_bytes"] != raw["decoded_bytes"]):
                    return False
            allowed = {kind.hex() for kind in PUBLIC_TYPES}
            extended = {kind.hex() for kind in METADATA_TYPES}
            if (not histogram(raw["types_hex"], allowed | extended, raw["raw_headers"])
                    or not histogram(logical["types_hex"], allowed, logical["logical_entries"])
                    or sum(count for key, count in raw["types_hex"].items() if key in allowed) != logical["logical_entries"]
                    or not isinstance(raw["magic_version_hex"], dict) or not 1 <= len(raw["magic_version_hex"]) <= 4
                    or any(not isinstance(key, str) or len(key) != 16 or any(c not in "0123456789abcdef" for c in key)
                           for key in raw["magic_version_hex"])
                    or not histogram(raw["magic_version_hex"], set(raw["magic_version_hex"]), raw["raw_headers"])
                    or not gzip_stream.integer(raw["maximum_metadata_body_bytes"], 0, MAX_METADATA)
                    or not gzip_stream.integer(raw["binary_numeric_headers"], 0, raw["raw_headers"])
                    or raw["pax_keywords"] != logical["pax_keywords"] or not isinstance(raw["pax_keywords"], list)
                    or len(raw["pax_keywords"]) > 32
                    or any(not isinstance(key, str) or not 0 < len(key) <= 128 for key in raw["pax_keywords"])
                    or not gzip_stream.integer(logical["maximum_name_bytes"], 1, 1024)
                    or not gzip_stream.integer(logical["maximum_link_bytes"], 0, 1024)
                    or logical["guest_link_targets_lexically_within_root"] is not True):
                return False
            for key in ("absolute_symlinks", "parent_relative_symlinks", "backward_regular_hardlinks", "entries_beneath_symlink"):
                if not gzip_stream.integer(logical[key], 0, logical["logical_entries"]):
                    return False
        return True
    except (KeyError, TypeError, ValueError, OverflowError):
        return False


def probe():
    if not monitor.supported_host():
        raise store.Refused("native monitored tar census host required")
    relative = "target/harness-gateway-probes/tar-contract/" + uuid.uuid4().hex
    result = {"scope": "native-pinned-tar-contract-census", "host_profile": "darwin-27.0-arm64",
              "work": relative, "assets": {}, "vm_children": 0, "provider_calls": 0,
              "launch_qualified": False, "strict_parser_qualified": False}
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as attempts:
        for index, name in enumerate(NAMES):
            with attempts.walk(str(index), create=True, private=True) as work:
                arguments = [sys.executable, "-B", str(store.ROOT / "scripts/probe_harness_tar_contract.py"), "--worker", name]
                stdout, stderr, child = monitor.monitored_command(
                    arguments, work, monitor.Limits(30, 256 * 1024 * 1024, time.monotonic() + 45),
                    strength="monitored", accounting_scope="trusted-direct-process")
                work.create_file("stdout", stdout, maximum=16384)
                work.create_file("stderr", stderr, maximum=16384)
                try:
                    archive = json.loads(stdout) if child["outcome"] == "completed" and not stderr else None
                except (ValueError, UnicodeError):
                    archive = None
                row = {"archive": archive, "child": child, "stderr_empty": not stderr}
                work.create_file("receipt.json", json.dumps(row, indent=2).encode())
                result["assets"][name] = row
        result["contract_census_qualified"] = qualifies(result)
        attempts.create_file("receipt.json", json.dumps(result, indent=2).encode())
    return result


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--worker":
        worker(sys.argv[2])
    elif len(sys.argv) == 1:
        report = probe(); print(json.dumps(report, indent=2))
        raise SystemExit(0 if report["contract_census_qualified"] else 1)
    else:
        raise store.Refused("fixed tar census arguments required")
