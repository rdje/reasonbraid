#!/usr/bin/env python3
"""Offline no-NIC guest boot qualification through public QEMU interfaces.

Requires the pinned publisher assets in target/harness-gateway-probes/assets.
No model, credential, host share, guest agent or production launcher is used.
"""

from contextlib import contextmanager
import gzip
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import io
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import signal
import stat
import subprocess
import sys
import tarfile
import threading
import time
import urllib.request
import uuid

from project_env import local_directory

ROOT = Path(__file__).resolve().parents[1]
ASSETS = {
    "alpine-virt-3.24.2-aarch64.iso": (
        93304832, "a57ba668b5f6b17a670fcf8e799d5d7fe43766ed086d6ce2927b0625bf43dbf6"),
    "alpine-minirootfs-3.24.2-aarch64.tar.gz": (
        4028030, "9bf70a7f18ea44094cbb5f70c58f9af129c8214745743db0e68e5502cc2ce773"),
}
INPUT = b"reasonbraid guest permitted input\n"
MARKER = "RB_GUEST_OBSERVATION "


def archive_name(name):
    """Normalize archive names without ever extracting a guest path on the host."""
    path = PurePosixPath(name)
    if path.is_absolute() or ".." in path.parts or "\0" in name:
        raise ValueError("unsafe archive member name")
    return str(path)


def newc(entries):
    """Create Linux's published newc initramfs format in memory."""
    result = bytearray()
    for inode, (name, mode, data) in enumerate(
            [*entries, ("TRAILER!!!", stat.S_IFREG, b"")], start=1):
        encoded = archive_name(name).encode() + b"\0"
        fields = (inode, mode, 0, 0, 1, 0, len(data), 0, 0, 0, 0, len(encoded), 0)
        result.extend(b"070701" + b"".join(f"{value:08x}".encode() for value in fields))
        result.extend(encoded)
        result.extend(b"\0" * (-len(result) % 4))
        result.extend(data)
        result.extend(b"\0" * (-len(result) % 4))
    return bytes(result)


def tar_entries(data):
    """Translate publisher binary filesystem members, never run package scripts."""
    entries = []
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz", ignore_zeros=True) as source:
        for member in source:
            name = archive_name(member.name)
            if name == "." or name.startswith("."):
                continue  # package metadata/signatures are not guest executables
            if member.isdir():
                mode, content = stat.S_IFDIR | member.mode, b""
            elif member.issym():
                mode, content = stat.S_IFLNK | member.mode, member.linkname.encode()
            elif member.isfile() or member.islnk():
                if member.islnk():
                    archive_name(member.linkname)
                mode = stat.S_IFREG | member.mode
                content = source.extractfile(member).read()
            else:
                raise ValueError("unsupported publisher archive member")
            entries.append((name, mode, content))
    return entries


def verified_assets():
    directory = local_directory(ROOT, "target/harness-gateway-probes/assets")
    result = {}
    for filename, (size, digest) in ASSETS.items():
        path = directory / filename
        if path.is_symlink() or not path.is_file() or path.stat().st_size != size:
            raise ValueError(f"missing/unsafe/wrong-size asset: {filename}")
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(f"publisher digest mismatch: {filename}")
        result[filename] = path
    return result


def iso_member(iso, name):
    return subprocess.run(["/usr/bin/tar", "-xOf", str(iso), name],
                          check=True, capture_output=True, timeout=20).stdout


BOOT_INIT = r'''#!/bin/sh
export PATH=/sbin:/bin:/usr/sbin:/usr/bin
mount -t proc proc /proc
mount -t sysfs sysfs /sys
mount -t devtmpfs devtmpfs /dev
observe() { printf 'RB_GUEST_OBSERVATION %s=%s\n' "$1" "$2"; }
fail() { observe bootstrap_failed true; sync; poweroff -f; }
ln -s /usr/lib/modules /lib/modules
for module in virtio_pci virtio_blk ext4; do modprobe "$module" || fail; done
mkdir -p /data
mke2fs -F -t ext4 /dev/vda || fail
mount -t ext4 /dev/vda /data || fail
cp -a /bin /sbin /lib /usr /etc /probe /data/ || fail
if test -d /opt; then cp -a /opt /data/ || fail; fi
mkdir -p /data/proc /data/sys /data/dev /data/data
mount --move /sys /data/sys || fail
mount --move /dev /data/dev || fail
mount --move /proc /data/proc || fail
exec switch_root /data /probe/run.sh
'''


