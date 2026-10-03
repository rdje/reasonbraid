#!/usr/bin/env python3
"""Bounded actual APK v2 raw/public census; scripts/signatures remain inert."""

from collections import Counter
import hashlib
import json
import os
import sys
import tarfile
import time
import uuid

from harness_guest_paths import archive_name, link_target
import harness_gzip_stream as gzip_stream
import harness_monitored_worker as monitor
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_profile import PinnedAsset, relative_path
from harness_tar_stream import Entry, mtime_ns, integer
from harness_tar_to_newc import PinnedSource, row_bytes
from probe_harness_tar_contract import Observed, PUBLIC_TYPES

MAX_EXPANDED = 16 * 1024 * 1024
MAX_ENTRIES = 8192
MAX_METADATA = 16384
DATASET_MAX = 2 * 1024 * 1024
PACKAGES = {
    "e2fsprogs.apk": (184461, "52fd401e79ce6b0ff7648733ba4de3135083cd0132543534e72106e7ea767a00"),
    "e2fsprogs-libs.apk": (216701, "52124971ae397d599aadd79263fcd68fc9e271922ccf8185b124f35fe24c60c8"),
    "libcom_err.apk": (6577, "a75b5955ff57046e33fc2842cfe466dc77d8e68305d5c86c6646b38a069490a2"),
}
TYPES = {b"0": "file", b"\0": "file", b"1": "hardlink", b"2": "symlink", b"5": "directory"}


def pax_rows(data):
    if not isinstance(data, bytes) or len(data) > MAX_METADATA:
        raise store.Refused("bounded PAX body required")
    rows, offset = {}, 0
    while offset < len(data):
        separator = data.find(b" ", offset, min(len(data), offset + 10))
        if separator < 0 or not data[offset:separator].isdigit():
            raise store.Refused("APK PAX length refused")
        size = int(data[offset:separator])
        if not separator - offset + 3 <= size <= len(data) - offset:
            raise store.Refused("APK PAX extent refused")
        record = data[separator + 1:offset + size]
        key, equals, value = record[:-1].partition(b"=")
        if record[-1:] != b"\n" or not equals or not 0 < len(key) <= 128 or len(value) > 1024:
            raise store.Refused("APK PAX field bound refused")
        try:
            key, value = key.decode("ascii"), value.decode("ascii")
        except UnicodeError as error:
            raise store.Refused("APK PAX alphabet refused") from error
        if (any(c not in "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_.-" for c in key)
                or any(not 32 <= ord(c) <= 126 for c in value) or key in rows or len(rows) >= 32):
            raise store.Refused("APK PAX keys/values refused")
        rows[key] = value; offset += size
    return rows


def package_info(data):
    if not isinstance(data, bytes) or len(data) > MAX_METADATA:
        raise store.Refused("bounded PKGINFO body required")
    try:
        lines = data.decode("ascii").splitlines()
    except UnicodeError as error:
        raise store.Refused("PKGINFO alphabet refused") from error
    selected = {}
    if len(lines) > 128 or any(len(line) > 1024 for line in lines):
        raise store.Refused("PKGINFO line bound refused")
    for line in lines:
        if not line or line.startswith("#"):
            continue
        key, separator, value = line.partition(" = ")
        if not separator:
            raise store.Refused("PKGINFO framing refused")
        if key in ("pkgname", "pkgver", "arch", "datahash"):
            if key in selected or len(value) > 256:
                raise store.Refused("PKGINFO selected field refused")
            selected[key] = value
    return selected


def entry_for(member, pax):
    if member.type not in PUBLIC_TYPES or member.sparse is not None:
        raise store.Refused("unmeasured APK type refused")
    stamp = mtime_ns(pax["mtime"].encode()) if "mtime" in pax else int(member.mtime) * 1000000000
    name, target, kind = archive_name(member.name), member.linkname, TYPES[member.type]
    if kind == "symlink":
        link_target(name, target)
    elif kind == "hardlink":
        target = archive_name(target)
    return Entry(name, kind, member.mode, member.uid, member.gid, member.size, stamp, target)


