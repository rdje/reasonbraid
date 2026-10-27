#!/usr/bin/env python3
"""Actual strict APK data compared with qualified independent public datasets."""

import hashlib
import json
import sys
import time
import uuid

import harness_apk_stream as apk
import harness_gzip_stream as framing
import harness_monitored_worker as monitor
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_profile import PinnedAsset, relative_path
from harness_tar_to_newc import PinnedSource, row_bytes
import probe_harness_apk_contract as census

EXPECTED = {"e2fsprogs.apk": (12, 4, 6), "e2fsprogs-libs.apk": (8, 3, 3), "libcom_err.apk": (4, 1, 1)}


def selected_reference(raw, logical):
    if (not isinstance(raw, bytes) or raw != logical or len(raw) > census.DATASET_MAX
            or not raw.endswith(b"\n")):
        raise store.Refused("matching finite independent APK datasets required")
    selected, entries, body_bytes = [], 0, 0
    lines = raw.splitlines(keepends=True)
    if len(lines) > apk.MAX_ENTRIES:
        raise store.Refused("public APK entry bound reached")
    for line in lines:
        if len(line) > 4096:
            raise store.Refused("public APK row bound reached")
        try:
            row = json.loads(line)
        except (ValueError, UnicodeError) as error:
            raise store.Refused("public APK row encoding refused") from error
        if not isinstance(row, dict) or not isinstance(row.get("name"), str):
            raise store.Refused("public APK named row required")
        if row["name"].startswith("."):
            continue
        if not framing.integer(row.get("size"), 0, 2 * 1024 * 1024):
            raise store.Refused("public APK selected body bound reached")
        selected.append(line); entries += 1; body_bytes += row["size"]
    return b"".join(selected), entries, body_bytes


def worker(name, source_work, relative):
    if name not in census.PACKAGES:
        raise store.Refused("fixed APK stream input required")
    relative_path(source_work)
    with store.Directory.root() as root, root.walk(source_work, private=True) as assets, root.walk(relative, private=True) as work:
        with PinnedAsset(assets, name, census.PACKAGES[name]) as asset:
            deadline = time.monotonic() + 25
            source = PinnedSource(asset, deadline, lambda: False)
            compressed = framing.Reader(source, compressed_bytes=asset.size, maximum_expanded_bytes=apk.MAX_EXPANDED,
                                        maximum_members=3, deadline=deadline, cancel=lambda: False)
            reader = apk.Reader(compressed, package_name=name[:-4], deadline=deadline, cancel=lambda: False)
            files = PreparedFiles(work, maximum_logical_bytes=census.DATASET_MAX, maximum_files=1)
            digest, count, body_bytes = hashlib.sha256(), 0, 0
            with files.file("selected.jsonl", maximum=census.DATASET_MAX) as output:
                while True:
                    entry = reader.next_entry()
                    if entry is None:
                        break
                    body, size = hashlib.sha256(), 0
                    while True:
                        data = reader.read_body(framing.CHUNK)
                        if not data:
                            break
                        body.update(data); size += len(data)
                    if size != entry.size:
                        raise store.Refused("strict APK body extent disagreement")
                    encoded = row_bytes(entry, body.hexdigest())
                    output.write(encoded); digest.update(encoded)
                    count += 1; body_bytes += size
                if reader.receipt()["complete"] is not True:
                    raise store.Refused("strict APK source incomplete")
                source.verify()
            result = {"name": name, "input_bytes": asset.size, "input_sha256": asset.digest,
                      "reader": reader.receipt(), "selected_entries": count, "selected_body_bytes": body_bytes,
                      "dataset_sha256": digest.hexdigest(), "source_pin_verified": True, "storage": files.receipt(),
                      "image_qualified": False, "launch_qualified": False}
    print(json.dumps(result, sort_keys=True))


