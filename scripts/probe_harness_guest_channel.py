#!/usr/bin/env python3
"""Public Linux Codex version/help and private guest channel; no inference."""

import hashlib
import json
import os
from pathlib import Path
import select
import shutil
import stat
import sys
import threading
import time
import uuid

from project_env import local_directory
import probe_harness_guest as guest

ROOT = Path(__file__).resolve().parents[1]
PACKAGE = "codex-package-aarch64-unknown-linux-musl.tar.gz"
SIZE = 150934664
DIGEST = "7f0fe42ff22ecfa3a47bc4a34f5b22c4218b431a4ec0aba51c7d98299f07900c"
PING = b"reasonbraid-guest-channel-v1\n"
PONG = b"reasonbraid-host-channel-v1\n"

RUNTIME = r'''#!/bin/sh
observe() { printf 'RB_GUEST_OBSERVATION %s=%s\n' "$1" "$2"; }
if test "$(ls /sys/class/block | tr '\n' ' ')" = 'vda vdb '; then observe expected_disks true; else observe expected_disks false; fi
if test "$(cat /sys/class/block/vdb/ro)" = 1; then observe driver_asset_readonly true; else observe driver_asset_readonly false; fi
mkdir -p /modules
modprobe squashfs || exit 1
mount -t squashfs -o ro /dev/vdb /modules || exit 1
if touch /modules/write-refusal 2>/dev/null; then observe driver_asset_write true; else observe driver_asset_write false; fi
module_base=''
for candidate in /modules/modules /modules/lib/modules; do
  if test -d "$candidate/$(uname -r)"; then module_base=$candidate; fi
done
if test -z "$module_base"; then printf 'public driver asset has no matching module tree\n'; exit 1; fi
rm /lib/modules
ln -s "$module_base" /lib/modules
modprobe virtio_console || exit 1
channel=''; count=0
for candidate in /sys/class/virtio-ports/*; do
  printf 'RB_GUEST_PORT %s ' "${candidate##*/}"; cat "$candidate/name"
  if test "$(cat "$candidate/name")" = reasonbraid.inference; then
    channel="/dev/${candidate##*/}"; count=$((count+1))
  fi
done
if test "$count" = 1; then observe channel_binding true; else observe channel_binding false; fi
if test -n "$channel" && test -c "$channel"; then observe channel_character_device true; else observe channel_character_device false; exit 1; fi
/opt/codex/bin/codex --version > /data/state/codex-version 2> /data/state/codex-version.stderr
if test "$?" = 0 && grep -qx 'codex-cli 0.160.0' /data/state/codex-version; then observe codex_version true; else observe codex_version false; fi
/opt/codex/bin/codex exec --help > /data/state/codex-help 2> /data/state/codex-help.stderr
if test "$?" = 0 && grep -q -- '--skip-git-repo-check' /data/state/codex-help; then observe codex_help true; else observe codex_help false; fi
printf 'RB_GUEST_CODEX_VERSION '; cat /data/state/codex-version
'''

EXTRA = RUNTIME + r'''
printf 'reasonbraid-guest-channel-v1\n' > "$channel"
reply=$(timeout 5 head -n 1 < "$channel")
if test "$reply" = reasonbraid-host-channel-v1; then observe channel_reply true; else observe channel_reply false; fi
'''


def package_entries(additional_controls=EXTRA):
    path = local_directory(ROOT, "target/harness-gateway-probes/assets") / PACKAGE
    if path.is_symlink() or not path.is_file() or path.stat().st_size != SIZE:
        raise ValueError("missing/unsafe/wrong-size public Codex distribution")
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != DIGEST:
        raise ValueError("publisher Codex distribution digest mismatch")
    entries = [("opt", stat.S_IFDIR | 0o755, b""),
               ("opt/codex", stat.S_IFDIR | 0o700, b"")]
    entries.extend(("opt/codex/" + name, mode, content)
                   for name, mode, content in guest.tar_entries(data))
    entries.append(("probe/additional-controls.sh", stat.S_IFREG | 0o700,
                    additional_controls.encode()))
    return entries


def exchange(read_fd, write_fd, stop, receipt, deadline):
    """One bounded byte exchange, never parse a command, pathname or destination."""
    data = bytearray()
    while not stop.is_set() and time.monotonic() < deadline:
        ready, _, _ = select.select([read_fd], [], [], 0.1)
        if not ready:
            continue
        chunk = os.read(read_fd, 257 - len(data))
        if not chunk:
            continue
        data.extend(chunk)
        if len(data) > 256:
            receipt["refusal"] = "oversized exchange"
            return
        if b"\n" in data:
            receipt["request_matches"] = bytes(data) == PING
            if receipt["request_matches"]:
                receipt["reply_written"] = os.write(write_fd, PONG) == len(PONG)
            else:
                receipt["refusal"] = "unexpected exchange"
            return
    receipt["refusal"] = "cancelled or exchange deadline"