def raw_census(framing, output):
    source, pending, rows = Observed(framing), None, []
    headers, types, dialects, keys, dataset = 0, Counter(), Counter(), set(), hashlib.sha256()
    body_total, checksummed, checksums_match, controls, signatures = 0, 0, 0, [], []
    metadata_max, binary, info, time_values = 0, 0, None, {"atime": set(), "ctime": set()}
    while True:
        offset = source.count
        header = source.exact(512)
        if header == bytes(512):
            if pending is not None or source.exact(512) != bytes(512):
                raise store.Refused("APK complete tar end required")
            tail = 1024
            while True:
                chunk = source.read(65536)
                if not chunk: break
                if any(chunk): raise store.Refused("APK nonzero tar tail refused")
                tail += len(chunk)
            if source.count % 512: raise store.Refused("APK tar alignment refused")
            break
        headers += 1
        if headers > MAX_ENTRIES: raise store.Refused("APK raw header bound reached")
        try:
            member = tarfile.TarInfo.frombuf(header, "ascii", "strict")
        except (tarfile.HeaderError, UnicodeError, ValueError) as error:
            raise store.Refused("APK raw public header refused") from error
        if member.type not in PUBLIC_TYPES + (b"x",) or not integer(member.size, 0, MAX_EXPANDED):
            raise store.Refused("APK raw kind/size refused")
        types[header[156:157].hex()] += 1; dialects[header[257:265].hex()] += 1
        if header[156:157] != member.type:
            raise store.Refused("raw/public APK type disagreement")
        binary += int(any(header[i] & 128 for i in (100, 108, 116, 124, 136)))
        if len(dialects) > 4: raise store.Refused("APK dialect bound refused")
        if member.type == b"x":
            if pending is not None or not 0 < member.size <= MAX_METADATA:
                raise store.Refused("APK local metadata sequence refused")
            pending = pax_rows(source.exact(member.size)); keys.update(pending)
            for key in time_values:
                if key in pending:
                    time_values[key].add(pending[key])
                    if len(time_values[key]) > 8: raise store.Refused("APK observed time-value bound reached")
            metadata_max = max(metadata_max, member.size)
            if len(keys) > 32: raise store.Refused("APK metadata keyword bound refused")
        else:
            entry = entry_for(member, pending or {})
            body_hash, sha1, remaining, small = hashlib.sha256(), hashlib.sha1(usedforsecurity=False), member.size, bytearray()
            if entry.name.startswith(".") and member.size > MAX_METADATA:
                raise store.Refused("APK control body bound refused")
            while remaining:
                data = source.exact(min(65536, remaining)); remaining -= len(data)
                body_hash.update(data); sha1.update(data)
                if entry.name == ".PKGINFO": small.extend(data)
            body_total += member.size
            encoded = row_bytes(entry, body_hash.hexdigest()); output.write(encoded); dataset.update(encoded)
            rows.append((offset, source.count + (-member.size % 512), entry.name, entry.kind))
            if entry.name.startswith(".SIGN."): signatures.append(entry.name)
            elif entry.name.startswith("."): controls.append(entry.name)
            if len(signatures) > 16 or len(controls) > 32: raise store.Refused("APK control/signature count refused")
            if entry.name == ".PKGINFO":
                if info is not None: raise store.Refused("duplicate APK package info refused")
                info = package_info(bytes(small))
            for key, value in (pending or {}).items():
                if key == "APK-TOOLS.checksum.SHA1" and entry.kind == "file":
                    checksummed += 1; checksums_match += int(value == sha1.hexdigest())
            pending = None
        source.skip(-member.size % 512)
    members = framing.receipt()["members"]
    boundaries, total = [], 0
    for member in members:
        total += member["expanded_bytes"]; boundaries.append(total)
    sections = []
    start = 0
    for end in boundaries:
        selected = [row for row in rows if start <= row[0] < end]
        sections.append({"start": start, "end": end, "entries": len(selected),
                         "kinds": dict(Counter("signature" if row[2].startswith(".SIGN.") else "control" if row[2].startswith(".") else "data" for row in selected)),
                         "entry_bodies_within_section": all(row[1] <= end for row in selected)})
        start = end
    return {"headers": headers, "entries": len(rows), "types_hex": dict(types), "magic_version_hex": dict(dialects),
            "pax_keywords": sorted(keys), "maximum_metadata_bytes": metadata_max, "binary_numeric_headers": binary,
            "body_bytes": body_total, "dataset_sha256": dataset.hexdigest(), "decoded_bytes": source.count,
            "decoded_sha256": source.hasher.hexdigest(), "gzip": framing.receipt(), "sections": sections,
            "regular_sha1_fields": checksummed, "regular_sha1_matches": checksums_match,
            "signature_names": signatures, "control_names": controls, "package_info": info,
            "observed_pax_times": {key: sorted(values) for key, values in time_values.items()}, "trailing_zero_bytes": tail}


