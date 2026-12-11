#!/usr/bin/env python3
"""Verify mailbox ownership fingerprints across a real APFS fixture remount."""

import argparse
from contextlib import contextmanager
from dataclasses import dataclass
import os
from pathlib import Path
import plistlib
import shutil
import stat
import subprocess
import sys
from tempfile import mkdtemp

from probe_codex_mailbox_wake import ROOT, local_directory, require
from harness_private_store import Directory
from mailbox_host_ownership import ownership_fingerprints, store_owners, volume_identity, worktree_fingerprints


@dataclass(frozen=True)
class Scope:
    device: int
    volume: str
    owner: dict[str, str]
    legacy_owner: dict[str, str]
    worktree_id: str
    store_id: str


def disk_image(*arguments):
    result = subprocess.run(["/usr/bin/hdiutil", *arguments], stdin=subprocess.DEVNULL,
                            capture_output=True, timeout=30)
    require(result.returncode == 0, result.stderr.decode(errors="replace").strip())
    return result.stdout


def image_entities(image):
    images = plistlib.loads(disk_image("info", "-plist"))["images"]
    matches = [row for row in images if row.get("image-path") == str(image)]
    require(len(matches) <= 1, "A disposable image had competing attachments")
    return matches[0]["system-entities"] if matches else []


@contextmanager
def mounted_image(image):
    require(not image_entities(image), "The exact disposable image is already attached")
    try:
        yield attach_image(image)
    finally:
        detach_image(image)


def attach_image(image):
    disk_image("attach", "-nobrowse", "-noautoopen", "-owners", "off", "-plist", str(image))
    volumes = [Path(row["mount-point"]) for row in image_entities(image) if row.get("mount-point")]
    require(len(volumes) == 1 and volumes[0].stat().st_dev != image.stat().st_dev,
            "The image did not expose one isolated mounted filesystem")
    return volumes[0]


def detach_image(image):
    entities = image_entities(image)
    if entities:
        disks = [row["dev-entry"] for row in entities if row.get("content-hint") == "GUID_partition_scheme"]
        require(len(disks) == 1, "The exact disposable image has no verified backing device")
        disk_image("detach", disks[0])
    require(not image_entities(image), "The disposable image still has an attached device")


def create_worktree(worktree):
    worktree.mkdir(mode=0o700)
    (worktree / "saved").mkdir(mode=0o700)


def scope(worktree):
    descriptor = os.open(worktree, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
    device = os.fstat(descriptor).st_dev
    with Directory(descriptor, device, "", private=True) as root:
        anchored = worktree, root
        volume = volume_identity(anchored)
        owner, legacy = store_owners(anchored, "saved", volume)
        worktree_id, _ = worktree_fingerprints(anchored, volume)
        with root.walk("saved", private=True) as saved:
            identity = saved.check()
            store_id, _ = ownership_fingerprints(volume, (identity.st_dev, identity.st_ino))
        return Scope(device, volume, owner, legacy, worktree_id, store_id)


def probe_fingerprints(primary, secondary):
    with mounted_image(primary) as mount:
        for name in ("enrolled", "competing"):
            create_worktree(mount / name)
        before = scope(mount / "enrolled")
        contender = scope(mount / "competing")
        require(contender.owner["scope"] != before.owner["scope"], "A distinct worktree matched the retained owner")

    with mounted_image(secondary) as other_mount:
        create_worktree(other_mount / "enrolled")
        other_volume = scope(other_mount / "enrolled")
        require(other_volume.volume != before.volume and other_volume.owner["scope"] != before.owner["scope"],
                "A distinct mounted volume matched the retained owner")
        with mounted_image(primary) as remounted:
            after = scope(remounted / "enrolled")
            competing = scope(remounted / "competing")
            require(after.device != before.device and after.legacy_owner != before.legacy_owner,
                    "The native APFS remount did not change the device number")
            require(after.volume == before.volume and after.owner == before.owner
                    and after.worktree_id == before.worktree_id and after.store_id == before.store_id,
                    "The exact worktree, owner or saved store changed identity across the remount")
            require(competing.owner == contender.owner and competing.owner["scope"] != after.owner["scope"],
                    "After remount the competing worktree could match the enrolled owner")

    print("APFS reattached under a different device number. Exact owner, destination and saved-store fingerprints survived.")


def remount_fixture(primary, secondary):
    before = ROOT.stat().st_dev
    require(any(row.get("mount-point") == str(ROOT.parent) for row in image_entities(primary)),
            "The linked checkout is outside the exact disposable image")
    detach_image(primary)
    with mounted_image(secondary):
        remounted = attach_image(primary)
        require(remounted == ROOT.parent and ROOT.stat().st_dev != before,
                "The linked fixture did not return to its original path on a different device")


def probe_listener(primary, secondary):
    rb = ROOT / "target/debug/rb"
    require(rb.is_file() and os.access(rb, os.X_OK), "Build the checkout rb before running the native listener probe")
    with mounted_image(primary) as mount:
        checkout = mount / "fixture-checkout"
        checkout.mkdir(mode=0o700)
        sources = subprocess.check_output(["git", "ls-files", "-z", "--", ".gitignore", "deploy", "scripts"],
                                          cwd=ROOT, timeout=10).split(b"\0")
        for encoded in filter(None, sources):
            relative = Path(os.fsdecode(encoded))
            source = ROOT / relative
            if stat.S_ISREG(source.lstat().st_mode):
                destination = checkout / relative
                destination.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source, destination)
        executable = checkout / "target/debug/rb"
        executable.parent.mkdir(parents=True, mode=0o700)
        shutil.copyfile(rb, executable)
        executable.chmod(0o700)

        env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        env.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
        subprocess.run(["git", "init", "--quiet", "--template="], cwd=checkout, env=env, check=True, timeout=8)
        env["PYTHONPATH"] = os.pathsep.join(str(checkout / name) for name in ("deploy", "scripts"))
        worker = """
import sys
from pathlib import Path
from probe_mailbox_host_supervisor import ROOT, probe_linked_ownership
from probe_mailbox_ownership_remount import remount_fixture

primary, secondary = map(Path, sys.argv[1:])
work = ROOT / 'target/remount-case'
work.mkdir(mode=0o700)
probe_linked_ownership(ROOT / 'target/debug/rb', work, remount=lambda: remount_fixture(primary, secondary))
"""
        subprocess.run([sys.executable, "-B", "-c", worker, str(primary), str(secondary)], cwd=ROOT, env=env,
                       check=True, timeout=150)


def probe(work, linked_listener):
    primary = work / "mailbox-owner.dmg"
    secondary = work / "competing-volume.dmg"
    for image in (primary, secondary):
        disk_image("create", "-size", "160m", "-fs", "APFS", "-volname", f"{image.stem}-{work.name[-8:]}", str(image))
    (probe_listener if linked_listener else probe_fingerprints)(primary, secondary)
    for image in (primary, secondary):
        require(not image_entities(image), "The probe left an attached fixture image")
        image.unlink()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--linked-listener", action="store_true", help="verify the rebuilt CLI and a temporary native login job")
    options = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("The APFS remount probe requires macOS.")
    os.umask(0o077)
    fixture = Path(mkdtemp(prefix="mailbox-ownership-remount.", dir=local_directory(ROOT, "target")))
    print(f"Probe diagnostics: {fixture.relative_to(ROOT)}", flush=True)
    probe(fixture, options.linked_listener)
