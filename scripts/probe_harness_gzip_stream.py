#!/usr/bin/env python3
"""Finite pinned gzip/reference streams under explicit native monitored guards."""

import gzip
import hashlib
import json
import os
import sys
import time
import uuid

from harness_guest_assets import ASSETS, CODEX_PACKAGE
import harness_gzip_stream as framing
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_runtime_profile import PinnedAsset

NAMES = ("alpine-minirootfs-3.24.2-aarch64.tar.gz", CODEX_PACKAGE)
KINDS = ("bounded", "reference")


def worker(kind, name):
    if kind not in KINDS or name not in NAMES:
        raise store.Refused("fixed public gzip control required")
    with store.Directory.root() as root, root.walk("target/harness-gateway-probes/assets", private=True) as assets:
        with PinnedAsset(assets, name, ASSETS[name]) as asset:
            with os.fdopen(os.dup(asset.fd), "rb") as source:
                if kind == "bounded":
                    reader = framing.Reader(source, compressed_bytes=asset.size,
                                            maximum_expanded_bytes=512 * 1024 * 1024,
                                            deadline=time.monotonic() + 40, cancel=lambda: False)
                else:
                    # Independent public stdlib reader of the pinned actual input,
                    # under the same outer guard; not an untrusted-header contract.
                    reader = gzip.GzipFile(fileobj=source, mode="rb")
                hasher, count = hashlib.sha256(), 0
                try:
                    while True:
                        chunk = reader.read(framing.CHUNK)
                        if not chunk:
                            break
                        count += len(chunk)
                        if count > 512 * 1024 * 1024:
                            raise store.Refused("reference expansion refused")
                        hasher.update(chunk)
                    result = {"kind": kind, "name": name, "expanded_bytes": count,
                              "expanded_sha256": hasher.hexdigest(), "input_sha256": asset.digest,
                              "input_bytes": asset.size,
                              "framing": reader.receipt() if kind == "bounded" else None}
                finally:
                    if kind == "reference":
                        reader.close()
            asset.check()
            print(json.dumps(result, sort_keys=True))


