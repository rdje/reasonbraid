#!/usr/bin/env python3
"""Bounded pinned publisher initramfs census, never host extraction or launch."""

from collections import Counter
import hashlib
import json
import stat
import sys
import time
import uuid
import zlib

from harness_guest_paths import archive_name, link_target
import harness_gzip_stream as gzip
import harness_monitored_worker as monitor
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_profile import PinnedAsset, relative_path
from harness_tar_to_newc import PinnedSource, guard
from harness_runtime_dependencies import diagnostic_command as bounded_command
import probe_harness_iso_stream as iso
import probe_harness_tar_to_newc as public

PIN = (10161578, "5b9de8ff7b4f3055f6cf940e1ff869790415cf81b7ea1e399ee60448bc1a2c4d")
MAX_EXPANDED = 128 * 1024 * 1024
MAX_ENTRIES = 8192
DATASET_MAX = store.MAX_BYTES
SAMPLE_MAX = 16 * 1024 * 1024
FIELDS = ("inode", "mode", "uid", "gid", "nlink", "mtime", "size", "major", "minor", "rmajor", "rminor", "namesize", "checksum")
KINDS = {stat.S_IFREG: "file", stat.S_IFDIR: "directory", stat.S_IFLNK: "symlink",
         stat.S_IFCHR: "character", stat.S_IFBLK: "block", stat.S_IFIFO: "fifo", stat.S_IFSOCK: "socket"}


class Observed:
    def __init__(self, source):
        self.source, self.count, self.hasher, self.maximum = source, 0, hashlib.sha256(), 0

    def read(self, size):
        if not gzip.integer(size, 1, gzip.CHUNK): raise store.Refused("bounded initramfs read required")
        data = self.source.read(size)
        if not isinstance(data, bytes) or len(data) > size: raise store.Refused("invalid initramfs source read")
        self.count += len(data); self.hasher.update(data); self.maximum = max(self.maximum, size)
        if self.count > MAX_EXPANDED: raise store.Refused("initramfs expansion refused")
        return data

    def exact(self, size):
        result = bytearray()
        if not gzip.integer(size, 0, gzip.CHUNK): raise store.Refused("bounded initramfs field required")
        while len(result) < size:
            data = self.read(size - len(result))
            if not data: raise store.Refused("truncated initramfs field")
            result.extend(data)
        return bytes(result)

    def pad(self):
        if any(self.exact(-self.count % 4)): raise store.Refused("nonzero newc alignment refused")


