#!/usr/bin/env python3
"""Qualify pinned APK member hashes against public gzip decoding and FD slices."""

import hashlib
import json
import math
import sys
import time
import uuid
import zlib

import harness_gzip_stream as framing
import harness_monitored_worker as monitor
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_profile import PinnedAsset, relative_path
from harness_tar_to_newc import PinnedSource
import probe_harness_apk_contract as census

FIELDS = ("compressed_start", "compressed_end", "compressed_bytes", "compressed_sha256", "expanded_bytes", "expanded_sha256")


def reference_members(source, extent, deadline, cancel):
    """Public zlib gzip framing oracle; bounded input/output, no raw-header codec."""
    if (not callable(getattr(source, "read", None)) or not framing.integer(extent, 1, framing.MAX_COMPRESSED)
            or type(deadline) not in (int, float) or not math.isfinite(deadline)
            or not 0 < deadline - time.monotonic() <= 60 or not callable(cancel)):
        raise store.Refused("bounded public gzip source and limits required")
    remaining, pending, consumed, total, members = extent, b"", 0, 0, []
    decoder = None
    def guard():
        if cancel() or time.monotonic() >= deadline:
            raise store.Refused("public gzip reference cancelled or expired")
    while remaining or pending or decoder is not None:
        guard()
        if decoder is None:
            if len(members) >= 3: raise store.Refused("public member count refused")
            decoder = zlib.decompressobj(31)
            start, size, compressed, expanded = consumed, 0, hashlib.sha256(), hashlib.sha256()
        if not pending and remaining:
            requested = min(framing.CHUNK, remaining)
            pending = source.read(requested)
            if not isinstance(pending, bytes) or not 0 < len(pending) <= requested:
                raise store.Refused("public bounded gzip source refused")
            remaining -= len(pending)
            guard()
        capacity = min(framing.CHUNK, census.MAX_EXPANDED - total)
        if capacity <= 0: raise store.Refused("public expansion ceiling reached")
        incoming = pending
        try: data = decoder.decompress(incoming, max_length=capacity)
        except zlib.error as error: raise store.Refused("public gzip framing refused") from error
        pending = decoder.unused_data if decoder.eof else decoder.unconsumed_tail
        used = len(incoming) - len(pending)
        if not 0 <= used <= len(incoming): raise store.Refused("public gzip consumption refused")
        compressed.update(incoming[:used]); consumed += used
        expanded.update(data); size += len(data); total += len(data)
        guard()
        if decoder.eof:
            members.append({"compressed_start": start, "compressed_end": consumed, "compressed_bytes": consumed - start,
                            "compressed_sha256": compressed.hexdigest(), "expanded_bytes": size,
                            "expanded_sha256": expanded.hexdigest()})
            decoder = None
        elif not data and pending == incoming:
            raise store.Refused("public gzip stalled or truncated")
    if consumed != extent or len(members) != 3: raise store.Refused("public complete three-member extent required")
    return members


def slice_hashes(asset, members, deadline):
    """Separate bounded source pass, deriving hashes from the claimed extents."""
    source, digests, start = PinnedSource(asset, deadline, lambda: False), [], 0
    for member in members:
        if member["compressed_start"] != start or not framing.integer(member["compressed_bytes"], 18, asset.size - start):
            raise store.Refused("contiguous bounded member slice required")
        remaining, digest = member["compressed_bytes"], hashlib.sha256()
        while remaining:
            data = source.read(min(framing.CHUNK, remaining))
            if not data: raise store.Refused("truncated private member slice")
            remaining -= len(data); digest.update(data)
        start += member["compressed_bytes"]
        if member["compressed_end"] != start: raise store.Refused("member end/length disagreement")
        digests.append(digest.hexdigest())
    source.verify()
    return digests


