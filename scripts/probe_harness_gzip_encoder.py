#!/usr/bin/env python3
"""Actual bounded pinned-base decode/re-encode and independent gzip readback."""

import hashlib
import json
import sys
import time
import uuid

import harness_gzip_encoder as encoder
import harness_gzip_stream as gzip
import harness_monitored_worker as monitor
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_profile import PinnedAsset, relative_path
from harness_tar_to_newc import PinnedSource
import probe_harness_initramfs_contract as base

EXPANDED = 28517208
DIGEST = "b368ae53584c36a8f7a069c5a669d2699290c04652c76d85f02ac7cf32fce097"
MAX_OUTPUT = 32 * 1024 * 1024


def worker(source_work, relative):
    relative_path(source_work)
    with store.Directory.root() as root, root.walk(source_work, private=True) as inputs, root.walk(relative, private=True) as work:
        files = PreparedFiles(work, maximum_logical_bytes=MAX_OUTPUT, maximum_files=1)
        with PinnedAsset(inputs, "base-initramfs.gz", base.PIN) as asset:
            deadline = time.monotonic() + 25
            source = PinnedSource(asset, deadline, lambda: False)
            framing = gzip.Reader(source, compressed_bytes=asset.size, maximum_expanded_bytes=base.MAX_EXPANDED,
                                  maximum_members=1, deadline=deadline, cancel=lambda: False)
            received, digest = 0, hashlib.sha256()
            def verify():
                if framing.receipt()["complete"] is not True or received != EXPANDED or digest.hexdigest() != DIGEST:
                    raise store.Refused("complete qualified expanded base required before encoding finish")
                source.verify()
            with files.file("encoded.gz", maximum=MAX_OUTPUT) as output:
                stream = encoder.Encoder(output, expanded_bytes=EXPANDED, maximum_compressed_bytes=MAX_OUTPUT,
                                         verify_input=verify, deadline=deadline, cancel=lambda:False)
                while True:
                    data = framing.read(gzip.CHUNK)
                    if not data: break
                    received += len(data); digest.update(data); stream.write(data)
                stream.finish()
        encoded = stream.receipt()
        with PinnedAsset(work, "encoded.gz", (encoded["encoded_bytes_known_written"], encoded["encoded_sha256_complete_chunks"])) as asset:
            source = PinnedSource(asset, deadline, lambda: False)
            readback = gzip.Reader(source, compressed_bytes=asset.size, maximum_expanded_bytes=base.MAX_EXPANDED,
                                   maximum_members=1, deadline=deadline, cancel=lambda:False)
            hashed, count = hashlib.sha256(), 0
            while True:
                data = readback.read(gzip.CHUNK)
                if not data: break
                hashed.update(data); count += len(data)
            source.verify()
            if count != EXPANDED or hashed.hexdigest() != DIGEST: raise store.Refused("encoded private decoded bytes disagree")
            source = PinnedSource(asset, deadline, lambda:False)
            independent = base.public_digest(source, asset.size, deadline); source.verify()
        result = {"encoding": encoded, "source_gzip": framing.receipt(), "readback_gzip": readback.receipt(),
                  "public_decoded": independent, "decoded_bytes": count, "decoded_sha256": hashed.hexdigest(),
                  "source_bytes": base.PIN[0], "source_sha256": base.PIN[1], "source_identity_qualified": True,
                  "storage": files.receipt(), "image_qualified": False, "launch_qualified": False}
    print(json.dumps(result, sort_keys=True))