def logical_census(framing, output):
    source, dataset, count, body_total, seen = Observed(framing), hashlib.sha256(), 0, 0, set()
    keys, info, kinds = set(), None, Counter()
    with tarfile.open(fileobj=source, mode="r|", bufsize=65536, stream=True, encoding="ascii", errors="strict") as archive:
        for member in archive:
            count += 1
            if count > MAX_ENTRIES or not integer(member.size, 0, MAX_EXPANDED) or len(member.pax_headers) > 32:
                raise store.Refused("APK public entry/size/PAX bound refused")
            entry = entry_for(member, member.pax_headers)
            if entry.name in seen: raise store.Refused("duplicate APK logical entry refused")
            seen.add(entry.name); kinds[entry.kind] += 1; keys.update(member.pax_headers)
            if len(keys) > 32: raise store.Refused("APK public keyword bound refused")
            for key, value in member.pax_headers.items():
                if len(key) > 128 or len(value) > 1024:
                    raise store.Refused("APK public metadata field refused")
            digest, small, body_count = hashlib.sha256(), bytearray(), 0
            if entry.kind == "file":
                if entry.name.startswith(".") and entry.size > MAX_METADATA:
                    raise store.Refused("APK public control body refused")
                with archive.extractfile(member) as body:
                    while True:
                        chunk = body.read(65536)
                        if not chunk: break
                        body_count += len(chunk); digest.update(chunk)
                        if len(chunk) > 65536 or body_count > entry.size:
                            raise store.Refused("APK public body extent refused")
                        if entry.name == ".PKGINFO": small.extend(chunk)
            if body_count != entry.size: raise store.Refused("APK public body count disagreement")
            body_total += body_count
            encoded = row_bytes(entry, digest.hexdigest()); output.write(encoded); dataset.update(encoded)
            if entry.name == ".PKGINFO": info = package_info(bytes(small))
        while source.read(65536): pass
    return {"entries": count, "body_bytes": body_total, "types": dict(kinds), "pax_keywords": sorted(keys),
            "dataset_sha256": dataset.hexdigest(), "decoded_bytes": source.count,
            "decoded_sha256": source.hasher.hexdigest(), "gzip": framing.receipt(), "package_info": info}


def worker(name, source_work, relative):
    if name not in PACKAGES: raise store.Refused("fixed APK census input required")
    relative_path(source_work)
    result = {"name": name, "input_bytes": PACKAGES[name][0], "input_sha256": PACKAGES[name][1],
              "strict_parser_qualified": False, "signature_verified": False, "image_qualified": False, "launch_qualified": False}
    with store.Directory.root() as root, root.walk(source_work, private=True) as assets, root.walk(relative, private=True) as work:
        files = PreparedFiles(work, maximum_logical_bytes=2 * DATASET_MAX, maximum_files=2)
        with PinnedAsset(assets, name, PACKAGES[name]) as asset:
            for kind, census in (("raw", raw_census), ("logical", logical_census)):
                deadline = time.monotonic() + 25
                source = PinnedSource(asset, deadline, lambda: False)
                framing = gzip_stream.Reader(source, compressed_bytes=asset.size, maximum_expanded_bytes=MAX_EXPANDED,
                                             maximum_members=3, deadline=deadline, cancel=lambda: False)
                with files.file(kind + ".jsonl", maximum=DATASET_MAX) as output:
                    result[kind] = census(framing, output)
                    if framing.receipt()["complete"] is not True:
                        raise store.Refused("APK gzip framing incomplete")
                    source.verify()
        result["storage"] = files.receipt()
    print(json.dumps(result, sort_keys=True))


