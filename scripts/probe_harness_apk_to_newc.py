#!/usr/bin/env python3
"""Actual selected APK newc conversion with public metadata and private rehash."""

import hashlib
import json
import os
import shutil
import stat
import sys
import time
import uuid

import harness_monitored_worker as monitor
from harness_guest_paths import archive_name, link_target
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_dependencies import diagnostic_command as bounded_command
from harness_runtime_profile import PinnedAsset, relative_path
import harness_tar_stream as tar
import harness_tar_to_newc as codec
import probe_harness_apk_contract as census
import probe_harness_apk_stream as source_probe
import probe_harness_tar_to_newc as public

MAX_OUTPUT = 16 * 1024 * 1024
MODES = {"file": stat.S_IFREG, "directory": stat.S_IFDIR, "symlink": stat.S_IFLNK}


def reference_rows(data):
    if not isinstance(data, bytes) or len(data) > census.DATASET_MAX or not data.endswith(b"\n"):
        raise store.Refused("bounded selected public dataset required")
    rows = data.splitlines()
    if not 1 <= len(rows) <= codec.apk.MAX_ENTRIES:
        raise store.Refused("selected public count refused")
    trailer = 110 + len(b"TRAILER!!!\0")
    entries, digests, extent, bodies = [], [], trailer + (-trailer % 4), 0
    for row in rows:
        if len(row) > 4096:
            raise store.Refused("selected public row bound refused")
        try:
            values = json.loads(row)
            digest = values.pop("body_sha256")
            entry = tar.Entry(**values)
        except (ValueError, UnicodeError, AttributeError, TypeError, KeyError) as error:
            raise store.Refused("selected public row shape refused") from error
        if (type(entry.kind) is not str or entry.kind not in MODES or archive_name(entry.name) != entry.name or entry.name.startswith(".")
                or not tar.integer(entry.mode, 0, 0o7777) or not tar.integer(entry.uid, 0, tar.UINT32)
                or not tar.integer(entry.gid, 0, tar.UINT32) or type(entry.target) is not str
                or not tar.integer(entry.size, 0, 2 * 1024 * 1024)
                or not tar.integer(entry.mtime_ns, 0, tar.UINT32 * 1000000000) or entry.mtime_ns % 1000000000
                or not isinstance(digest, str) or len(digest) != 64 or any(c not in "0123456789abcdef" for c in digest)):
            raise store.Refused("measured public newc input refused")
        if entry.kind == "symlink":
            link_target(entry.name, entry.target)
            if entry.size:
                raise store.Refused("public link body refused")
        elif entry.target or (entry.kind == "directory" and entry.size):
            raise store.Refused("public target/directory body refused")
        header_name = 110 + len(entry.name.encode("ascii")) + 1
        body = entry.size if entry.kind == "file" else len(entry.target.encode("ascii")) if entry.kind == "symlink" else 0
        extent += header_name + (-header_name % 4) + body + (-body % 4)
        if extent > MAX_OUTPUT:
            raise store.Refused("public derived newc extent refused")
        entries.append(entry); digests.append(digest); bodies += entry.size
    return codec.Snapshot(tuple(entries), tuple(digests), hashlib.sha256(data).hexdigest(), bodies, {}), extent


def worker(name, source_work, relative):
    if name not in census.PACKAGES:
        raise store.Refused("fixed APK conversion input required")
    relative_path(source_work)
    with store.Directory.root() as root, root.walk(source_work, private=True) as assets, root.walk(relative, private=True) as work:
        files = PreparedFiles(work, maximum_logical_bytes=MAX_OUTPUT, maximum_files=1)
        with PinnedAsset(assets, name, census.PACKAGES[name]) as asset:
            result = codec.convert(asset, files, "converted.cpio", maximum_output_bytes=MAX_OUTPUT,
                                   timestamp_precision="exact-seconds", deadline=time.monotonic() + 25,
                                   cancel=lambda: False, apk_package=name[:-4])
        result["name"] = name
    print(json.dumps(result, sort_keys=True))