def qualifies(result):
    try:
        if (not isinstance(result, dict) or result["scope"] != "native-pinned-gzip-streams"
                or not monitor.supported_host_profile(result["host_profile"]) or result["launch_qualified"] is not False
                or type(result["vm_children"]) is not int or result["vm_children"] != 0
                or type(result["provider_calls"]) is not int or result["provider_calls"] != 0
                or set(result["assets"]) != set(NAMES)):
            return False
        for name in NAMES:
            pair = result["assets"][name]
            if set(pair) != set(KINDS):
                return False
            for kind in KINDS:
                row, child = pair[kind]["stream"], pair[kind]["child"]
                if (row["kind"] != kind or row["name"] != name or row["input_sha256"] != ASSETS[name][1]
                        or type(row["input_bytes"]) is not int or row["input_bytes"] != ASSETS[name][0]
                        or type(row["expanded_bytes"]) is not int or not 0 < row["expanded_bytes"] <= 512 * 1024 * 1024
                        or not isinstance(row["expanded_sha256"], str) or len(row["expanded_sha256"]) != 64
                        or any(c not in "0123456789abcdef" for c in row["expanded_sha256"])
                        or child["outcome"] != "completed" or type(child["child_exit"]) is not int
                        or child["child_exit"] != 0 or child["direct_child_reaped"] is not True
                        or child["group_signals_confirmed"] is not True or child["output_complete"] is not True
                        or child["strength"] != "monitored" or child["accounting_scope"] != "trusted-direct-process"
                        or child["hard_caps"] is not False or child["launch_qualified"] is not False
                        or child["final_cpu_observed"] is not True or type(child["sample_count"]) is not int
                        or child["sample_count"] < 2 or child["cpu_guard_seconds"] != 30
                        or child["footprint_guard_bytes"] != 256 * 1024 * 1024
                        or not monitor.finite(child["cpu_observed_seconds"], 0, 30)
                        or type(child["footprint_max_observed_bytes"]) is not int
                        or not 0 < child["footprint_max_observed_bytes"] < 256 * 1024 * 1024
                        or child["peak_memory_bytes"] is not None or child["process_tree_cpu_seconds"] is not None
                        or child["process_tree_memory_bytes"] is not None or pair[kind]["stderr_empty"] is not True):
                    return False
                if kind == "bounded":
                    frame = row["framing"]
                    if (frame["scope"] != "bounded-gzip-exact-extent" or frame["complete"] is not True
                            or frame["refused"] is not False or frame["launch_qualified"] is not False
                            or type(frame["compressed_bytes"]) is not int or frame["compressed_bytes"] != ASSETS[name][0]
                            or type(frame["compressed_read_bytes"]) is not int
                            or frame["compressed_read_bytes"] != frame["compressed_bytes"]
                            or type(frame["expanded_bytes"]) is not int or frame["expanded_bytes"] != row["expanded_bytes"]
                            or type(frame["maximum_expanded_bytes"]) is not int
                            or frame["maximum_expanded_bytes"] != 512 * 1024 * 1024
                            or type(frame["maximum_header_bytes"]) is not int
                            or frame["maximum_header_bytes"] != framing.MAX_HEADER
                            or type(frame["maximum_members"]) is not int or frame["maximum_members"] != framing.MAX_MEMBERS
                            or not framing.integer(frame["maximum_source_request_bytes"], 1, framing.CHUNK)
                            or not framing.integer(frame["maximum_decoded_chunk_bytes"], 1, framing.CHUNK)
                            or not framing.integer(frame["source_read_calls"], 1, ASSETS[name][0])
                            or not isinstance(frame["members"], list) or not 1 <= len(frame["members"]) <= framing.MAX_MEMBERS):
                        return False
                    for member in frame["members"]:
                        if (not framing.integer(member["header_bytes"], 10, framing.MAX_HEADER)
                                or not framing.integer(member["expanded_bytes"], 0, framing.MAX_EXPANDED)
                                or not framing.integer(member["crc32"], 0, (1 << 32) - 1)):
                            return False
                    if sum(member["expanded_bytes"] for member in frame["members"]) != row["expanded_bytes"]:
                        return False
                elif row["framing"] is not None:
                    return False
            if any(pair["bounded"]["stream"][key] != pair["reference"]["stream"][key]
                   for key in ("expanded_bytes", "expanded_sha256")):
                return False
        return True
    except (KeyError, TypeError, ValueError, OverflowError):
        return False


def probe():
    if not monitor.supported_host():
        raise store.Refused("native monitored gzip host required")
    relative = "target/harness-gateway-probes/gzip-stream/" + uuid.uuid4().hex
    result = {"scope": "native-pinned-gzip-streams", "host_profile": monitor.host_profile(), "work": relative,
              "assets": {}, "vm_children": 0, "provider_calls": 0, "launch_qualified": False}
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as attempts:
        for index, name in enumerate(NAMES):
            result["assets"][name] = {}
            for kind in KINDS:
                with attempts.walk(str(index) + "-" + kind, create=True, private=True) as work:
                    arguments = [sys.executable, "-B", str(store.ROOT / "scripts/probe_harness_gzip_stream.py"),
                                 "--worker", kind, name]
                    stdout, stderr, child = monitor.monitored_command(
                        arguments, work, monitor.Limits(30, 256 * 1024 * 1024, time.monotonic() + 45),
                        strength="monitored", accounting_scope="trusted-direct-process")
                    work.create_file("stdout", stdout, maximum=16384)
                    work.create_file("stderr", stderr, maximum=16384)
                    try:
                        stream = json.loads(stdout) if child["outcome"] == "completed" and not stderr else None
                    except (ValueError, UnicodeError):
                        stream = None
                    row = {"stream": stream, "child": child, "stderr_empty": not stderr}
                    work.create_file("receipt.json", json.dumps(row, indent=2).encode())
                    result["assets"][name][kind] = row
        result["gzip_streams_qualified"] = qualifies(result)
        attempts.create_file("receipt.json", json.dumps(result, indent=2).encode())
    return result


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--worker":
        worker(sys.argv[2], sys.argv[3])
    elif len(sys.argv) == 1:
        report = probe()
        print(json.dumps(report, indent=2))
        raise SystemExit(0 if report["gzip_streams_qualified"] else 1)
    else:
        raise store.Refused("fixed gzip diagnostic arguments required")