def qualifies(result):
    try:
        if (result["scope"] != "native-pinned-apk-public-contract-census" or result["host_profile"] != "darwin-27.0-arm64"
                or any(result[key] is not False for key in ("strict_parser_qualified", "signature_verified", "image_qualified", "launch_qualified"))
                or type(result["vm_children"]) is not int or result["vm_children"] != 0
                or type(result["provider_calls"]) is not int or result["provider_calls"] != 0
                or set(result["packages"]) != set(PACKAGES)):
            return False
        for name, pin in PACKAGES.items():
            row = result["packages"][name]; value, child = row["census"], row["child"]
            if (value["name"] != name or type(value["input_bytes"]) is not int or value["input_bytes"] != pin[0]
                    or value["input_sha256"] != pin[1] or row["private_datasets_byte_equal"] is not True
                    or row["stderr_empty"] is not True or any(value[key] is not False for key in
                           ("strict_parser_qualified", "signature_verified", "image_qualified", "launch_qualified"))):
                return False
            raw, logical = value["raw"], value["logical"]
            for key in ("entries", "body_bytes", "decoded_bytes", "decoded_sha256", "dataset_sha256", "pax_keywords", "package_info"):
                if raw[key] != logical[key]: return False
            if (not integer(raw["entries"], 1, MAX_ENTRIES) or not integer(raw["body_bytes"], 1, MAX_EXPANDED)
                    or not integer(raw["decoded_bytes"], 1024, MAX_EXPANDED)
                    or not integer(raw["headers"], raw["entries"], MAX_ENTRIES) or type(raw["binary_numeric_headers"]) is not int
                    or raw["binary_numeric_headers"] != 0 or len(raw["signature_names"]) != 1
                    or ".PKGINFO" not in raw["control_names"]
                    or not integer(raw["regular_sha1_fields"], 1, MAX_ENTRIES)
                    or type(raw["regular_sha1_matches"]) is not int or raw["regular_sha1_matches"] != raw["regular_sha1_fields"]
                    or raw["package_info"]["arch"] != "aarch64"
                    or raw["package_info"]["pkgname"] != name[:-4] or raw["package_info"]["pkgver"] != "1.47.4-r0"
                    or not isinstance(raw["package_info"]["datahash"], str) or len(raw["package_info"]["datahash"]) != 64
                    or any(c not in "0123456789abcdef" for c in raw["package_info"]["datahash"])):
                return False
            if (raw["magic_version_hex"] != {"7573746172003030": raw["headers"]}
                    or raw["pax_keywords"] != ["APK-TOOLS.checksum.SHA1", "atime", "ctime"]
                    or raw["control_names"] != [".PKGINFO"]
                    or not isinstance(raw["types_hex"], dict) or set(raw["types_hex"]) != {"30", "32", "35", "78"}
                    or any(not integer(n, 1, MAX_ENTRIES) for n in raw["types_hex"].values())
                    or sum(raw["types_hex"].values()) != raw["headers"] or raw["types_hex"]["78"] != raw["entries"]
                    or raw["regular_sha1_fields"] != raw["types_hex"]["30"] - 2
                    or not integer(raw["maximum_metadata_bytes"], 1, MAX_METADATA)
                    or not isinstance(raw["observed_pax_times"], dict) or set(raw["observed_pax_times"]) != {"atime", "ctime"}
                    or any(not isinstance(values, list) or not 1 <= len(values) <= 8
                           or any(not isinstance(v, str) or not 1 <= len(v) <= 1024 for v in values)
                           for values in raw["observed_pax_times"].values())):
                return False
            storage = value["storage"]
            if (storage["launch_qualified"] is not False or type(storage["reserved_logical_bytes"]) is not int
                    or storage["reserved_logical_bytes"] != 2 * DATASET_MAX or len(storage["files"]) != 2
                    or any(file["name"] != kind + ".jsonl" or file["state"] != "complete"
                           or not integer(file["logical_bytes"], 1, DATASET_MAX)
                           for kind, file in zip(("raw", "logical"), storage["files"]))):
                return False
            if (len(raw["sections"]) != 3 or raw["sections"][0]["kinds"] != {"signature": 1}
                    or set(raw["sections"][1]["kinds"]) != {"control"} or set(raw["sections"][2]["kinds"]) != {"data"}
                    or any(section["entry_bodies_within_section"] is not True for section in raw["sections"])):
                return False
            start, entries = 0, 0
            for section in raw["sections"]:
                if (type(section["start"]) is not int or section["start"] != start
                        or not integer(section["end"], start + 1, MAX_EXPANDED)
                        or not integer(section["entries"], 1, MAX_ENTRIES)
                        or any(not integer(n, 1, MAX_ENTRIES) for n in section["kinds"].values())
                        or sum(section["kinds"].values()) != section["entries"]):
                    return False
                start, entries = section["end"], entries + section["entries"]
            if start != raw["decoded_bytes"] or entries != raw["entries"]: return False
            for part in (raw, logical):
                frame = part["gzip"]
                if (frame["complete"] is not True or frame["refused"] is not False or len(frame["members"]) != 3
                        or type(frame["compressed_read_bytes"]) is not int or frame["compressed_read_bytes"] != pin[0]
                        or type(frame["expanded_bytes"]) is not int
                        or frame["expanded_bytes"] != raw["decoded_bytes"]
                        or any(not isinstance(part[k], str) or len(part[k]) != 64 or any(c not in "0123456789abcdef" for c in part[k])
                               for k in ("dataset_sha256", "decoded_sha256"))):
                    return False
                if (any(not integer(member["expanded_bytes"], 1, MAX_EXPANDED)
                        or not integer(member["header_bytes"], 10, 8192)
                        or not integer(member["crc32"], 0, (1 << 32) - 1) for member in frame["members"])
                        or sum(member["expanded_bytes"] for member in frame["members"]) != raw["decoded_bytes"]):
                    return False
            if any(section["end"] - section["start"] != member["expanded_bytes"]
                   for section, member in zip(raw["sections"], raw["gzip"]["members"])): return False
            if (child["outcome"] != "completed" or type(child["child_exit"]) is not int or child["child_exit"] != 0
                    or child["direct_child_reaped"] is not True or child["group_signals_confirmed"] is not True
                    or child["output_complete"] is not True or child["final_cpu_observed"] is not True
                    or child["strength"] != "monitored" or child["accounting_scope"] != "trusted-direct-process"
                    or child["hard_caps"] is not False or child["launch_qualified"] is not False
                    or not monitor.finite(child["cpu_observed_seconds"], 0, 10)
                    or not integer(child["footprint_max_observed_bytes"], 0, 128 * 1024 * 1024 - 1)
                    or not integer(child["sample_count"], 1, 3000) or child["peak_memory_bytes"] is not None
                    or child["cpu_guard_seconds"] != 10 or child["footprint_guard_bytes"] != 128 * 1024 * 1024
                    or child["process_tree_cpu_seconds"] is not None or child["process_tree_memory_bytes"] is not None):
                return False
        return True
    except (KeyError, TypeError, ValueError, OverflowError):
        return False