def qualifies(result):
    try:
        if (result["scope"] != "native-pinned-strict-apk-selected-data" or not monitor.supported_host_profile(result["host_profile"])
                or any(result[key] is not False for key in ("image_qualified", "launch_qualified"))
                or type(result["vm_children"]) is not int or result["vm_children"] != 0
                or type(result["provider_calls"]) is not int or result["provider_calls"] != 0
                or result["reference_qualified"] is not True or set(result["packages"]) != set(census.PACKAGES)):
            return False
        for name, pin in census.PACKAGES.items():
            row = result["packages"][name]; value, child = row["stream"], row["child"]
            count, checksums, symlinks = EXPECTED[name]
            if (value["name"] != name or type(value["input_bytes"]) is not int or value["input_bytes"] != pin[0]
                    or value["input_sha256"] != pin[1] or value["source_pin_verified"] is not True
                    or value["image_qualified"] is not False or value["launch_qualified"] is not False
                    or row["private_dataset_matches_public"] is not True or row["stderr_empty"] is not True
                    or type(value["selected_entries"]) is not int or value["selected_entries"] != count
                    or type(row["reference_entries"]) is not int or row["reference_entries"] != count
                    or not framing.integer(value["selected_body_bytes"], 1, apk.MAX_EXPANDED)
                    or type(row["reference_body_bytes"]) is not int or row["reference_body_bytes"] != value["selected_body_bytes"]
                    or not isinstance(value["dataset_sha256"], str) or len(value["dataset_sha256"]) != 64
                    or any(c not in "0123456789abcdef" for c in value["dataset_sha256"])):
                return False
            reader = value["reader"]
            if (reader["scope"] != "bounded-apk-v2-selected-data" or reader["package_name"] != name[:-4]
                    or reader["complete"] is not True or reader["refused"] is not False
                    or any(reader[key] is not False for key in ("signature_verified", "source_identity_qualified", "image_qualified", "launch_qualified"))
                    or type(reader["payload_entries"]) is not int or reader["payload_entries"] != count
                    or reader["atime_ctime_policy"] != "measured-zero-not-represented"
                    or type(reader["regular_body_sha1_fields"]) is not int or reader["regular_body_sha1_fields"] != checksums
                    or type(reader["regular_body_sha1_verified"]) is not int or reader["regular_body_sha1_verified"] != checksums
                    or type(reader["symlink_target_sha1_fields"]) is not int or reader["symlink_target_sha1_fields"] != symlinks
                    or type(reader["symlink_target_sha1_verified"]) is not int or reader["symlink_target_sha1_verified"] != symlinks):
                return False
            stream, archive, info = reader["gzip"], reader["tar"], reader["package_info"]
            if (stream["complete"] is not True or stream["refused"] is not False or len(stream["members"]) != 3
                    or stream["scope"] != "bounded-gzip-exact-extent" or stream["launch_qualified"] is not False
                    or type(stream["compressed_bytes"]) is not int or stream["compressed_bytes"] != pin[0]
                    or type(stream["maximum_members"]) is not int or stream["maximum_members"] != 3
                    or type(stream["maximum_expanded_bytes"]) is not int or stream["maximum_expanded_bytes"] != apk.MAX_EXPANDED
                    or type(stream["compressed_consumed_bytes"]) is not int or stream["compressed_consumed_bytes"] != pin[0]
                    or type(stream["compressed_read_bytes"]) is not int or stream["compressed_read_bytes"] != pin[0]
                    or archive["complete"] is not True or archive["refused"] is not False
                    or archive["scope"] != "bounded-tar-measured-subset" or archive["launch_qualified"] is not False
                    or type(archive["entry_count"]) is not int or archive["entry_count"] != count + 2
                    or type(archive["header_count"]) is not int or archive["header_count"] != 2 * (count + 2)
                    or info["pkgname"] != name[:-4] or info["pkgver"] != "1.47.4-r0" or info["arch"] != "aarch64"
                    or not isinstance(info["datahash"], str) or len(info["datahash"]) != 64
                    or any(c not in "0123456789abcdef" for c in info["datahash"])
                    or info["datahash"] != stream["members"][2]["compressed_sha256"]):
                return False
            consumed, expanded = 0, 0
            for member in stream["members"]:
                if (type(member["compressed_start"]) is not int or member["compressed_start"] != consumed
                        or not framing.integer(member["compressed_bytes"], 18, pin[0] - consumed)
                        or type(member["compressed_end"]) is not int or member["compressed_end"] != consumed + member["compressed_bytes"]
                        or not framing.integer(member["expanded_bytes"], 512, apk.MAX_EXPANDED - expanded)
                        or not framing.integer(member["header_bytes"], 10, framing.MAX_HEADER)
                        or any(not isinstance(member[key], str) or len(member[key]) != 64
                               or any(c not in "0123456789abcdef" for c in member[key])
                               for key in ("compressed_sha256", "expanded_sha256"))):
                    return False
                consumed = member["compressed_end"]; expanded += member["expanded_bytes"]
            if (consumed != pin[0] or type(stream["expanded_bytes"]) is not int or stream["expanded_bytes"] != expanded
                    or type(archive["archive_bytes_read"]) is not int or archive["archive_bytes_read"] != expanded):
                return False
            storage = value["storage"]
            if (storage["launch_qualified"] is not False or type(storage["reserved_logical_bytes"]) is not int
                    or storage["reserved_logical_bytes"] != census.DATASET_MAX or len(storage["files"]) != 1
                    or storage["files"][0]["name"] != "selected.jsonl" or storage["files"][0]["state"] != "complete"
                    or not framing.integer(storage["files"][0]["logical_bytes"], 1, census.DATASET_MAX)):
                return False
            if (child["outcome"] != "completed" or type(child["child_exit"]) is not int or child["child_exit"] != 0
                    or any(child[key] is not True for key in ("direct_child_reaped", "group_signals_confirmed", "output_complete", "final_cpu_observed"))
                    or child["strength"] != "monitored" or child["accounting_scope"] != "trusted-direct-process"
                    or child["hard_caps"] is not False or child["launch_qualified"] is not False
                    or type(child["cpu_guard_seconds"]) is not int or child["cpu_guard_seconds"] != 10
                    or type(child["footprint_guard_bytes"]) is not int or child["footprint_guard_bytes"] != 128 * 1024 * 1024
                    or not monitor.finite(child["cpu_observed_seconds"], 0, 10)
                    or not framing.integer(child["footprint_max_observed_bytes"], 0, 128 * 1024 * 1024 - 1)
                    or not framing.integer(child["sample_count"], 1, 3000)
                    or any(child[key] is not None for key in ("peak_memory_bytes", "process_tree_cpu_seconds", "process_tree_memory_bytes"))):
                return False
        return True
    except (KeyError, TypeError, ValueError, OverflowError):
        return False