def public_metadata(work, snapshot):
    captures = {}
    for kind, args in (("names", ["-tf", "converted.cpio", "--no-recursion"]),
                       ("metadata", ["-tvf", "converted.cpio", "--no-recursion", "--numeric-owner"])):
        stdout, stderr = bounded_command(["/usr/bin/tar", *args], work, deadline=time.monotonic() + 5)
        work.create_file("public-" + kind + ".stdout", stdout)
        work.create_file("public-" + kind + ".stderr", stderr)
        if stderr:
            raise store.Refused("public newc metadata stderr refused")
        captures[kind] = stdout.decode("ascii")
    names = [name.rstrip("/") for name in captures["names"].splitlines()]
    expected = [entry.name for entry in snapshot.entries]
    lines = captures["metadata"].splitlines()
    matches = len(lines) == len(expected)
    for line, entry in zip(lines, snapshot.entries):
        fields = line.split()
        size = entry.size if entry.kind == "file" else len(entry.target.encode("ascii")) if entry.kind == "symlink" else 0
        matches &= (len(fields) >= 9 and fields[0] == stat.filemode(MODES[entry.kind] | entry.mode)
                    and fields[2:5] == [str(entry.uid), str(entry.gid), str(size)]
                    and fields[8].rstrip("/") == entry.name)
        if entry.kind == "symlink":
            matches &= line.endswith(entry.name + " -> " + entry.target)
    return {"scope": "fixed-public-newc-names-metadata", "commands_consumed": 2,
            "all_names_match": names == expected, "all_metadata_links_match": bool(matches),
            "host_extraction": False, "cpu_memory_accounting": None}