def census(source, output):
    observed, types, magics, rows, dataset = Observed(source), Counter(), Counter(), [], hashlib.sha256()
    names, body_bytes, groups, padding_bytes = set(), 0, {}, 0
    while True:
        if len(rows) >= MAX_ENTRIES: raise store.Refused("newc entry ceiling reached")
        start = observed.count
        header = observed.exact(110)
        if header[:6] not in (b"070701", b"070702") or any(c not in b"0123456789abcdefABCDEF" for c in header[6:]):
            raise store.Refused("newc public fixed fields refused")
        values = dict(zip(FIELDS, (int(header[6 + i*8:14 + i*8], 16) for i in range(13))))
        if not 1 <= values["namesize"] <= 4096: raise store.Refused("newc bounded name required")
        raw_name = observed.exact(values["namesize"])
        name_bytes, separator, remainder = raw_name.partition(b"\0")
        if not separator or any(remainder): raise store.Refused("newc name terminators refused")
        try: literal = name_bytes.decode("ascii")
        except UnicodeError as error: raise store.Refused("newc name alphabet refused") from error
        observed.pad()
        if literal == "TRAILER!!!":
            if values["size"] != 0 or values["checksum"] != 0: raise store.Refused("newc trailer body/checksum refused")
            trailer = {"offset": start, **values, "magic": header[:6].decode()}
            break
        name = archive_name(literal)
        kind = KINDS.get(stat.S_IFMT(values["mode"]))
        if kind is None or name in names or not values["nlink"]:
            raise store.Refused("newc kind, duplicate or link count refused")
        if name == "." and kind != "directory": raise store.Refused("newc root kind refused")
        if values["size"] > MAX_EXPANDED or (kind not in ("file", "symlink") and values["size"]):
            raise store.Refused("newc kind/body bounds refused")
        if header[:6] == b"070701" and values["checksum"]: raise store.Refused("newc non-CRC checksum refused")
        if kind == "symlink" and not 1 <= values["size"] <= 1024:
            raise store.Refused("newc symlink bound refused")
        remaining, body, checksum, target = values["size"], hashlib.sha256(), 0, b""
        while remaining:
            data = observed.exact(min(gzip.CHUNK, remaining))
            body.update(data); checksum = (checksum + sum(data)) & 0xffffffff; remaining -= len(data)
            if kind == "symlink": target += data
        if header[:6] == b"070702" and checksum != values["checksum"]:
            raise store.Refused("newc byte-sum checksum refused")
        observed.pad()
        if kind == "symlink":
            try: target = target.decode("ascii")
            except UnicodeError as error: raise store.Refused("newc link alphabet refused") from error
            link_target(name, target)
        else: target = ""
        row = {"name": name, "literal_name": literal, "kind": kind, "target": target,
               "magic": header[:6].decode(), "offset": start, "end": observed.count,
               "body_sha256": body.hexdigest(), **values}
        encoded = (json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n").encode("ascii")
        output.write(encoded); dataset.update(encoded); rows.append(row); names.add(name)
        types[kind] += 1; magics[row["magic"]] += 1; body_bytes += values["size"]
        if kind != "directory" and values["nlink"] > 1:
            group = (values["major"], values["minor"], values["inode"])
            groups.setdefault(group, []).append({"name": name, "nlink": values["nlink"], "size": values["size"], "body_sha256": row["body_sha256"]})
    while True:
        data = observed.read(gzip.CHUNK)
        if not data: break
        if any(data): raise store.Refused("nonzero post-trailer bytes refused")
        padding_bytes += len(data)
    return {"scope": "bounded-publisher-newc-field-census", "entries": len(rows), "kinds": dict(types),
            "magics": dict(magics), "body_bytes": body_bytes, "dataset_sha256": dataset.hexdigest(),
            "decoded_bytes": observed.count, "decoded_sha256": observed.hasher.hexdigest(),
            "maximum_read_bytes": observed.maximum, "trailer": trailer, "post_trailer_zero_bytes": padding_bytes,
            "hardlink_groups": list(groups.values()), "complete": True, "host_extraction": False}, rows


def verify_dataset(data, measured):
    """Derive all measured geometry/counters from bounded private rows again."""
    if not isinstance(data, bytes) or not 0 < len(data) <= DATASET_MAX or not data.endswith(b"\n"):
        raise store.Refused("bounded complete newc dataset required")
    lines = data.splitlines()
    if not 1 <= len(lines) < MAX_ENTRIES or any(len(line) > 16384 for line in lines):
        raise store.Refused("bounded newc dataset rows required")
    try: rows = [json.loads(line) for line in lines]
    except (ValueError, UnicodeError) as error: raise store.Refused("newc dataset JSON refused") from error
    kinds, magics, names, groups, end, bodies = Counter(), Counter(), set(), {}, 0, 0
    required = set(FIELDS) | {"name", "literal_name", "kind", "target", "magic", "offset", "end", "body_sha256"}
    for row in rows:
        if (type(row) is not dict or set(row) != required
                or any(not gzip.integer(row[k], 0, 0xffffffff) for k in FIELDS)
                or not gzip.integer(row["offset"], 0, MAX_EXPANDED) or row["offset"] != end
                or not gzip.integer(row["end"], 1, MAX_EXPANDED) or row["magic"] not in ("070701", "070702")
                or not digest(row["body_sha256"]) or type(row["kind"]) is not str or row["kind"] not in KINDS.values()
                or row["kind"] != KINDS.get(stat.S_IFMT(row["mode"]))
                or archive_name(row["literal_name"]) != row["name"] or row["name"] in names
                or not 1 <= row["namesize"] <= 4096 or row["namesize"] < len(row["literal_name"]) + 1
                or not row["nlink"] or type(row["target"]) is not str):
            raise store.Refused("newc private row fields refused")
        if (row["name"] == "." and row["kind"] != "directory"
                or row["kind"] not in ("file", "symlink") and row["size"]
                or row["magic"] == "070701" and row["checksum"]):
            raise store.Refused("newc private row kind/checksum refused")
        if row["kind"] == "symlink":
            link_target(row["name"], row["target"])
            if row["size"] != len(row["target"].encode("ascii")): raise store.Refused("newc link extent refused")
        elif row["target"]: raise store.Refused("newc non-link target refused")
        header_end = end + 110 + row["namesize"]
        expected_end = header_end + (-header_end % 4) + row["size"]
        expected_end += -expected_end % 4
        if row["end"] != expected_end: raise store.Refused("newc private row geometry refused")
        end = row["end"]; bodies += row["size"]; kinds[row["kind"]] += 1; magics[row["magic"]] += 1; names.add(row["name"])
        if row["kind"] != "directory" and row["nlink"] > 1:
            groups.setdefault((row["major"], row["minor"], row["inode"]), []).append(
                {k: row[k] for k in ("name", "nlink", "size", "body_sha256")})
    trailer = measured["trailer"]
    if (type(trailer) is not dict or set(trailer) != set(FIELDS) | {"offset", "magic"}
            or any(not gzip.integer(trailer[k], 0, 0xffffffff) for k in FIELDS)
            or type(trailer["offset"]) is not int or trailer["offset"] != end or trailer["size"] != 0
            or trailer["magic"] not in ("070701", "070702") or trailer["checksum"] != 0 or not 11 <= trailer["namesize"] <= 4096
            or not gzip.integer(measured["post_trailer_zero_bytes"], 0, MAX_EXPANDED)):
        raise store.Refused("newc trailer dataset geometry refused")
    final = end + 110 + trailer["namesize"]
    final += -final % 4
    if (type(measured["entries"]) is not int or measured["entries"] != len(rows)
            or type(measured["kinds"]) is not dict or type(measured["magics"]) is not dict
            or any(not gzip.integer(n, 1, MAX_ENTRIES - 1) for n in (*measured["kinds"].values(), *measured["magics"].values()))
            or measured["kinds"] != dict(kinds) or measured["magics"] != dict(magics)
            or type(measured["body_bytes"]) is not int or measured["body_bytes"] != bodies
            or measured["hardlink_groups"] != list(groups.values())
            or type(measured["decoded_bytes"]) is not int or measured["decoded_bytes"] != final + measured["post_trailer_zero_bytes"]
            or measured["dataset_sha256"] != hashlib.sha256(data).hexdigest()):
        raise store.Refused("newc private dataset summary disagreement")
    return rows


def public_digest(source, extent, deadline):
    remaining, pending, total, members, digest = extent, b"", 0, 0, hashlib.sha256()
    decoder = None
    while remaining or pending or decoder is not None:
        guard(deadline, lambda: False)
        if decoder is None:
            members += 1
            if members > gzip.MAX_MEMBERS: raise store.Refused("public initramfs member ceiling")
            decoder = zlib.decompressobj(31)
        if not pending and remaining:
            request = min(gzip.CHUNK, remaining); pending = source.read(request)
            if not isinstance(pending, bytes) or not 0 < len(pending) <= request: raise store.Refused("public gzip source extent refused")
            remaining -= len(pending)
        capacity = min(gzip.CHUNK, MAX_EXPANDED - total)
        if capacity <= 0: raise store.Refused("public initramfs expansion ceiling")
        incoming = pending
        try: data = decoder.decompress(incoming, max_length=capacity)
        except zlib.error as error: raise store.Refused("public initramfs gzip refused") from error
        pending = decoder.unused_data if decoder.eof else decoder.unconsumed_tail
        digest.update(data); total += len(data)
        if decoder.eof: decoder = None
        elif not data and pending == incoming: raise store.Refused("public gzip stalled or truncated")
    return {"decoded_bytes": total, "decoded_sha256": digest.hexdigest(), "members": members}


def worker(source_work, relative):
    relative_path(source_work)
    with store.Directory.root() as root, root.walk(source_work, private=True) as inputs, root.walk(relative, private=True) as work:
        with PinnedAsset(inputs, "base-initramfs.gz", PIN) as asset:
            deadline = time.monotonic() + 25
            source = PinnedSource(asset, deadline, lambda: False)
            framing = gzip.Reader(source, compressed_bytes=asset.size, maximum_expanded_bytes=MAX_EXPANDED,
                                  deadline=deadline, cancel=lambda: False)
            files = PreparedFiles(work, maximum_logical_bytes=DATASET_MAX, maximum_files=1)
            with files.file("entries.jsonl", maximum=DATASET_MAX) as output:
                measured, rows = census(framing, output)
                if framing.receipt()["complete"] is not True: raise store.Refused("whole initramfs framing required")
                source.verify()
            source = PinnedSource(asset, deadline, lambda: False)
            independent = public_digest(source, asset.size, deadline); source.verify()
            result = {"census": measured, "gzip": framing.receipt(), "public_gzip": independent,
                      "storage": files.receipt(), "source_bytes": asset.size, "source_sha256": asset.digest,
                      "source_identity_qualified": True, "image_qualified": False, "launch_qualified": False}
    print(json.dumps(result, sort_keys=True))


def digest(value):
    return type(value) is str and len(value) == 64 and all(c in "0123456789abcdef" for c in value)


def child_ok(row, *, streamed=False):
    try:
        cap = 30 if streamed else 10
        valid = (row["outcome"] == "completed" and type(row["child_exit"]) is int and row["child_exit"] == 0
                 and row["direct_child_reaped"] is True and row["group_signals_confirmed"] is True and row["output_complete"] is True
                 and row["strength"] == "monitored" and row["accounting_scope"] == "trusted-direct-process"
                 and all(row[k] is False for k in ("hard_caps", "launch_qualified"))
                 and monitor.finite(row["cpu_observed_seconds"], 0, cap) and row["final_cpu_observed"] is True
                 and type(row["footprint_max_observed_bytes"]) is int and 0 <= row["footprint_max_observed_bytes"] < 128 * 1024 * 1024
                 and type(row["sample_count"]) is int and row["sample_count"] >= 1
                 and type(row["cpu_guard_seconds"]) in (int, float) and row["cpu_guard_seconds"] == cap
                 and type(row["footprint_guard_bytes"]) is int and row["footprint_guard_bytes"] == 128 * 1024 * 1024
                 and all(row[k] is None for k in ("peak_memory_bytes", "process_tree_cpu_seconds", "process_tree_memory_bytes")))
        if streamed:
            valid = (valid and row["image_qualified"] is False and row["artifact_qualified"] is False
                     and row["input_identity_verified"] is True and row["input_child_read_bytes"] is None
                     and type(row["input_asset_bytes"]) is int and row["input_asset_bytes"] == PIN[0]
                     and row["input_asset_sha256"] == PIN[1] and row["output_complete"] is True
                     and type(row["stderr_retained_bytes"]) is int and row["stderr_retained_bytes"] == 0)
        return valid
    except (KeyError, TypeError, ValueError): return False


def qualifies(result):
    try:
        value, child = result["measurement"], result["child"]
        observed, framing, reference = value["census"], value["gzip"], value["public_gzip"]
        return (result["scope"] == "native-pinned-base-initramfs-contract"
                and monitor.supported_host_profile(result["host_profile"]) and result["public_reader"] == public.PUBLIC_VERSION
                and all(result[k] is False for k in ("image_qualified", "launch_qualified"))
                and type(result["vm_children"]) is int and result["vm_children"] == 0
                and type(result["provider_calls"]) is int and result["provider_calls"] == 0
                and result["stderr_empty"] is True and result["private_dataset_sha_matches"] is True
                and result["private_dataset_summary_matches"] is True and "dependent_refusal" not in result
                and result["all_public_names_match"] is True
                and type(result["public_commands_consumed"]) is int and result["public_commands_consumed"] == 4
                and child_ok(child)
                and value["source_identity_qualified"] is True and type(value["source_bytes"]) is int and value["source_bytes"] == PIN[0] and value["source_sha256"] == PIN[1]
                and all(value[k] is False for k in ("image_qualified", "launch_qualified"))
                and observed["scope"] == "bounded-publisher-newc-field-census"
                and observed["complete"] is True and observed["host_extraction"] is False
                and gzip.integer(observed["maximum_read_bytes"], 1, gzip.CHUNK)
                and gzip.integer(observed["entries"], 1, MAX_ENTRIES - 1) and digest(observed["dataset_sha256"])
                and gzip.integer(observed["decoded_bytes"], 124, MAX_EXPANDED)
                and framing["scope"] == "bounded-gzip-exact-extent" and framing["launch_qualified"] is False
                and framing["complete"] is True and framing["refused"] is False
                and type(framing["maximum_expanded_bytes"]) is int and framing["maximum_expanded_bytes"] == MAX_EXPANDED
                and type(framing["compressed_consumed_bytes"]) is int and framing["compressed_consumed_bytes"] == PIN[0]
                and type(framing["compressed_read_bytes"]) is int and framing["compressed_read_bytes"] == PIN[0]
                and type(reference["decoded_bytes"]) is int and type(framing["expanded_bytes"]) is int
                and reference["decoded_bytes"] == observed["decoded_bytes"] == framing["expanded_bytes"]
                and reference["decoded_sha256"] == observed["decoded_sha256"] and digest(observed["decoded_sha256"])
                and type(reference["members"]) is int and reference["members"] == len(framing["members"]) and 1 <= reference["members"] <= gzip.MAX_MEMBERS
                and type(value["storage"]["reserved_logical_bytes"]) is int and value["storage"]["reserved_logical_bytes"] == DATASET_MAX
                and value["storage"]["launch_qualified"] is False
                and len(value["storage"]["files"]) == 1 and value["storage"]["files"][0]["state"] == "complete"
                and value["storage"]["files"][0]["name"] == "entries.jsonl"
                and gzip.integer(value["storage"]["files"][0]["logical_bytes"], 1, DATASET_MAX)
                and child_ok(result["listing_child"], streamed=True)
                and len(result["samples"]) == 2 and len({r["name"] for r in result["samples"]}) == 2
                and all(gzip.integer(r["bytes"], 1, SAMPLE_MAX) and digest(r["sha256"])
                        and r["public_body_sha_matches"] is True and child_ok(r["child"], streamed=True) for r in result["samples"]))
    except (KeyError, TypeError, ValueError): return False


def sample_arguments(row):
    if (row["kind"] != "file" or not gzip.integer(row["size"], 1, SAMPLE_MAX)
            or archive_name(row["literal_name"]) != row["name"] or not digest(row["body_sha256"])):
        raise store.Refused("bounded fixed regular-file sample required")
    # bsdtar treats every argument after the first pathname as another pathname.
    return ["-xOf", "-", "--no-recursion", row["literal_name"]]


def probe(source_work):
    if not monitor.supported_host(): raise store.Refused("qualified native monitored host required")
    relative_path(source_work)
    relative = "target/harness-gateway-probes/initramfs-contract/" + uuid.uuid4().hex
    result = {"scope": "native-pinned-base-initramfs-contract", "host_profile": monitor.host_profile(), "work": relative,
              "image_qualified": False, "launch_qualified": False, "vm_children": 0, "provider_calls": 0, "samples": []}
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as work:
        version, errors = bounded_command(["/usr/bin/tar", "--version"], work, deadline=time.monotonic() + 5)
        result["public_reader"] = version.decode("ascii").strip()
        work.create_file("version.stdout", version); work.create_file("version.stderr", errors)
        if errors: raise store.Refused("public reader version unknown")
        stdout, stderr, child = monitor.monitored_command(
            [sys.executable, "-B", str(store.ROOT / "scripts/probe_harness_initramfs_contract.py"), "--worker", source_work, relative],
            work, monitor.Limits(10, 128 * 1024 * 1024, time.monotonic() + 30), strength="monitored", accounting_scope="trusted-direct-process")
        work.create_file("stdout", stdout, maximum=16384); work.create_file("stderr", stderr, maximum=16384)
        result.update(measurement=json.loads(stdout) if child["outcome"] == "completed" and not stderr else None,
                      child=child, stderr_empty=not stderr)
        work.create_file("measurement-receipt.json", json.dumps(result, indent=2).encode(), maximum=65536)
        try:
            if result["measurement"] is not None:
                data = work.read_file("entries.jsonl", maximum=DATASET_MAX)
                result["private_dataset_sha_matches"] = hashlib.sha256(data).hexdigest() == result["measurement"]["census"]["dataset_sha256"]
                rows = verify_dataset(data, result["measurement"]["census"])
                result["private_dataset_summary_matches"] = True
                candidates = sorted((r for r in rows if r["kind"] == "file" and 0 < r["size"] <= SAMPLE_MAX and r["nlink"] == 1),
                                    key=lambda r: r["size"], reverse=True)[:2]
                files = PreparedFiles(work, maximum_logical_bytes=DATASET_MAX + 2 * SAMPLE_MAX, maximum_files=3)
                with root.walk(source_work, private=True) as inputs, PinnedAsset(inputs, "base-initramfs.gz", PIN) as asset:
                    result["listing_child"] = iso.stream(work, asset, ["-tf", "-", "--no-recursion"], files, "public-names", DATASET_MAX)
                    names = [archive_name(line) for line in work.read_file("public-names", maximum=DATASET_MAX).decode("ascii").splitlines()]
                    result["all_public_names_match"] = names == [r["name"] for r in rows]
                    for i, row in enumerate(candidates):
                        label = "sample-" + str(i)
                        sample_child = iso.stream(work, asset, sample_arguments(row), files, label, SAMPLE_MAX)
                        with PinnedAsset(work, label, (row["size"], row["body_sha256"])) as sample:
                            source = PinnedSource(sample, time.monotonic() + 10, lambda: False)
                            while source.count < sample.size: source.read(min(gzip.CHUNK, sample.size - source.count))
                            source.verify()
                        result["samples"].append({"name": row["name"], "bytes": row["size"], "sha256": row["body_sha256"],
                                                  "public_body_sha_matches": True, "child": sample_child})
                result["public_commands_consumed"] = 1 + 1 + len(candidates)
        except (store.Refused, OSError, ValueError, UnicodeError) as error:
            result["dependent_refusal"] = type(error).__name__ + ": " + str(error)[:1024]
        result["initramfs_contract_qualified"] = qualifies(result)
        work.create_file("receipt.json", json.dumps(result, indent=2).encode(), maximum=65536)
    return result


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--worker": worker(sys.argv[2], sys.argv[3])
    elif len(sys.argv) == 2:
        result = probe(sys.argv[1]); print(json.dumps(result, indent=2))
        raise SystemExit(0 if result["initramfs_contract_qualified"] else 1)
    else: raise store.Refused("one protected ISO output directory required")