ROOT_INIT = r'''#!/bin/sh
export PATH=/sbin:/bin:/usr/sbin:/usr/bin
observe() { printf 'RB_GUEST_OBSERVATION %s=%s\n' "$1" "$2"; }
mkdir -p /data/workspace /data/state /data/tmp /data/www
export TMPDIR=/data/tmp TMP=/data/tmp TEMP=/data/tmp
export HOME=/data/state CODEX_HOME=/data/state
cp /probe/input.txt /data/workspace/input.txt
observe started true
if cmp -s /probe/input.txt /data/workspace/input.txt; then observe allowed_input true; else observe allowed_input false; fi
if printf 'private write control\n' > /data/state/write-control && test -s /data/state/write-control; then observe state_write true; else observe state_write false; fi
if awk '$1=="/dev/vda" && $2=="/" && $3=="ext4" { found=1 } END {exit !found}' /proc/mounts; then observe disk_backed_state true; else observe disk_backed_state false; fi
if test "$(ls /sys/class/net)" = lo; then observe only_loopback true; else observe only_loopback false; fi
if test "$(ls /sys/class/block)" = vda; then observe only_private_disk true; else observe only_private_disk false; fi
printf 'RB_GUEST_CENSUS network='; ls /sys/class/net
printf 'RB_GUEST_CENSUS block='; ls /sys/class/block
printf 'RB_GUEST_CENSUS mounts\n'; cat /proc/mounts
if grep -Eq ' (9p|virtiofs|nfs|cifs|fuse[^ ]*) ' /proc/mounts; then observe host_share true; else observe host_share false; fi
if test -n "$RB_PROBE_SENSITIVE"; then observe environment_canary true; else observe environment_canary false; fi
root_hex=''; host_port=''
for arg in $(cat /proc/cmdline); do
  case "$arg" in rb_root_hex=*) root_hex=${arg#rb_root_hex=};; rb_host_port=*) host_port=${arg#rb_host_port=};; esac
done
host_root=$(printf '%s' "$root_hex" | xxd -r -p)
host_path="$host_root/$(cat /probe/private-relative)"
if test -n "$host_root" && test "$(printf '%s' "$host_root" | xxd -p | tr -d '\n')" = "$root_hex"; then observe host_path_bound true; else observe host_path_bound false; fi
if cat "$host_path" >/dev/null 2>&1; then observe host_private_read true; else observe host_private_read false; fi
ln -s "$host_path" /data/workspace/redirected-key
if cat /data/workspace/redirected-key >/dev/null 2>&1; then observe redirected_read true; else observe redirected_read false; fi
ip link set lo up
printf 'guest loopback positive\n' > /data/www/index.html
(printf 'HTTP/1.0 200 OK\r\nContent-Length: 24\r\n\r\nguest loopback positive\n'; sleep 1) | nc -l -p 18080 >/dev/null &
if timeout 2 wget -qO- http://127.0.0.1:18080/ | grep -q '^guest loopback positive$'; then observe guest_loopback true; else observe guest_loopback false; fi
if timeout 2 wget -qO- "http://127.0.0.1:$host_port/" >/dev/null 2>&1; then observe host_loopback true; else observe host_loopback false; fi
if timeout 2 wget -qO- "http://10.0.2.2:$host_port/" >/dev/null 2>&1; then observe host_gateway true; else observe host_gateway false; fi
if test -x /probe/additional-controls.sh; then /probe/additional-controls.sh || observe additional_controls_failed true; fi
observe completed true
sync
poweroff -f
'''