def qualifies(result):
    try:
        if (result["scope"] != "native-pinned-apk-to-private-newc" or not monitor.supported_host_profile(result["host_profile"])
                or result["public_reader"] != public.PUBLIC_VERSION or result["reference_qualified"] is not True
                or any(result[k] is not False for k in ("signature_verified", "image_qualified", "launch_qualified"))
                or type(result["vm_children"]) is not int or result["vm_children"] != 0
                or type(result["provider_calls"]) is not int or result["provider_calls"] != 0
                or type(result["public_commands_consumed"]) is not int or result["public_commands_consumed"] != 7
                or set(result["packages"]) != set(census.PACKAGES)):
            return False
        for name, pin in census.PACKAGES.items():
            row = result["packages"][name]; value, child, expected = row["conversion"], row["child"], row["reference"]
            count, body_fields, link_fields = source_probe.EXPECTED[name]
            if (value["scope"] != "two-pass-pinned-apk-to-private-newc" or value["name"] != name or value["apk_package"] != name[:-4]
                    or value["complete"] is not True or value["source_identity_qualified"] is not True
                    or value["source_sha256"] != pin[1] or type(value["source_bytes"]) is not int or value["source_bytes"] != pin[0]
                    or any(value[k] is not False for k in ("signature_verified", "image_qualified", "launch_qualified"))
                    or type(value["entries"]) is not int or value["entries"] != count
                    or type(expected["entries"]) is not int or expected["entries"] != count
                    or not isinstance(expected["dataset_sha256"], str) or len(expected["dataset_sha256"]) != 64
                    or any(c not in "0123456789abcdef" for c in expected["dataset_sha256"])
                    or not tar.integer(expected["file_body_bytes"], 1, codec.apk.MAX_EXPANDED)
                    or type(value["file_body_bytes"]) is not int or value["file_body_bytes"] != expected["file_body_bytes"]
                    or value["source_dataset_sha256"] != expected["dataset_sha256"]
                    or row["private_output_reverified"] is not True or row["public_reference_readback_matches"] is not True
                    or row["stderr_empty"] is not True or not tar.integer(expected["encoded_bytes"], 124, MAX_OUTPUT)):
                return False
            for phase in ("first_pass", "second_pass"):
                proof = value[phase]; selected = proof["apk"]
                if (selected["complete"] is not True or selected["refused"] is not False
                        or selected["package_name"] != name[:-4] or selected["atime_ctime_policy"] != "measured-zero-not-represented"
                        or any(selected[k] is not False for k in ("source_identity_qualified", "signature_verified", "image_qualified", "launch_qualified"))
                        or type(selected["payload_entries"]) is not int or selected["payload_entries"] != count
                        or type(selected["regular_body_sha1_verified"]) is not int or selected["regular_body_sha1_verified"] != body_fields
                        or type(selected["symlink_target_sha1_verified"]) is not int or selected["symlink_target_sha1_verified"] != link_fields
                        or selected["package_info"]["pkgname"] != name[:-4] or selected["package_info"]["pkgver"] != "1.47.4-r0"
                        or selected["package_info"]["arch"] != "aarch64"
                        or selected["package_info"]["datahash"] != proof["gzip"]["members"][2]["compressed_sha256"]
                        or proof["tar"]["complete"] is not True or proof["tar"]["refused"] is not False
                        or proof["gzip"]["complete"] is not True or proof["gzip"]["refused"] is not False
                        or type(proof["gzip"]["compressed_consumed_bytes"]) is not int or proof["gzip"]["compressed_consumed_bytes"] != pin[0]):
                    return False
            encoding, readback, storage = value["representation"], value["readback"], value["storage"]
            extent = expected["encoded_bytes"]
            if (encoding["complete"] is not True or encoding["refused"] is not False or encoding["timestamp_precision"] != "exact-seconds"
                    or type(encoding["maximum_output_bytes"]) is not int or encoding["maximum_output_bytes"] != MAX_OUTPUT
                    or any(type(encoding[k]) is not int or encoding[k] != extent for k in
                           ("encoded_bytes_planned", "encoded_bytes_known_written", "encoded_bytes_complete_chunks"))
                    or type(encoding["fractional_timestamps_floored"]) is not int or encoding["fractional_timestamps_floored"] != 0
                    or any(type(encoding[k]) is not int or encoding[k] != count for k in ("entries_planned", "entries_started"))
                    or readback["complete"] is not True or readback["represented_dataset_sha256"] != expected["dataset_sha256"]
                    or readback["scope"] != "independent-private-newc-field-readback"
                    or not isinstance(readback["sha256"], str) or len(readback["sha256"]) != 64
                    or any(c not in "0123456789abcdef" for c in readback["sha256"])
                    or type(readback["encoded_bytes"]) is not int or readback["encoded_bytes"] != extent
                    or type(readback["entries"]) is not int or readback["entries"] != count
                    or type(readback["file_body_bytes"]) is not int or readback["file_body_bytes"] != expected["file_body_bytes"]
                    or type(readback["fractional_timestamps_floored"]) is not int or readback["fractional_timestamps_floored"] != 0
                    or not tar.integer(readback["maximum_read_bytes"], 1, 65536)
                    or type(storage["reserved_logical_bytes"]) is not int or storage["reserved_logical_bytes"] != extent
                    or len(storage["files"]) != 1 or storage["files"][0]["name"] != "converted.cpio"
                    or storage["files"][0]["state"] != "complete" or type(storage["files"][0]["logical_bytes"]) is not int
                    or storage["files"][0]["logical_bytes"] != extent
                    or storage["launch_qualified"] is not False or encoding["source_identity_qualified"] is not False
                    or any(part["image_qualified"] is not False or part["launch_qualified"] is not False for part in (encoding, readback))):
                return False
            commands = row["public_metadata"]
            if (commands["scope"] != "fixed-public-newc-names-metadata" or type(commands["commands_consumed"]) is not int
                    or commands["commands_consumed"] != 2 or commands["all_names_match"] is not True
                    or commands["all_metadata_links_match"] is not True or commands["host_extraction"] is not False
                    or commands["cpu_memory_accounting"] is not None):
                return False
            if (child["outcome"] != "completed" or type(child["child_exit"]) is not int or child["child_exit"] != 0
                    or any(child[k] is not True for k in ("direct_child_reaped", "group_signals_confirmed", "output_complete", "final_cpu_observed"))
                    or child["strength"] != "monitored" or child["accounting_scope"] != "trusted-direct-process"
                    or child["hard_caps"] is not False or child["launch_qualified"] is not False
                    or type(child["cpu_guard_seconds"]) is not int or child["cpu_guard_seconds"] != 10
                    or type(child["footprint_guard_bytes"]) is not int or child["footprint_guard_bytes"] != 128 * 1024 * 1024
                    or not monitor.finite(child["cpu_observed_seconds"], 0, 10)
                    or not tar.integer(child["footprint_max_observed_bytes"], 0, 128 * 1024 * 1024 - 1)
                    or not tar.integer(child["sample_count"], 1, 3000)
                    or any(child[k] is not None for k in ("peak_memory_bytes", "process_tree_cpu_seconds", "process_tree_memory_bytes"))):
                return False
        return True
    except (KeyError, TypeError, ValueError, OverflowError):
        return False


