#!/usr/bin/env python3
"""Public pinned-ISO stdout members, direct monitored guards, no host extraction."""

import hashlib
import json
import os
import shutil
import sys
import time
import uuid

from harness_guest_assets import ASSETS
import harness_monitored_worker as monitor
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_dependencies import diagnostic_command as bounded_command
from harness_runtime_profile import PinnedAsset, metadata_stamp
from probe_harness_tar_to_newc import PUBLIC_VERSION

ISO = "alpine-virt-3.24.2-aarch64.iso"
MEMBERS = {
    "boot/vmlinuz-virt": ("kernel", 32 * 1024 * 1024),
    "boot/initramfs-virt": ("base-initramfs.gz", 32 * 1024 * 1024),
    "boot/modloop-virt": ("public-drivers.squashfs", 32 * 1024 * 1024),
    "apks/aarch64/e2fsprogs-1.47.4-r0.apk": ("e2fsprogs.apk", 1024 * 1024),
    "apks/aarch64/e2fsprogs-libs-1.47.4-r0.apk": ("e2fsprogs-libs.apk", 1024 * 1024),
    "apks/aarch64/libcom_err-1.47.4-r0.apk": ("libcom_err.apk", 1024 * 1024),
}
# Independent legacy public-reader output hashes, rehashed through private held
# FDs before this diagnostic. Same ISO pin, no upstream implementation inspected.
REFERENCES = {"kernel": (10387968, "e45e1f6083d1ed45db6647b422e32b6ae6dc54de7b8190b7b97744fb293412e3"),
              "public-drivers.squashfs": (17743872, "32a189d5e4ae4417cf65bfcc91d2cc8ffdf5957fbbc1f055b037861c595b7328")}


def stream(work, asset, arguments, files, name, maximum, cancel=None):
    row, stderr = None, b""
    try:
        with files.file(name, maximum=maximum) as output:
            stdout, stderr, row = monitor.monitored_file_command(
                ["/usr/bin/tar", *arguments], work, monitor.Limits(30, 128 * 1024 * 1024, time.monotonic() + 20),
                input_asset=asset, output=output, strength="monitored", accounting_scope="trusted-direct-process", cancel=cancel)
            if stdout or stderr or row["outcome"] != "completed" or row["input_identity_verified"] is not True:
                raise store.Refused("ISO member stream unqualified")
    except store.Refused:
        if row is None:
            raise
    work.create_file(name + ".stderr", stderr, maximum=16384)
    return row


def member_sizes(data):
    sizes = {}
    try:
        for line in data.decode("ascii").splitlines():
            fields = line.split()
            if (len(fields) != 9 or not fields[0].startswith("-") or fields[8] not in MEMBERS
                    or fields[8] in sizes or not fields[4].isdigit()):
                raise store.Refused("fixed ISO member metadata refused")
            size = int(fields[4])
            if not 0 < size <= MEMBERS[fields[8]][1]:
                raise store.Refused("ISO declared member extent refused")
            sizes[fields[8]] = size
    except UnicodeError as error:
        raise store.Refused("ISO list alphabet refused") from error
    if set(sizes) != set(MEMBERS):
        raise store.Refused("complete fixed ISO member census required")
    return sizes


def child_qualifies(row, *, completed):
    try:
        return (row["outcome"] == completed and type(row["child_exit"]) is int
                and (row["child_exit"] == 0 if completed == "completed" else row["child_exit"] != 0)
                and row["direct_child_reaped"] is True and row["group_signals_confirmed"] is True
                and row["strength"] == "monitored" and row["accounting_scope"] == "trusted-direct-process"
                and row["hard_caps"] is False and row["launch_qualified"] is False
                and row["image_qualified"] is False and row["artifact_qualified"] is False
                and row["input_identity_verified"] is True and row["input_child_read_bytes"] is None
                and type(row["input_asset_bytes"]) is int and row["input_asset_bytes"] == ASSETS[ISO][0]
                and row["input_asset_sha256"] == ASSETS[ISO][1]
                and monitor.finite(row["cpu_observed_seconds"], 0, 30)
                and type(row["footprint_max_observed_bytes"]) is int
                and 0 <= row["footprint_max_observed_bytes"] < 128 * 1024 * 1024
                and type(row["sample_count"]) is int and row["sample_count"] >= 1
                and row["cpu_guard_seconds"] == 30 and row["footprint_guard_bytes"] == 128 * 1024 * 1024
                and row["peak_memory_bytes"] is None and row["process_tree_cpu_seconds"] is None
                and row["process_tree_memory_bytes"] is None
                and row["final_cpu_observed"] is (completed == "completed")
                and row["output_complete"] is (completed == "completed")
                and type(row["stderr_retained_bytes"]) is int and row["stderr_retained_bytes"] == 0)
    except (KeyError, TypeError, ValueError):
        return False


