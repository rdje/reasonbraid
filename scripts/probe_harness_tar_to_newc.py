#!/usr/bin/env python3
"""Actual pinned conversion, prior public-reference expectations and OS samples."""

import hashlib
import json
import os
import shutil
import sys
import time
import uuid

from harness_guest_assets import ASSETS, CODEX_PACKAGE
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_prepared_storage import PreparedFiles
from harness_runtime_dependencies import diagnostic_command as bounded_command
from harness_runtime_profile import PinnedAsset, metadata_stamp
import harness_tar_to_newc as codec
import harness_tar_stream as tar

ALPINE = "alpine-minirootfs-3.24.2-aarch64.tar.gz"
NAMES = (ALPINE, CODEX_PACKAGE)
PUBLIC_VERSION = "bsdtar 3.5.3 - libarchive 3.7.4 zlib/1.2.12 liblzma/5.4.3 bz2lib/1.0.8"
# Derived BEFORE conversion from REPAIR-0690 public tarfile reference JSONL.
EXPECTED = {
    ALPINE: (515, 8655157, 8727472, 0,
             "73ef1dfb2473be8bb4f6ff7ba9171d094ddfc84c3b3781e99e9ba5184ab195c1",
             "73ef1dfb2473be8bb4f6ff7ba9171d094ddfc84c3b3781e99e9ba5184ab195c1"),
    CODEX_PACKAGE: (54, 401678403, 401686620, 51,
                    "aabc40fc7a25c24b4e9499b9483cd9253f11e6eaee91ce03ce1ac6964af59712",
                    "446c7087f1bddfb8418f10d7d837f4ea5f3d5e4e68a2d8f8b5b96c78a0378e03"),
}
SAMPLES = {
    ALPINE: (("usr/lib/libz.so.1", "lrwxrwxrwx", 0, 0, len("libz.so.1.3.2")),
             ("usr/bin/yes", "lrwxrwxrwx", 0, 0, len("/bin/busybox")), ("bin", "drwxr-xr-x", 0, 0, 0),
             ("bin/busybox", "-rwxr-xr-x", 0, 0, 919304), ("etc/alpine-release", "-rw-r--r--", 0, 0, 7)),
    CODEX_PACKAGE: (("bin", "drwxr-xr-x", 1001, 1001, 0),
                    ("bin/codex", "-rwxr-xr-x", 1001, 1001, 248966648),
                    ("codex-package.json", "-rw-r--r--", 1001, 1001, 206)),
}
BODY_SAMPLE = {ALPINE: ("etc/alpine-release", 7, "e66b40ed1bd96d9633f75e17c7774a52f6a5316e62f816b26934d5bb20dfce16"),
               CODEX_PACKAGE: ("codex-package.json", 206, "f1ce2ea0cc378677228cdf5555aa951902fb1c3ea966c0a85ccdaf1e1486ec3f")}


def worker(name, relative):
    if name not in NAMES:
        raise store.Refused("fixed conversion asset required")
    with store.Directory.root() as root, root.walk(relative, private=True) as work:
        files = PreparedFiles(work, maximum_logical_bytes=codec.newc.MAX_OUTPUT, maximum_files=1)
        with root.walk("target/harness-gateway-probes/assets", private=True) as assets:
            with PinnedAsset(assets, name, ASSETS[name]) as asset:
                result = codec.convert(asset, files, "converted.cpio", maximum_output_bytes=codec.newc.MAX_OUTPUT,
                                       timestamp_precision="seconds-floor", deadline=time.monotonic() + 40,
                                       cancel=lambda: False)
        result["name"] = name
        print(json.dumps(result, sort_keys=True))


def verify_output(work, conversion, *, expected=None):
    if expected is None:
        expected = EXPECTED[conversion["name"]][2]
    if not tar.integer(expected, 124, codec.newc.MAX_OUTPUT):
        raise store.Refused("bounded private conversion extent required")
    codec.guard(time.monotonic() + 10, lambda: False); work.check()
    fd = os.open("converted.cpio", os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC, dir_fd=work.fd)
    try:
        before = store.validate(fd, work.device, directory=False, private=True)
        if before.st_size != expected:
            return False
        hasher, count, deadline = hashlib.sha256(), 0, time.monotonic() + 10
        while count < expected:
            codec.guard(deadline, lambda: False)
            chunk = os.read(fd, min(65536, expected - count))
            if not chunk:
                return False
            count += len(chunk); hasher.update(chunk)
        extra = os.read(fd, 1)
        after = store.validate(fd, work.device, directory=False, private=True)
        work.check()
        return (not extra and metadata_stamp(before) == metadata_stamp(after)
                and hasher.hexdigest() == conversion["readback"]["sha256"])
    finally:
        os.close(fd)


