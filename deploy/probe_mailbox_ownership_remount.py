#!/usr/bin/env python3
"""Verify mailbox ownership fingerprints across a real APFS fixture remount."""

from contextlib import contextmanager
from dataclasses import dataclass
import os
from pathlib import Path
import plistlib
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
        disk_image("attach", "-nobrowse", "-noautoopen", "-owners", "off", "-plist", str(image))
        volumes = [Path(row["mount-point"]) for row in image_entities(image) if row.get("mount-point")]
        require(len(volumes) == 1 and volumes[0].stat().st_dev != image.stat().st_dev,
                "The image did not expose one isolated mounted filesystem")
        yield volumes[0]
    finally:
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


def probe(work):
    primary = work / "mailbox-owner.dmg"
    secondary = work / "competing-volume.dmg"
    for image in (primary, secondary):
        disk_image("create", "-size", "160m", "-fs", "APFS", "-volname", f"{image.stem}-{work.name[-8:]}", str(image))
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

    for image in (primary, secondary):
        require(not image_entities(image), "The probe left an attached fixture image")
        image.unlink()
    print("APFS reattached under a different device number. Exact owner, destination and saved-store fingerprints survived.")


if __name__ == "__main__":
    if sys.platform != "darwin":
        raise SystemExit("The APFS remount probe requires macOS.")
    os.umask(0o077)
    fixture = Path(mkdtemp(prefix="mailbox-ownership-remount.", dir=local_directory(ROOT, "target")))
    print(f"Probe diagnostics: {fixture.relative_to(ROOT)}", flush=True)
    probe(fixture)
