#!/usr/bin/env python3
"""Fixed synthetic newc/public archive-reader control; no host extraction."""

import hashlib
import json
import os
import shutil
import sys
import time
import uuid

import harness_newc_stream as newc
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_dependencies import diagnostic_command as bounded_command
from harness_tar_stream import Entry

BODY = b"bounded newc fixture\n"


def qualifies(result):
    try:
        return (result["scope"] == "native-synthetic-newc-public-reader"
                and result["host_profile"] == "darwin-arm64"
                and result["launch_qualified"] is False and result["image_qualified"] is False
                and type(result["vm_children"]) is int and result["vm_children"] == 0
                and type(result["provider_calls"]) is int and result["provider_calls"] == 0
                and result["public_reader"] == "bsdtar 3.5.3 - libarchive 3.7.4 zlib/1.2.12 liblzma/5.4.3 bz2lib/1.0.8"
                and type(result["public_commands_consumed"]) is int and result["public_commands_consumed"] == 4
                and result["fixture_body_sha256"] == hashlib.sha256(BODY).hexdigest()
                and result["public_names_match"] is True and result["public_hardlink_seen"] is True
                and result["public_guest_absolute_link_seen"] is True and result["public_regular_body_matches"] is True
                and result["representation"]["complete"] is True and result["representation"]["refused"] is False
                and result["representation"]["timestamp_precision"] == "exact-seconds"
                and type(result["representation"]["entries_started"]) is int
                and result["representation"]["entries_started"] == 4
                and type(result["representation"]["encoded_bytes_known_written"]) is int
                and result["representation"]["encoded_bytes_known_written"] == 620
                and type(result["representation"]["encoded_bytes_planned"]) is int
                and result["representation"]["encoded_bytes_planned"] == 620
                and result["storage"]["files"][0]["state"] == "complete"
                and type(result["storage"]["files"][0]["logical_bytes"]) is int
                and result["storage"]["files"][0]["logical_bytes"] == 620
                and result["representation"]["image_qualified"] is False
                and result["representation"]["source_identity_qualified"] is False
                and result["representation"]["launch_qualified"] is False)
    except (KeyError, TypeError, ValueError):
        return False


def probe():
    import platform
    if sys.platform != "darwin" or platform.machine() != "arm64":
        raise store.Refused("native newc public-reader host required")
    # Fixed installed OS public utility, trusted/read-only external input.
    program = shutil.which("tar", path=os.defpath)
    if program != "/usr/bin/tar":
        raise store.Refused("fixed OS public archive reader required")
    relative = "target/harness-gateway-probes/newc-stream/" + uuid.uuid4().hex
    stamp = 1700000000000000000
    records = [Entry(".", "directory", 0o750, 12, 34, 0, stamp, ""),
               Entry("file", "file", 0o640, 12, 34, len(BODY), stamp, ""),
               Entry("alias", "hardlink", 0o640, 12, 34, 0, stamp, "file"),
               Entry("absolute", "symlink", 0o777, 12, 34, 0, stamp, "/file")]
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as work:
        plan = newc.Plan(records, maximum_entries=4, maximum_output_bytes=4096, timestamp_precision="exact-seconds")
        files = PreparedFiles(work, maximum_logical_bytes=4096, maximum_files=1)
        with files.file("fixture.cpio", maximum=4096) as output:
            emitter = newc.Emitter(plan, output, deadline=time.monotonic() + 5, cancel=lambda: False)
            while True:
                entry = emitter.next_entry()
                if entry is None:
                    break
                if entry.kind == "file":
                    emitter.write_body(BODY)
            emitter.finish()
        captures = {}
        for name, args in (("version", ["--version"]), ("names", ["-tf", "fixture.cpio"]),
                           ("metadata", ["-tvf", "fixture.cpio", "--numeric-owner"]),
                           ("body", ["-xOf", "fixture.cpio", "file"])):
            stdout, stderr = bounded_command([program, *args], work, deadline=time.monotonic() + 5)
            work.create_file(name + ".stdout", stdout, maximum=16384)
            work.create_file(name + ".stderr", stderr, maximum=16384)
            if stderr:
                raise store.Refused("synthetic public reader stderr refused")
            captures[name] = stdout
        result = {"scope": "native-synthetic-newc-public-reader", "host_profile": "darwin-arm64", "work": relative,
                  "public_reader": captures["version"].decode().strip(),
                  "public_names_match": captures["names"] == b".\nfile\nalias\nabsolute\n",
                  "public_hardlink_seen": b"alias link to file" in captures["metadata"],
                  "public_guest_absolute_link_seen": b"absolute -> /file" in captures["metadata"],
                  "public_regular_body_matches": captures["body"] == BODY,
                  "fixture_body_sha256": hashlib.sha256(captures["body"]).hexdigest(),
                  "representation": emitter.receipt(), "storage": files.receipt(),
                  "public_commands_consumed": 4, "vm_children": 0, "provider_calls": 0,
                  "image_qualified": False, "launch_qualified": False}
        result["newc_public_reader_qualified"] = qualifies(result)
        work.create_file("receipt.json", json.dumps(result, indent=2).encode())
    return result


if __name__ == "__main__":
    if len(sys.argv) != 1:
        raise store.Refused("fixed newc diagnostic required")
    result = probe(); print(json.dumps(result, indent=2))
    raise SystemExit(0 if result["newc_public_reader_qualified"] else 1)