def probe(source_work, reference_work):
    if not monitor.supported_host():
        raise store.Refused("qualified native APK stream host required")
    relative_path(source_work); relative_path(reference_work)
    relative = "target/harness-gateway-probes/apk-stream/" + uuid.uuid4().hex
    result = {"scope": "native-pinned-strict-apk-selected-data", "host_profile": monitor.host_profile(), "work": relative,
              "source_work": source_work, "reference_work": reference_work, "packages": {}, "vm_children": 0,
              "provider_calls": 0, "image_qualified": False, "launch_qualified": False}
    with store.Directory.root() as root, root.walk(reference_work, private=True) as references:
        reference = json.loads(references.read_file("receipt.json", maximum=65536))
        result["reference_qualified"] = census.qualifies(reference)
        if not result["reference_qualified"]:
            raise store.Refused("qualified public APK census reference required")
        with root.walk(relative, create=True, private=True) as attempts:
            for index, name in enumerate(census.PACKAGES):
                with references.walk(str(index), private=True) as prior:
                    raw, logical = (prior.read_file(kind + ".jsonl", maximum=census.DATASET_MAX) for kind in ("raw", "logical"))
                    if hashlib.sha256(raw).hexdigest() != reference["packages"][name]["census"]["raw"]["dataset_sha256"]:
                        raise store.Refused("public APK dataset producer hash disagreement")
                    expected, entries, bodies = selected_reference(raw, logical)
                with attempts.walk(str(index), create=True, private=True) as work:
                    args = [sys.executable, "-B", str(store.ROOT / "scripts/probe_harness_apk_stream.py"), "--worker", name, source_work, work.relative]
                    stdout, stderr, child = monitor.monitored_command(args, work, monitor.Limits(10, 128 * 1024 * 1024, time.monotonic() + 30),
                        strength="monitored", accounting_scope="trusted-direct-process")
                    work.create_file("stdout", stdout, maximum=16384); work.create_file("stderr", stderr, maximum=16384)
                    try: value = json.loads(stdout) if child["outcome"] == "completed" and not stderr else None
                    except (ValueError, UnicodeError): value = None
                    equal = False
                    if value is not None:
                        actual = work.read_file("selected.jsonl", maximum=census.DATASET_MAX)
                        equal = actual == expected and hashlib.sha256(actual).hexdigest() == value["dataset_sha256"]
                    result["packages"][name] = {"stream": value, "child": child, "stderr_empty": not stderr,
                        "private_dataset_matches_public": equal, "reference_entries": entries, "reference_body_bytes": bodies}
            result["apk_stream_qualified"] = qualifies(result)
            attempts.create_file("receipt.json", json.dumps(result, indent=2).encode(), maximum=65536)
    return result


if __name__ == "__main__":
    if len(sys.argv) == 5 and sys.argv[1] == "--worker":
        worker(sys.argv[2], sys.argv[3], sys.argv[4])
    elif len(sys.argv) == 3:
        report = probe(sys.argv[1], sys.argv[2]); print(json.dumps(report, indent=2))
        raise SystemExit(0 if report["apk_stream_qualified"] else 1)
    else:
        raise store.Refused("protected ISO output and qualified public APK reference directories required")