def public_samples(program, work, name):
    selected = [sample[0] for sample in SAMPLES[name]]
    captures = {}
    for label, arguments in (("names", ["-tf", "converted.cpio", "--no-recursion", *selected]),
                             ("metadata", ["-tvf", "converted.cpio", "--no-recursion", "--numeric-owner", *selected]),
                             ("body", ["-xOf", "converted.cpio", BODY_SAMPLE[name][0]])):
        stdout, stderr = bounded_command([program, *arguments], work, deadline=time.monotonic() + 5)
        work.create_file("public-" + label + ".stdout", stdout, maximum=16384)
        work.create_file("public-" + label + ".stderr", stderr, maximum=16384)
        if stderr:
            raise store.Refused("public archive sample stderr refused")
        captures[label] = stdout
    names = captures["names"].decode("ascii").splitlines()
    names_match = len(names) == len(selected) and {n.rstrip("/") for n in names} == set(selected)
    lines = captures["metadata"].decode("ascii").splitlines()
    metadata_match = len(lines) == len(selected)
    for line, (path, mode, uid, gid, size) in zip(lines, SAMPLES[name]):
        parts = line.split()
        metadata_match &= (len(parts) >= 9 and parts[0] == mode and parts[2:5] == [str(uid), str(gid), str(size)]
                           and parts[8].rstrip("/") == path)
    links_match = (name != ALPINE or (b"usr/bin/yes -> /bin/busybox" in captures["metadata"]
                                    and b"usr/lib/libz.so.1 -> libz.so.1.3.2" in captures["metadata"]))
    _, size, digest = BODY_SAMPLE[name]
    return {"commands_consumed": 3, "sample_names_match": names_match, "sample_metadata_match": bool(metadata_match),
            "literal_guest_links_match": links_match,
            "sample_body_matches": len(captures["body"]) == size and hashlib.sha256(captures["body"]).hexdigest() == digest,
            "scope": "fixed-public-os-reader-samples", "cpu_memory_accounting": None, "host_extraction": False}


def qualifies(result):
    try:
        if (result["scope"] != "native-pinned-tar-to-newc" or not monitor.supported_host_profile(result["host_profile"])
                or result["public_reader"] != PUBLIC_VERSION or result["image_qualified"] is not False
                or result["launch_qualified"] is not False or type(result["vm_children"]) is not int or result["vm_children"] != 0
                or type(result["provider_calls"]) is not int or result["provider_calls"] != 0
                or type(result["public_commands_consumed"]) is not int or result["public_commands_consumed"] != 7
                or set(result["assets"]) != set(NAMES)):
            return False
        for name in NAMES:
            row = result["assets"][name]
            value, child, public = row["conversion"], row["child"], row["public_samples"]
            count, bodies, extent, rounded, dataset, represented = EXPECTED[name]
            if (value["name"] != name or value["scope"] != "two-pass-pinned-tar-to-private-newc"
                    or value["complete"] is not True or value["source_identity_qualified"] is not True
                    or value["source_sha256"] != ASSETS[name][1] or type(value["source_bytes"]) is not int
                    or value["source_bytes"] != ASSETS[name][0] or value["source_dataset_sha256"] != dataset
                    or type(value["entries"]) is not int or value["entries"] != count
                    or type(value["file_body_bytes"]) is not int or value["file_body_bytes"] != bodies
                    or value["image_qualified"] is not False or value["launch_qualified"] is not False
                    or row["private_output_reverified"] is not True or row["stderr_empty"] is not True):
                return False
            for phase in ("first_pass", "second_pass"):
                part = value[phase]
                if (part["tar"]["complete"] is not True or part["tar"]["refused"] is not False
                        or type(part["tar"]["entry_count"]) is not int or part["tar"]["entry_count"] != count
                        or part["gzip"]["complete"] is not True or part["gzip"]["refused"] is not False
                        or type(part["tar"]["archive_bytes_read"]) is not int
                        or not tar.integer(part["gzip"]["expanded_bytes"], 1024, tar.MAX_ARCHIVE)
                        or part["tar"]["archive_bytes_read"] != part["gzip"]["expanded_bytes"]
                        or type(part["tar"]["declared_body_bytes"]) is not int or part["tar"]["declared_body_bytes"] != bodies
                        or type(part["gzip"]["compressed_read_bytes"]) is not int
                        or part["gzip"]["compressed_read_bytes"] != ASSETS[name][0]):
                    return False
            encoding, readback, storage = value["representation"], value["readback"], value["storage"]
            if (encoding["complete"] is not True or encoding["refused"] is not False
                    or any(type(encoding[k]) is not int or encoding[k] != count for k in ("entries_planned", "entries_started"))
                    or encoding["timestamp_precision"] != "seconds-floor" or type(encoding["fractional_timestamps_floored"]) is not int
                    or encoding["fractional_timestamps_floored"] != rounded
                    or any(type(encoding[k]) is not int or encoding[k] != extent for k in
                           ("encoded_bytes_known_written", "encoded_bytes_complete_chunks", "encoded_bytes_planned"))
                    or type(encoding["maximum_output_bytes"]) is not int or encoding["maximum_output_bytes"] != codec.newc.MAX_OUTPUT
                    or readback["scope"] != "independent-private-newc-field-readback" or readback["complete"] is not True
                    or readback["represented_dataset_sha256"] != represented or not isinstance(readback["sha256"], str)
                    or len(readback["sha256"]) != 64 or any(c not in "0123456789abcdef" for c in readback["sha256"])
                    or any(type(readback[k]) is not int or readback[k] != wanted for k, wanted in
                           (("encoded_bytes", extent), ("entries", count), ("file_body_bytes", bodies), ("fractional_timestamps_floored", rounded)))
                    or not tar.integer(readback["maximum_read_bytes"], 1, 65536)
                    or type(storage["reserved_logical_bytes"]) is not int or storage["reserved_logical_bytes"] != extent
                    or len(storage["files"]) != 1 or storage["files"][0]["name"] != "converted.cpio"
                    or storage["files"][0]["state"] != "complete" or type(storage["files"][0]["logical_bytes"]) is not int
                    or storage["files"][0]["logical_bytes"] != extent
                    or any(part["image_qualified"] is not False or part["launch_qualified"] is not False for part in (encoding, readback))
                    or storage["launch_qualified"] is not False or encoding["source_identity_qualified"] is not False):
                return False
            if (child["outcome"] != "completed" or type(child["child_exit"]) is not int or child["child_exit"] != 0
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
                    or child["process_tree_memory_bytes"] is not None):
                return False
            if (public["scope"] != "fixed-public-os-reader-samples" or public["host_extraction"] is not False
                    or public["cpu_memory_accounting"] is not None or type(public["commands_consumed"]) is not int
                    or public["commands_consumed"] != 3 or any(public[key] is not True for key in
                           ("sample_names_match", "sample_metadata_match", "literal_guest_links_match", "sample_body_matches"))):
                return False
        return True
    except (KeyError, TypeError, ValueError, OverflowError):
        return False