def probe(source_work, reference_work):
    if not monitor.supported_host() or shutil.which("tar", path=os.defpath) != "/usr/bin/tar":
        raise store.Refused("qualified native host/public OS reader required")
    relative_path(source_work); relative_path(reference_work)
    relative = "target/harness-gateway-probes/apk-to-newc/" + uuid.uuid4().hex
    result = {"scope": "native-pinned-apk-to-private-newc", "host_profile": monitor.host_profile(), "work": relative,
              "source_work": source_work, "reference_work": reference_work, "packages": {}, "vm_children": 0,
              "provider_calls": 0, "signature_verified": False, "image_qualified": False, "launch_qualified": False,
              "public_commands_consumed": 0}
    with store.Directory.root() as root, root.walk(reference_work, private=True) as references:
        reference = json.loads(references.read_file("receipt.json", maximum=65536))
        result["reference_qualified"] = source_probe.qualifies(reference)
        if not result["reference_qualified"]:
            raise store.Refused("qualified selected public reference required")
        with root.walk(relative, create=True, private=True) as attempts:
            stdout, stderr = bounded_command(["/usr/bin/tar", "--version"], attempts, deadline=time.monotonic() + 5)
            attempts.create_file("public-version.stdout", stdout); attempts.create_file("public-version.stderr", stderr)
            result["public_reader"] = stdout.decode("ascii").strip() if not stderr else None
            result["public_commands_consumed"] += 1
            for index, name in enumerate(census.PACKAGES):
                with references.walk(str(index), private=True) as prior:
                    data = prior.read_file("selected.jsonl", maximum=census.DATASET_MAX)
                    if hashlib.sha256(data).hexdigest() != reference["packages"][name]["stream"]["dataset_sha256"]:
                        raise store.Refused("selected public dataset producer hash disagreement")
                    snapshot, extent = reference_rows(data)
                with attempts.walk(str(index), create=True, private=True) as work:
                    args = [sys.executable, "-B", str(store.ROOT / "scripts/probe_harness_apk_to_newc.py"), "--worker", name, source_work, work.relative]
                    stdout, stderr, child = monitor.monitored_command(args, work, monitor.Limits(10, 128 * 1024 * 1024, time.monotonic() + 30),
                        strength="monitored", accounting_scope="trusted-direct-process")
                    work.create_file("stdout", stdout, maximum=16384); work.create_file("stderr", stderr, maximum=16384)
                    try: value = json.loads(stdout) if child["outcome"] == "completed" and not stderr else None
                    except (ValueError, UnicodeError): value = None
                    verified, matched, metadata = False, False, None
                    if value is not None:
                        verified = public.verify_output(work, value, expected=extent)
                        readback = codec.inspect(work, "converted.cpio", snapshot, expected_bytes=extent,
                            deadline=time.monotonic() + 10, cancel=lambda: False)
                        matched = readback == value["readback"]
                        metadata = public_metadata(work, snapshot)
                        result["public_commands_consumed"] += metadata["commands_consumed"]
                    result["packages"][name] = {"conversion": value, "child": child, "stderr_empty": not stderr,
                        "private_output_reverified": verified, "public_reference_readback_matches": matched, "public_metadata": metadata,
                        "reference": {"entries": len(snapshot.entries), "file_body_bytes": snapshot.file_body_bytes,
                                      "dataset_sha256": snapshot.dataset_digest, "encoded_bytes": extent}}
            result["apk_conversion_qualified"] = qualifies(result)
            attempts.create_file("receipt.json", json.dumps(result, indent=2).encode(), maximum=65536)
    return result


if __name__ == "__main__":
    if len(sys.argv) == 5 and sys.argv[1] == "--worker": worker(sys.argv[2], sys.argv[3], sys.argv[4])
    elif len(sys.argv) == 3:
        result = probe(sys.argv[1], sys.argv[2]); print(json.dumps(result, indent=2))
        raise SystemExit(0 if result["apk_conversion_qualified"] else 1)
    else: raise store.Refused("protected ISO outputs and qualified selected APK reference directories required")
