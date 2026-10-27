#!/usr/bin/env python3
"""Pinned per-entry metadata/body digests, independent public reference, no extraction."""

from dataclasses import asdict
from decimal import Decimal
import hashlib
import json
import os
import sys
import tarfile
import time
import uuid

from harness_guest_assets import ASSETS
from harness_guest_paths import archive_name
import harness_gzip_stream as gzip_stream
import harness_monitored_worker as monitor
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_profile import PinnedAsset
import harness_tar_stream as tar_stream
from probe_harness_gzip_stream import NAMES, KINDS

DATASET_MAX = 4 * 1024 * 1024


def reference_rows(source):
    with tarfile.open(fileobj=source, mode="r|", bufsize=65536, stream=True,
                      encoding="utf-8", errors="strict") as archive:
        count = 0
        for member in archive:
            count += 1
            if count > tar_stream.MAX_ENTRIES:
                raise store.Refused("public reference entry bound reached")
            if member.isreg():
                kind = "file"
            elif member.isdir():
                kind = "directory"
            elif member.issym():
                kind = "symlink"
            elif member.islnk():
                kind = "hardlink"
            else:
                raise store.Refused("fixed reference type refused")
            stamp = (int(Decimal(member.pax_headers["mtime"]) * 1000000000)
                     if "mtime" in member.pax_headers else int(member.mtime) * 1000000000)
            target = archive_name(member.linkname) if kind == "hardlink" else member.linkname
            entry = tar_stream.Entry(archive_name(member.name), kind, member.mode, member.uid,
                                     member.gid, member.size, stamp, target)
            if kind == "file":
                if not 0 <= entry.size <= tar_stream.MAX_BODY:
                    raise store.Refused("reference file bound reached")
                with archive.extractfile(member) as body:
                    yield entry, body.read
            else:
                yield entry, lambda size: b""
        while source.read(65536):
            pass


def bounded_rows(source):
    reader = tar_stream.Reader(source, maximum_archive_bytes=tar_stream.MAX_ARCHIVE,
                               maximum_body_bytes=tar_stream.MAX_BODY, maximum_entries=tar_stream.MAX_ENTRIES,
                               maximum_headers=tar_stream.MAX_HEADERS, maximum_metadata_bytes=tar_stream.MAX_METADATA,
                               deadline=time.monotonic() + 35, cancel=lambda: False)
    while True:
        entry = reader.next_entry()
        if entry is None:
            return reader.receipt()
        yield entry, reader.read_body