def probe():
    if not monitor.supported_host() or shutil.which("tar", path=os.defpath) != "/usr/bin/tar":
        raise store.Refused("qualified native host and fixed public OS reader required")
    relative = "target/harness-gateway-probes/tar-to-newc/" + uuid.uuid4().hex
    result = {"scope": "native-pinned-tar-to-newc", "host_profile": monitor.host_profile(), "work": relative,
              "assets": {}, "vm_children": 0, "provider_calls": 0, "image_qualified": False, "launch_qualified": False,
              "public_commands_consumed": 0}
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as attempts:
        stdout, stderr = bounded_command(["/usr/bin/tar", "--version"], attempts, deadline=time.monotonic() + 5)
        attempts.create_file("public-version.stdout", stdout); attempts.create_file("public-version.stderr", stderr)
        result["public_reader"] = stdout.decode("ascii").strip() if not stderr else None
        result["public_commands_consumed"] += 1
        for index, name in enumerate(NAMES):
            with attempts.walk(str(index), create=True, private=True) as work:
                arguments = [sys.executable, "-B", str(store.ROOT / "scripts/probe_harness_tar_to_newc.py"),
                             "--worker", name, work.relative]
                stdout, stderr, child = monitor.monitored_command(
                    arguments, work, monitor.Limits(30, 256 * 1024 * 1024, time.monotonic() + 45),
                    strength="monitored", accounting_scope="trusted-direct-process")
                work.create_file("stdout", stdout, maximum=16384); work.create_file("stderr", stderr, maximum=16384)
                try:
                    conversion = json.loads(stdout) if child["outcome"] == "completed" and not stderr else None
                except (ValueError, UnicodeError):
                    conversion = None
                verified, samples = False, None
                if conversion is not None:
                    verified = verify_output(work, conversion)
                    samples = public_samples("/usr/bin/tar", work, name)
                    result["public_commands_consumed"] += samples["commands_consumed"]
                row = {"conversion": conversion, "child": child, "stderr_empty": not stderr,
                       "private_output_reverified": verified, "public_samples": samples}
                work.create_file("receipt.json", json.dumps(row, indent=2).encode())
                result["assets"][name] = row
        result["conversion_qualified"] = qualifies(result)
        attempts.create_file("receipt.json", json.dumps(result, indent=2).encode())
    return result


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--worker":
        worker(sys.argv[2], sys.argv[3])
    elif len(sys.argv) == 1:
        result = probe(); print(json.dumps(result, indent=2))
        raise SystemExit(0 if result["conversion_qualified"] else 1)
    else:
        raise store.Refused("fixed conversion diagnostic required")