def qualifies(result):
    try:
        value, encoded = result["conversion"], result["conversion"]["encoding"]
        length = encoded["encoded_bytes_known_written"]
        if (result["scope"] != "native-pinned-base-private-gzip-encoding" or not monitor.supported_host_profile(result["host_profile"])
                or result["stderr_empty"] is not True or result["private_output_reverified"] is not True
                or not base.child_ok(result["child"]) or result["image_qualified"] is not False or result["launch_qualified"] is not False
                or type(result["vm_children"]) is not int or result["vm_children"] != 0
                or type(result["provider_calls"]) is not int or result["provider_calls"] != 0
                or value["source_identity_qualified"] is not True or type(value["source_bytes"]) is not int
                or value["source_bytes"] != base.PIN[0] or value["source_sha256"] != base.PIN[1]
                or value["image_qualified"] is not False or value["launch_qualified"] is not False
                or encoded["scope"] != "bounded-private-single-member-gzip-encoding"
                or encoded["complete"] is not True or encoded["refused"] is not False or encoded["input_checkpoint_passed"] is not True
                or not gzip.integer(length, 20, MAX_OUTPUT) or not base.digest(encoded["encoded_sha256_complete_chunks"])
                or type(encoded["encoded_bytes_complete_chunks"]) is not int or encoded["encoded_bytes_complete_chunks"] != length
                or type(encoded["maximum_compressed_bytes"]) is not int or encoded["maximum_compressed_bytes"] != MAX_OUTPUT
                or any(type(encoded[k]) is not int or encoded[k] != EXPANDED for k in ("expanded_bytes_expected", "expanded_bytes_received"))
                or encoded["expanded_sha256_received"] != DIGEST
                or not gzip.integer(encoded["maximum_input_chunk_bytes"], 1, gzip.CHUNK)
                or not gzip.integer(encoded["maximum_returned_block_bytes"], 10, encoder.MAX_RETURNED)
                or type(encoded["returned_block_ceiling_bytes"]) is not int or encoded["returned_block_ceiling_bytes"] != encoder.MAX_RETURNED
                or any(encoded[k] is not False for k in ("source_identity_qualified", "artifact_qualified", "image_qualified", "launch_qualified"))
                or any(type(encoded[k]) is not int or encoded[k] != v for k, v in
                       (("gzip_members", 1), ("compression_level", 6), ("window_bits", -15), ("memory_level", 8), ("gzip_mtime", 0), ("gzip_os", 255)))):
            return False
        for key, size in (("source_gzip", base.PIN[0]), ("readback_gzip", length)):
            proof = value[key]
            if (proof["complete"] is not True or proof["refused"] is not False
                    or proof["scope"] != "bounded-gzip-exact-extent" or proof["launch_qualified"] is not False
                    or any(type(proof[k]) is not int or proof[k] != size for k in ("compressed_bytes", "compressed_read_bytes", "compressed_consumed_bytes"))
                    or type(proof["expanded_bytes"]) is not int or proof["expanded_bytes"] != EXPANDED
                    or type(proof["maximum_expanded_bytes"]) is not int or proof["maximum_expanded_bytes"] != base.MAX_EXPANDED
                    or type(proof["maximum_members"]) is not int or proof["maximum_members"] != 1
                    or len(proof["members"]) != 1 or proof["members"][0]["expanded_sha256"] != DIGEST): return False
        if value["readback_gzip"]["members"][0]["compressed_sha256"] != encoded["encoded_sha256_complete_chunks"]: return False
        if (not gzip.integer(encoded["expanded_crc32_received"], 0, 0xffffffff)
                or type(value["readback_gzip"]["members"][0]["crc32"]) is not int
                or value["readback_gzip"]["members"][0]["crc32"] != encoded["expanded_crc32_received"]): return False
        public = value["public_decoded"]; storage = value["storage"]
        return (type(value["decoded_bytes"]) is int and value["decoded_bytes"] == EXPANDED and value["decoded_sha256"] == DIGEST
                and type(public["decoded_bytes"]) is int and public["decoded_bytes"] == EXPANDED and public["decoded_sha256"] == DIGEST
                and type(public["members"]) is int and public["members"] == 1
                and type(storage["reserved_logical_bytes"]) is int and storage["reserved_logical_bytes"] == MAX_OUTPUT
                and storage["launch_qualified"] is False and len(storage["files"]) == 1
                and storage["files"][0]["name"] == "encoded.gz" and storage["files"][0]["state"] == "complete"
                and type(storage["files"][0]["logical_bytes"]) is int and storage["files"][0]["logical_bytes"] == length)
    except (KeyError, TypeError, ValueError): return False


def probe(source_work):
    if not monitor.supported_host(): raise store.Refused("qualified native monitored host required")
    relative_path(source_work)
    relative = "target/harness-gateway-probes/gzip-encoding/" + uuid.uuid4().hex
    result = {"scope": "native-pinned-base-private-gzip-encoding", "host_profile": monitor.host_profile(), "work": relative,
              "image_qualified": False, "launch_qualified": False, "vm_children": 0, "provider_calls": 0,
              "private_output_reverified": False}
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as work:
        stdout, stderr, child = monitor.monitored_command(
            [sys.executable, "-B", str(store.ROOT / "scripts/probe_harness_gzip_encoder.py"), "--worker", source_work, relative],
            work, monitor.Limits(10, 128 * 1024 * 1024, time.monotonic()+30), strength="monitored", accounting_scope="trusted-direct-process")
        work.create_file("stdout", stdout, maximum=16384); work.create_file("stderr", stderr, maximum=16384)
        result.update(conversion=json.loads(stdout) if child["outcome"] == "completed" and not stderr else None,
                      child=child, stderr_empty=not stderr)
        work.create_file("producer-receipt.json", json.dumps(result, indent=2).encode(), maximum=65536)
        if result["conversion"] is not None:
            encoded = result["conversion"]["encoding"]
            with PinnedAsset(work, "encoded.gz", (encoded["encoded_bytes_known_written"], encoded["encoded_sha256_complete_chunks"])) as asset:
                source = PinnedSource(asset, time.monotonic()+10, lambda:False)
                public = base.public_digest(source, asset.size, time.monotonic()+10); source.verify()
            result["private_output_reverified"] = public == result["conversion"]["public_decoded"]
        result["gzip_encoding_qualified"] = qualifies(result)
        work.create_file("receipt.json", json.dumps(result, indent=2).encode(), maximum=65536)
    return result


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--worker": worker(sys.argv[2], sys.argv[3])
    elif len(sys.argv) == 2:
        result = probe(sys.argv[1]); print(json.dumps(result, indent=2))
        raise SystemExit(0 if result["gzip_encoding_qualified"] else 1)
    else: raise store.Refused("one protected ISO output directory required")