def probe(source_work):
    if not monitor.supported_host(): raise store.Refused("qualified native APK census host required")
    relative_path(source_work)
    relative = "target/harness-gateway-probes/apk-contract/" + uuid.uuid4().hex
    result = {"scope": "native-pinned-apk-public-contract-census", "host_profile": "darwin-27.0-arm64",
              "work": relative, "source_work": source_work, "packages": {}, "vm_children": 0, "provider_calls": 0,
              "strict_parser_qualified": False, "signature_verified": False, "image_qualified": False, "launch_qualified": False}
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as attempts:
        for index, name in enumerate(PACKAGES):
            with attempts.walk(str(index), create=True, private=True) as work:
                arguments = [sys.executable, "-B", str(store.ROOT / "scripts/probe_harness_apk_contract.py"),
                             "--worker", name, source_work, work.relative]
                stdout, stderr, child = monitor.monitored_command(arguments, work,
                    monitor.Limits(10, 128 * 1024 * 1024, time.monotonic() + 30),
                    strength="monitored", accounting_scope="trusted-direct-process")
                work.create_file("stdout", stdout, maximum=16384); work.create_file("stderr", stderr, maximum=16384)
                try:
                    census = json.loads(stdout) if child["outcome"] == "completed" and not stderr else None
                except (ValueError, UnicodeError): census = None
                equal = False
                if census is not None:
                    a, b = (work.read_file(kind + ".jsonl", maximum=2 * 1024 * 1024) for kind in ("raw", "logical"))
                    equal = a == b and hashlib.sha256(a).hexdigest() == census["raw"]["dataset_sha256"]
                result["packages"][name] = {"census": census, "child": child, "stderr_empty": not stderr,
                                           "private_datasets_byte_equal": equal}
        result["apk_contract_qualified"] = qualifies(result)
        attempts.create_file("receipt.json", json.dumps(result, indent=2).encode(), maximum=65536)
    return result


if __name__ == "__main__":
    if len(sys.argv) == 5 and sys.argv[1] == "--worker": worker(sys.argv[2], sys.argv[3], sys.argv[4])
    elif len(sys.argv) == 2:
        report = probe(sys.argv[1]); print(json.dumps(report, indent=2))
        raise SystemExit(0 if report["apk_contract_qualified"] else 1)
    else: raise store.Refused("one protected ISO output directory required")