def worker(name, source_work, relative):
    if name not in census.PACKAGES: raise store.Refused("fixed APK framing input required")
    relative_path(source_work)
    with store.Directory.root() as root, root.walk(source_work, private=True) as assets, root.walk(relative, private=True) as work:
        with PinnedAsset(assets, name, census.PACKAGES[name]) as asset:
            deadline = time.monotonic() + 25
            source = PinnedSource(asset, deadline, lambda: False)
            bounded = framing.Reader(source, compressed_bytes=asset.size, maximum_expanded_bytes=census.MAX_EXPANDED,
                                     maximum_members=3, deadline=deadline, cancel=lambda: False)
            files = PreparedFiles(work, maximum_logical_bytes=census.DATASET_MAX, maximum_files=1)
            with files.file("entries.jsonl", maximum=census.DATASET_MAX) as output:
                observed = census.raw_census(bounded, output)
                if bounded.receipt()["complete"] is not True: raise store.Refused("complete bounded framing required")
                source.verify()
            reference_source = PinnedSource(asset, deadline, lambda: False)
            reference = reference_members(reference_source, asset.size, deadline, lambda: False)
            reference_source.verify()
            members = bounded.receipt()["members"]
            slices = slice_hashes(asset, members, deadline)
            result = {"name": name, "input_bytes": asset.size, "input_sha256": asset.digest,
                      "census": observed, "reference_members": reference, "source_slice_sha256": slices,
                      "storage": files.receipt(), "signature_verified": False, "image_qualified": False, "launch_qualified": False}
    print(json.dumps(result, sort_keys=True))


def digest(value):
    return isinstance(value, str) and len(value) == 64 and all(c in "0123456789abcdef" for c in value)


def qualifies(result):
    try:
        if (result["scope"] != "native-pinned-apk-member-framing" or not monitor.supported_host_profile(result["host_profile"])
                or any(result[key] is not False for key in ("signature_verified", "image_qualified", "launch_qualified"))
                or type(result["vm_children"]) is not int or result["vm_children"] != 0
                or type(result["provider_calls"]) is not int or result["provider_calls"] != 0
                or set(result["packages"]) != set(census.PACKAGES)):
            return False
        for name, pin in census.PACKAGES.items():
            row = result["packages"][name]; value, child = row["framing"], row["child"]
            if (value["name"] != name or type(value["input_bytes"]) is not int or value["input_bytes"] != pin[0]
                    or value["input_sha256"] != pin[1] or row["stderr_empty"] is not True or row["private_dataset_sha_matches"] is not True
                    or any(value[key] is not False for key in ("signature_verified", "image_qualified", "launch_qualified"))): return False
            observed = value["census"]; stream = observed["gzip"]
            if (stream["complete"] is not True or stream["refused"] is not False
                    or stream["scope"] != "bounded-gzip-exact-extent" or stream["launch_qualified"] is not False
                    or type(stream["compressed_bytes"]) is not int or stream["compressed_bytes"] != pin[0]
                    or type(stream["compressed_consumed_bytes"]) is not int or stream["compressed_consumed_bytes"] != pin[0]
                    or type(stream["compressed_read_bytes"]) is not int or stream["compressed_read_bytes"] != pin[0]
                    or len(stream["members"]) != 3 or len(value["reference_members"]) != 3
                    or len(value["source_slice_sha256"]) != 3 or len(observed["sections"]) != 3): return False
            info = observed["package_info"]
            if info["pkgname"] != name[:-4] or info["pkgver"] != "1.47.4-r0" or info["arch"] != "aarch64" or not digest(info["datahash"]): return False
            start, expanded = 0, 0
            for index, (member, public, section) in enumerate(zip(stream["members"], value["reference_members"], observed["sections"])):
                if (type(member["compressed_start"]) is not int or member["compressed_start"] != start
                        or not framing.integer(member["compressed_bytes"], 18, pin[0] - start)
                        or type(member["compressed_end"]) is not int or member["compressed_end"] != start + member["compressed_bytes"]
                        or not framing.integer(member["expanded_bytes"], 512, census.MAX_EXPANDED - expanded)
                        or not digest(member["compressed_sha256"]) or not digest(member["expanded_sha256"])
                        or any(type(public[key]) is not int for key in
                               ("compressed_start", "compressed_end", "compressed_bytes", "expanded_bytes"))
                        or not digest(public["compressed_sha256"]) or not digest(public["expanded_sha256"])
                        or public != {key: member[key] for key in FIELDS}
                        or value["source_slice_sha256"][index] != member["compressed_sha256"]
                        or type(section["start"]) is not int or section["start"] != expanded
                        or type(section["end"]) is not int or section["end"] != expanded + member["expanded_bytes"]
                        or section["entry_bodies_within_section"] is not True
                        or set(section["kinds"]) != ({"signature"}, {"control"}, {"data"})[index]
                        or not framing.integer(section["entries"], 1, census.MAX_ENTRIES)
                        or any(not framing.integer(n, 1, census.MAX_ENTRIES) for n in section["kinds"].values())
                        or sum(section["kinds"].values()) != section["entries"]): return False
                start = member["compressed_end"]; expanded += member["expanded_bytes"]
            if (start != pin[0] or type(observed["decoded_bytes"]) is not int or expanded != observed["decoded_bytes"]
                    or type(stream["expanded_bytes"]) is not int or stream["expanded_bytes"] != expanded
                    or type(stream["maximum_members"]) is not int or stream["maximum_members"] != 3
                    or type(stream["maximum_expanded_bytes"]) is not int or stream["maximum_expanded_bytes"] != census.MAX_EXPANDED
                    or info["datahash"] != stream["members"][2]["compressed_sha256"]): return False
            storage = value["storage"]
            if (storage["launch_qualified"] is not False or type(storage["reserved_logical_bytes"]) is not int
                    or storage["reserved_logical_bytes"] != census.DATASET_MAX or len(storage["files"]) != 1
                    or storage["files"][0]["name"] != "entries.jsonl" or storage["files"][0]["state"] != "complete"
                    or not framing.integer(storage["files"][0]["logical_bytes"], 1, census.DATASET_MAX)): return False
            if (child["outcome"] != "completed" or type(child["child_exit"]) is not int or child["child_exit"] != 0
                    or any(child[key] is not True for key in ("direct_child_reaped", "group_signals_confirmed", "output_complete", "final_cpu_observed"))
                    or child["strength"] != "monitored" or child["accounting_scope"] != "trusted-direct-process"
                    or child["hard_caps"] is not False or child["launch_qualified"] is not False
                    or type(child["cpu_guard_seconds"]) is not int or child["cpu_guard_seconds"] != 10
                    or type(child["footprint_guard_bytes"]) is not int or child["footprint_guard_bytes"] != 128 * 1024 * 1024
                    or not monitor.finite(child["cpu_observed_seconds"], 0, 10)
                    or not framing.integer(child["footprint_max_observed_bytes"], 0, 128 * 1024 * 1024 - 1)
                    or not framing.integer(child["sample_count"], 1, 3000)
                    or any(child[key] is not None for key in ("peak_memory_bytes", "process_tree_cpu_seconds", "process_tree_memory_bytes"))): return False
        return True
    except (KeyError, TypeError, ValueError, OverflowError): return False