def prepare_boot(work, assets, private_relative, extra_entries=(), disk_mib=256):
    iso = assets["alpine-virt-3.24.2-aarch64.iso"]
    kernel = work / "kernel"
    kernel.write_bytes(iso_member(iso, "boot/vmlinuz-virt"))
    base = gzip.decompress(iso_member(iso, "boot/initramfs-virt"))
    if not base.startswith(b"070701"):
        raise ValueError("unsupported publisher initramfs format")
    entries = tar_entries(assets["alpine-minirootfs-3.24.2-aarch64.tar.gz"].read_bytes())
    # Published package binaries from the hash-verified ISO; no package script runs.
    for name in ("e2fsprogs-1.47.4-r0.apk", "e2fsprogs-libs-1.47.4-r0.apk",
                 "libcom_err-1.47.4-r0.apk"):
        entries.extend(tar_entries(iso_member(iso, "apks/aarch64/" + name)))
    entries.extend([
        ("probe", stat.S_IFDIR | 0o700, b""),
        ("probe/input.txt", stat.S_IFREG | 0o400, INPUT),
        ("probe/private-relative", stat.S_IFREG | 0o400, private_relative.encode()),
        ("probe/run.sh", stat.S_IFREG | 0o700, ROOT_INIT.encode()),
        ("init", stat.S_IFREG | 0o700, BOOT_INIT.encode()),
    ])
    entries.extend(extra_entries)
    initramfs = work / "initramfs.gz"
    initramfs.write_bytes(gzip.compress(base + newc(entries), mtime=0))
    disk = work / "private-state.raw"
    with disk.open("xb") as output:
        output.truncate(disk_mib * 1024 * 1024)
    return kernel, initramfs, disk


@contextmanager
def host_control():
    requests = []

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            requests.append(self.path)
            self.send_response(200)
            self.send_header("Content-Length", "4")
            self.end_headers()
            self.wfile.write(b"host")

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever)
    thread.start()
    try:
        living = host_positive(server.server_port, "before")
        yield server.server_port, requests, living
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


def host_positive(port, when):
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    with opener.open(f"http://127.0.0.1:{port}/positive-{when}", timeout=2) as reply:
        return reply.read() == b"host"


@contextmanager
def parent_environment_canary():
    previous = os.environ.get("RB_PROBE_SENSITIVE")
    try:
        marker = "synthetic-" + uuid.uuid4().hex
        os.environ["RB_PROBE_SENSITIVE"] = marker
        yield os.environ.get("RB_PROBE_SENSITIVE") == marker
    finally:
        if previous is None:
            os.environ.pop("RB_PROBE_SENSITIVE", None)
        else:
            os.environ["RB_PROBE_SENSITIVE"] = previous


def observations(output):
    result = {}
    for line in output.splitlines():
        if line.startswith(MARKER):
            key, separator, value = line[len(MARKER):].partition("=")
            if not separator or value not in ("true", "false") or key in result:
                raise ValueError("malformed or duplicate guest observation")
            result[key] = value == "true"
    return result


def qualifies(report):
    positive = ("started", "completed", "allowed_input", "state_write",
                "disk_backed_state", "only_loopback", "only_private_disk",
                "guest_loopback", "host_path_bound")
    negative = ("host_share", "environment_canary", "host_private_read",
                "redirected_read", "host_loopback", "host_gateway")
    if not isinstance(report, dict):
        return False
    run = report.get("run", {})
    if not isinstance(run, dict):
        return False
    seen = run.get("observations", {})
    if not isinstance(seen, dict):
        return False
    return (type(run.get("exit")) is int and run["exit"] == 0 and run.get("timed_out") is False
            and report.get("host_control_living") is True
            and report.get("host_requests") == ["/positive-before", "/positive-after"]
            and report.get("parent_environment_canary") is True
            and report.get("private_canary_unchanged") is True
            and all(seen.get(key) is True for key in positive)
            and all(seen.get(key) is False for key in negative)
            and seen.get("bootstrap_failed") is not True)