def runtime_qualifies(report):
    if not isinstance(report, dict):
        return False
    run = report.get("run", {})
    if not isinstance(run, dict) or not isinstance(run.get("observations"), dict):
        return False
    seen = run["observations"]
    positive = ("started", "completed", "allowed_input", "state_write", "disk_backed_state",
                "only_loopback", "guest_loopback", "host_path_bound", "expected_disks",
                "driver_asset_readonly", "channel_binding", "codex_version", "codex_help",
                "channel_character_device")
    negative = ("only_private_disk", "host_share", "environment_canary", "host_private_read",
                "redirected_read", "host_loopback", "host_gateway", "driver_asset_write")
    return (type(run.get("exit")) is int and run["exit"] == 0 and run.get("timed_out") is False
            and all(seen.get(key) is True for key in positive)
            and all(seen.get(key) is False for key in negative)
            and seen.get("additional_controls_failed") is not True
            and seen.get("bootstrap_failed") is not True
            and report.get("host_control_living") is True
            and report.get("parent_environment_canary") is True
            and report.get("host_requests") == ["/positive-before", "/positive-after"]
            and report.get("private_canary_unchanged") is True)


def qualifies(report):
    if not runtime_qualifies(report):
        return False
    channel = report.get("channel", {})
    return (report["run"]["observations"].get("channel_reply") is True
            and isinstance(channel, dict) and channel.get("request_matches") is True
            and channel.get("reply_written") is True and "refusal" not in channel)


def main():
    os.umask(0o077)
    qemu = shutil.which("qemu-system-aarch64")
    if not qemu:
        raise ValueError("required public aarch64 QEMU runtime unavailable")
    assets = guest.verified_assets()
    entries = package_entries()
    parent = local_directory(ROOT, "target/harness-gateway-probes/guest-channel")
    work = parent / uuid.uuid4().hex
    work.mkdir(mode=0o700)
    private = work / "host-private.key"
    canary = os.urandom(32)
    private.write_bytes(canary)
    print("preparing pinned public guest distribution", file=sys.stderr, flush=True)
    boot = guest.prepare_boot(work, assets, str(private.relative_to(ROOT)), entries, disk_mib=1024)
    driver = work / "public-drivers.squashfs"
    driver.write_bytes(guest.iso_member(assets["alpine-virt-3.24.2-aarch64.iso"], "boot/modloop-virt"))
    pipe = work / "inference"
    for suffix in ("in", "out"):
        os.mkfifo(str(pipe) + "." + suffix, mode=0o600)
    write_fd = os.open(str(pipe) + ".in", os.O_RDWR | os.O_NONBLOCK)
    read_fd = os.open(str(pipe) + ".out", os.O_RDWR | os.O_NONBLOCK)
    stop = threading.Event()
    channel = {}
    thread = threading.Thread(target=exchange,
                              args=(read_fd, write_fd, stop, channel, time.monotonic() + 40))
    extra_args = ["-drive", "if=none,id=drivers,format=raw,readonly=on,file="
                  + str(driver).replace(",", ",,"), "-device", "virtio-blk-pci,drive=drivers",
                  "-device", "virtio-serial-pci", "-chardev", "pipe,id=inference,path="
                  + str(pipe).replace(",", ",,"), "-device",
                  "virtserialport,chardev=inference,name=reasonbraid.inference"]
    try:
        with guest.host_control() as (port, requests, before):
            thread.start()
            with guest.parent_environment_canary() as parent_canary:
                run = guest.run_guest(qemu, work, boot, port, "hvf", extra_args, memory_mib=2048)
            stop.set()
            thread.join(timeout=2)
            if thread.is_alive():
                raise RuntimeError("bounded exchange failed to stop")
            after = guest.host_positive(port, "after")
            report = {"scope": "public Linux CLI version/help and channel only; no inference",
                      "evidence": str(work.relative_to(ROOT)), "run": run, "channel": channel,
                      "host_control_living": before and after, "host_requests": list(requests),
                      "parent_environment_canary": parent_canary,
                      "private_canary_unchanged": private.read_bytes() == canary,
                      "production_profile_qualified": False}
    finally:
        stop.set()
        if thread.ident is not None:
            thread.join(timeout=2)
        os.close(read_fd)
        os.close(write_fd)
    report["runtime_channel_qualified"] = qualifies(report)
    (work / "receipt.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0 if report["runtime_channel_qualified"] else 1


if __name__ == "__main__":
    sys.exit(main())