def qualifies(result):
    try:
        if (result["scope"] != "native-public-pinned-iso-stream" or not monitor.supported_host_profile(result["host_profile"])
                or result["public_reader"] != PUBLIC_VERSION or result["launch_qualified"] is not False
                or result["image_qualified"] is not False or type(result["vm_children"]) is not int or result["vm_children"] != 0
                or type(result["provider_calls"]) is not int or result["provider_calls"] != 0
                or type(result["reader_children_consumed"]) is not int or result["reader_children_consumed"] != 9
                or set(result["members"]) != set(MEMBERS) or not child_qualifies(result["listing"], completed="completed")):
            return False
        for member, (name, maximum) in MEMBERS.items():
            row = result["members"][member]
            size, digest, child = row["bytes"], row["sha256"], row["child"]
            if (not child_qualifies(child, completed="completed") or type(size) is not int or not 0 < size <= maximum
                    or not isinstance(digest, str) or len(digest) != 64 or any(c not in "0123456789abcdef" for c in digest)
                    or row["declared_bytes"] != size or type(row["declared_bytes"]) is not int
                    or any(type(child[k]) is not int or child[k] != size for k in ("stdout_known_written_bytes", "stdout_observed_bytes"))
                    or child["stdout_maximum_bytes"] != maximum or row["private_output_reverified"] is not True
                    or (name in REFERENCES and (size, digest) != REFERENCES[name])):
                return False
        for name, outcome in (("overflow", "output_limit"), ("cancel", "cancelled")):
            row = result["negative_controls"][name]
            if (not child_qualifies(row["child"], completed=outcome) or row["storage"]["files"][0]["state"] != "retained-incomplete"
                    or type(row["child"]["stdout_known_written_bytes"]) is not int):
                return False
        overflow, cancel = (result["negative_controls"][key]["child"] for key in ("overflow", "cancel"))
        if (overflow["stdout_observed_bytes"] != 129 or overflow["stdout_known_written_bytes"] != 0
                or cancel["stdout_known_written_bytes"] <= 0 or cancel["stdout_known_written_bytes"] >= REFERENCES["kernel"][0]):
            return False
        return True
    except (KeyError, TypeError, ValueError, OverflowError):
        return False


def probe():
    if not monitor.supported_host() or shutil.which("tar", path=os.defpath) != "/usr/bin/tar":
        raise store.Refused("qualified native ISO public reader required")
    relative = "target/harness-gateway-probes/iso-stream/" + uuid.uuid4().hex
    result = {"scope": "native-public-pinned-iso-stream", "host_profile": monitor.host_profile(), "work": relative,
              "members": {}, "negative_controls": {}, "vm_children": 0, "provider_calls": 0,
              "image_qualified": False, "launch_qualified": False, "reader_children_consumed": 0}
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as work:
        version, errors = bounded_command(["/usr/bin/tar", "--version"], work, deadline=time.monotonic() + 5)
        work.create_file("version.stdout", version); work.create_file("version.stderr", errors)
        if errors:
            raise store.Refused("public reader version unknown")
        result["public_reader"] = version.decode("ascii").strip()
        reservation = 16384 + sum(maximum for _, maximum in MEMBERS.values())
        files = PreparedFiles(work, maximum_logical_bytes=reservation, maximum_files=7)
        with root.walk("target/harness-gateway-probes/assets", private=True) as assets, PinnedAsset(assets, ISO, ASSETS[ISO]) as asset:
            result["listing"] = stream(work, asset, ["-tvf", "-", "--numeric-owner", "--no-recursion", *MEMBERS], files, "listing", 16384)
            result["reader_children_consumed"] += 1
            sizes = member_sizes(work.read_file("listing", maximum=16384))
            for member, (name, maximum) in MEMBERS.items():
                row = stream(work, asset, ["-xOf", "-", member], files, name, maximum)
                result["reader_children_consumed"] += 1
                # Source pin is known; derive output hash under its private held FD
                # and verify again through PinnedAsset without materializing it.
                fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW, dir_fd=work.fd)
                try:
                    metadata = store.validate(fd, work.device, directory=False, private=True)
                    if metadata.st_size != sizes[member]:
                        raise store.Refused("ISO streamed extent disagrees with listing")
                    hasher, count, deadline = hashlib.sha256(), 0, time.monotonic() + 10
                    while count < metadata.st_size:
                        if time.monotonic() >= deadline:
                            raise store.Refused("private ISO output hash expired")
                        data = os.read(fd, min(65536, metadata.st_size - count))
                        if not data:
                            raise store.Refused("private ISO output truncated")
                        hasher.update(data); count += len(data)
                    after = store.validate(fd, work.device, directory=False, private=True)
                    if os.read(fd, 1) or metadata_stamp(metadata) != metadata_stamp(after):
                        raise store.Refused("private ISO output changed")
                    digest = hasher.hexdigest()
                finally:
                    os.close(fd)
                with PinnedAsset(work, name, (sizes[member], digest)) as output:
                    output.check()
                result["members"][member] = {"bytes": metadata.st_size, "sha256": digest, "declared_bytes": sizes[member],
                                             "private_output_reverified": True, "child": row}
            for label, maximum in (("overflow", 128), ("cancel", 32 * 1024 * 1024)):
                with work.walk(label, create=True, private=True) as attempt:
                    partial = PreparedFiles(attempt, maximum_logical_bytes=maximum, maximum_files=1)
                    class AfterPrefix:
                        def is_set(self):
                            return bool(partial.entries and partial.entries["partial"]["known_written_bytes"])
                    row = stream(attempt, asset, ["-xOf", "-", "boot/vmlinuz-virt"], partial, "partial", maximum,
                                 cancel=AfterPrefix() if label == "cancel" else None)
                    result["negative_controls"][label] = {"child": row, "storage": partial.receipt()}
                    result["reader_children_consumed"] += 1
        result["storage"] = files.receipt()
        result["iso_stream_qualified"] = qualifies(result)
        work.create_file("receipt.json", json.dumps(result, indent=2).encode(), maximum=65536)
    return result


if __name__ == "__main__":
    if len(sys.argv) != 1:
        raise store.Refused("fixed public ISO diagnostic required")
    report = probe(); print(json.dumps(report, indent=2))
    raise SystemExit(0 if report["iso_stream_qualified"] else 1)