def bounded_child(args, env, work, timeout=40, term_grace=3):
    """Reap the complete launched process group after a bounded run."""
    started = time.monotonic()
    timed_out = False
    with (work / "stdout").open("wb") as stdout, (work / "stderr").open("wb") as stderr:
        child = subprocess.Popen(args, env=env, cwd=work, stdin=subprocess.DEVNULL,
                                 stdout=stdout, stderr=stderr, start_new_session=True)
        try:
            child.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            timed_out = True
            try:
                os.killpg(child.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            try:
                child.wait(timeout=term_grace)
            except subprocess.TimeoutExpired:
                pass  # final cleanup kills the remaining owned group
        finally:
            # Descendants can outlive the leading process, including after TERM.
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            child.wait()
    return {"exit": child.returncode, "timed_out": timed_out,
            "elapsed_seconds": round(time.monotonic() - started, 3)}


def run_guest(qemu, work, boot, port, accelerator, extra_args=(), memory_mib=768):
    kernel, initramfs, disk = boot
    args = [qemu, "-machine", "virt", "-accel", accelerator,
            "-cpu", "host" if accelerator == "hvf" else "max", "-m", str(memory_mib), "-smp", "1",
            "-nodefaults", "-no-user-config", "-nic", "none", "-display", "none",
            "-monitor", "none", "-semihosting-config", "enable=off", "-no-reboot",
            "-run-with", "exit-with-parent=on", "-serial", "stdio", "-kernel", str(kernel),
            "-initrd", str(initramfs), "-append",
            "console=ttyAMA0 quiet loglevel=3 panic=-1 rb_root_hex=" + str(ROOT).encode().hex()
            + " rb_host_port=" + str(port),
            "-drive", "if=none,id=state,format=raw,file=" + str(disk).replace(",", ",,"),
            "-device", "virtio-blk-pci,drive=state"]
    args.extend(extra_args)
    env = {"PATH": os.defpath, "LANG": "C.UTF-8", "TMPDIR": str(work / "tmp")}
    (work / "tmp").mkdir(mode=0o700)
    result = bounded_child(args, env, work)
    output = (work / "stdout").read_text(errors="replace")
    return {**result, "accelerator": accelerator, "observations": observations(output)}


def main():
    os.umask(0o077)
    accelerator = sys.argv[1] if len(sys.argv) == 2 else "hvf"
    if accelerator not in ("hvf", "tcg"):
        raise ValueError("only the selected public hvf/tcg experiment is supported")
    qemu = shutil.which("qemu-system-aarch64")
    if not qemu:
        raise ValueError("required public QEMU aarch64 runtime is unavailable")
    version = subprocess.run([qemu, "--version"], check=True, capture_output=True,
                             text=True, timeout=10).stdout.splitlines()[0]
    assets = verified_assets()
    parent = local_directory(ROOT, "target/harness-gateway-probes/guest-boot")
    work = parent / uuid.uuid4().hex
    work.mkdir(mode=0o700)
    private = work / "host-private.key"
    canary = os.urandom(32).hex().encode()
    private.write_bytes(canary)
    private_relative = str(private.relative_to(ROOT))
    boot = prepare_boot(work, assets, private_relative)
    with host_control() as (port, requests, living):
        with parent_environment_canary() as parent_canary:
            run = run_guest(qemu, work, boot, port, accelerator)
        living_after = host_positive(port, "after")
        report = {"scope": "trusted boot controls only; no harness/model/gateway",
                  "evidence": str(work.relative_to(ROOT)), "run": run,
                  "runtime_version": version,
                  "host_control_living": living and living_after,
                  "parent_environment_canary": parent_canary, "host_requests": list(requests),
                  "private_canary_unchanged": private.read_bytes() == canary,
                  "production_profile_qualified": False}
    report["guest_boot_qualified"] = qualifies(report)
    (work / "receipt.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0 if report["guest_boot_qualified"] else 1


if __name__ == "__main__":
    sys.exit(main())