def probe(source_work):
    if not monitor.supported_host(): raise store.Refused("qualified native APK framing host required")
    relative_path(source_work)
    relative = "target/harness-gateway-probes/apk-framing/" + uuid.uuid4().hex
    result = {"scope": "native-pinned-apk-member-framing", "host_profile": monitor.host_profile(), "work": relative,
              "source_work": source_work, "packages": {}, "vm_children": 0, "provider_calls": 0,
              "signature_verified": False, "image_qualified": False, "launch_qualified": False}
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as attempts:
        for index, name in enumerate(census.PACKAGES):
            with attempts.walk(str(index), create=True, private=True) as work:
                arguments = [sys.executable, "-B", str(store.ROOT / "scripts/probe_harness_apk_framing.py"), "--worker", name, source_work, work.relative]
                stdout, stderr, child = monitor.monitored_command(arguments, work, monitor.Limits(10, 128 * 1024 * 1024, time.monotonic() + 30),
                    strength="monitored", accounting_scope="trusted-direct-process")
                work.create_file("stdout", stdout, maximum=16384); work.create_file("stderr", stderr, maximum=16384)
                try: value = json.loads(stdout) if child["outcome"] == "completed" and not stderr else None
                except (ValueError, UnicodeError): value = None
                matches = False
                if value is not None:
                    dataset = work.read_file("entries.jsonl", maximum=census.DATASET_MAX)
                    matches = hashlib.sha256(dataset).hexdigest() == value["census"]["dataset_sha256"]
                result["packages"][name] = {"framing": value, "child": child, "stderr_empty": not stderr, "private_dataset_sha_matches": matches}
        result["apk_framing_qualified"] = qualifies(result)
        attempts.create_file("receipt.json", json.dumps(result, indent=2).encode(), maximum=65536)
    return result


if __name__ == "__main__":
    if len(sys.argv) == 5 and sys.argv[1] == "--worker": worker(sys.argv[2], sys.argv[3], sys.argv[4])
    elif len(sys.argv) == 2:
        result = probe(sys.argv[1]); print(json.dumps(result, indent=2)); raise SystemExit(0 if result["apk_framing_qualified"] else 1)
    else: raise store.Refused("one protected ISO output directory required")