def worker(kind, name, relative):
    if kind not in KINDS or name not in NAMES:
        raise store.Refused("fixed tar comparison worker required")
    with store.Directory.root() as root, root.walk(relative, private=True) as work:
        files = PreparedFiles(work, maximum_logical_bytes=DATASET_MAX, maximum_files=1)
        with root.walk("target/harness-gateway-probes/assets", private=True) as assets:
            with PinnedAsset(assets, name, ASSETS[name]) as asset, os.fdopen(os.dup(asset.fd), "rb") as source:
                framing = gzip_stream.Reader(source, compressed_bytes=asset.size,
                                             maximum_expanded_bytes=tar_stream.MAX_ARCHIVE,
                                             deadline=time.monotonic() + 40, cancel=lambda: False)
                rows = bounded_rows(framing) if kind == "bounded" else reference_rows(framing)
                dataset_hash, count, bodies = hashlib.sha256(), 0, 0
                parser_receipt = None
                with files.file("entries.jsonl", maximum=DATASET_MAX) as output:
                    while True:
                        try:
                            entry, read = next(rows)
                        except StopIteration as ended:
                            parser_receipt = ended.value
                            break
                        body_hash, size = hashlib.sha256(), 0
                        while True:
                            chunk = read(65536)
                            if not isinstance(chunk, bytes) or len(chunk) > 65536:
                                raise store.Refused("reference chunk contract refused")
                            if not chunk:
                                break
                            size += len(chunk)
                            if size > entry.size or size > tar_stream.MAX_BODY:
                                raise store.Refused("compared body extent refused")
                            body_hash.update(chunk)
                        if size != entry.size:
                            raise store.Refused("compared body truncated")
                        count += 1; bodies += size
                        if count > tar_stream.MAX_ENTRIES or bodies > tar_stream.MAX_ARCHIVE:
                            raise store.Refused("compared entry/body total refused")
                        row = asdict(entry)
                        row["body_sha256"] = body_hash.hexdigest()
                        encoded = (json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n").encode()
                        output.write(encoded); dataset_hash.update(encoded)
                asset.check()
                if framing.receipt()["complete"] is not True:
                    raise store.Refused("compared gzip framing incomplete")
                result = {"kind": kind, "name": name, "input_bytes": asset.size, "input_sha256": asset.digest,
                          "entries": count, "file_body_bytes": bodies, "entry_dataset_sha256": dataset_hash.hexdigest(),
                          "storage": files.receipt(), "gzip": framing.receipt(), "parser": parser_receipt,
                          "launch_qualified": False}
        print(json.dumps(result, sort_keys=True))


def qualifies(result):
    try:
        if (result["scope"] != "native-pinned-tar-entry-comparison" or not monitor.supported_host_profile(result["host_profile"])
                or result["launch_qualified"] is not False or type(result["vm_children"]) is not int or result["vm_children"] != 0
                or type(result["provider_calls"]) is not int or result["provider_calls"] != 0
                or set(result["assets"]) != set(NAMES)):
            return False
        for name in NAMES:
            pair = result["assets"][name]
            if set(pair) != set(KINDS):
                return False
            for kind in KINDS:
                row, child = pair[kind]["stream"], pair[kind]["child"]
                if (row["kind"] != kind or row["name"] != name or row["launch_qualified"] is not False
                        or type(row["input_bytes"]) is not int or row["input_bytes"] != ASSETS[name][0]
                        or row["input_sha256"] != ASSETS[name][1]
                        or not tar_stream.integer(row["entries"], 1, tar_stream.MAX_ENTRIES)
                        or not tar_stream.integer(row["file_body_bytes"], 1, tar_stream.MAX_ARCHIVE)
                        or not isinstance(row["entry_dataset_sha256"], str) or len(row["entry_dataset_sha256"]) != 64
                        or any(c not in "0123456789abcdef" for c in row["entry_dataset_sha256"])
                        or child["outcome"] != "completed" or type(child["child_exit"]) is not int or child["child_exit"] != 0
                        or child["direct_child_reaped"] is not True or child["group_signals_confirmed"] is not True
                        or child["output_complete"] is not True or child["final_cpu_observed"] is not True
                        or child["strength"] != "monitored" or child["accounting_scope"] != "trusted-direct-process"
                        or child["hard_caps"] is not False or child["launch_qualified"] is not False
                        or not monitor.finite(child["cpu_observed_seconds"], 0, 30)
                        or type(child["footprint_max_observed_bytes"]) is not int
                        or not 0 < child["footprint_max_observed_bytes"] < 256 * 1024 * 1024
                        or type(child["sample_count"]) is not int or child["sample_count"] < 2
                        or child["cpu_guard_seconds"] != 30 or child["footprint_guard_bytes"] != 256 * 1024 * 1024
                        or child["peak_memory_bytes"] is not None or child["process_tree_cpu_seconds"] is not None
                        or child["process_tree_memory_bytes"] is not None
                        or pair[kind]["stderr_empty"] is not True or pair[kind]["private_dataset_reverified"] is not True):
                    return False
                frame = row["gzip"]
                if (frame["complete"] is not True or frame["refused"] is not False
                        or type(frame["compressed_read_bytes"]) is not int or frame["compressed_read_bytes"] != ASSETS[name][0]):
                    return False
                storage = row["storage"]
                if (storage["launch_qualified"] is not False or storage["reserved_logical_bytes"] != DATASET_MAX
                        or len(storage["files"]) != 1 or storage["files"][0]["state"] != "complete"
                        or storage["files"][0]["name"] != "entries.jsonl"
                        or not tar_stream.integer(storage["files"][0]["logical_bytes"], 1, DATASET_MAX)):
                    return False
                if kind == "bounded":
                    parser = row["parser"]
                    if (parser["scope"] != "bounded-tar-measured-subset" or parser["complete"] is not True
                            or parser["refused"] is not False or parser["launch_qualified"] is not False
                            or type(parser["entry_count"]) is not int or parser["entry_count"] != row["entries"]
                            or type(parser["declared_body_bytes"]) is not int or parser["declared_body_bytes"] != row["file_body_bytes"]
                            or type(parser["archive_bytes_read"]) is not int or parser["archive_bytes_read"] != frame["expanded_bytes"]
                            or not tar_stream.integer(parser["maximum_source_request_bytes"], 1, 65536)
                            or not tar_stream.integer(parser["maximum_body_chunk_bytes"], 1, 65536)):
                        return False
                elif row["parser"] is not None:
                    return False
            if any(pair["bounded"]["stream"][key] != pair["reference"]["stream"][key]
                   for key in ("entry_dataset_sha256", "entries", "file_body_bytes")):
                return False
        return True
    except (KeyError, TypeError, ValueError, OverflowError):
        return False


def probe():
    if not monitor.supported_host():
        raise store.Refused("native monitored tar comparison host required")
    relative = "target/harness-gateway-probes/tar-stream/" + uuid.uuid4().hex
    result = {"scope": "native-pinned-tar-entry-comparison", "host_profile": monitor.host_profile(), "work": relative,
              "assets": {}, "vm_children": 0, "provider_calls": 0, "launch_qualified": False}
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as attempts:
        for index, name in enumerate(NAMES):
            result["assets"][name] = {}
            for kind in KINDS:
                with attempts.walk(str(index) + "-" + kind, create=True, private=True) as work:
                    arguments = [sys.executable, "-B", str(store.ROOT / "scripts/probe_harness_tar_stream.py"),
                                 "--worker", kind, name, work.relative]
                    stdout, stderr, child = monitor.monitored_command(
                        arguments, work, monitor.Limits(30, 256 * 1024 * 1024, time.monotonic() + 45),
                        strength="monitored", accounting_scope="trusted-direct-process")
                    work.create_file("stdout", stdout, maximum=16384)
                    work.create_file("stderr", stderr, maximum=16384)
                    try:
                        stream = json.loads(stdout) if child["outcome"] == "completed" and not stderr else None
                    except (ValueError, UnicodeError):
                        stream = None
                    verified = False
                    if stream is not None:
                        size = stream["storage"]["files"][0]["logical_bytes"]
                        if tar_stream.integer(size, 1, DATASET_MAX):
                            with PinnedAsset(work, "entries.jsonl", (size, stream["entry_dataset_sha256"])) as data:
                                data.check(); verified = True
                    row = {"stream": stream, "child": child, "stderr_empty": not stderr,
                           "private_dataset_reverified": verified}
                    work.create_file("receipt.json", json.dumps(row, indent=2).encode())
                    result["assets"][name][kind] = row
        result["tar_entries_qualified"] = qualifies(result)
        attempts.create_file("receipt.json", json.dumps(result, indent=2).encode())
    return result


if __name__ == "__main__":
    if len(sys.argv) == 5 and sys.argv[1] == "--worker":
        worker(sys.argv[2], sys.argv[3], sys.argv[4])
    elif len(sys.argv) == 1:
        report = probe(); print(json.dumps(report, indent=2))
        raise SystemExit(0 if report["tar_entries_qualified"] else 1)
    else:
        raise store.Refused("fixed tar comparison arguments required")
