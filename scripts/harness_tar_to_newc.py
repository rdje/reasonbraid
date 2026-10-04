"""Two-pass pinned tar conversion and independent private newc readback.

Trusted serial callers own the held asset/directory lifetimes and outer monitored
worker. Bodies never accumulate; metadata/digests are finite. Complete conversion
is not kernel extraction, image readiness, a hard resource cap or VM admission.
"""

from contextlib import contextmanager
from dataclasses import asdict, dataclass
import hashlib
import json
import math
import os
import time

import harness_apk_stream as apk
import harness_gzip_stream as gzip_stream
import harness_newc_stream as newc
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_profile import PinnedAsset, metadata_stamp
import harness_tar_stream as tar

CHUNK = 65536
EMPTY_HASH = hashlib.sha256(b"").hexdigest()


def guard(deadline, cancel):
    if (type(deadline) not in (int, float) or not math.isfinite(deadline)
            or not callable(cancel) or cancel() or time.monotonic() >= deadline):
        raise store.Refused("conversion cancelled, expired or invalid")


def row_bytes(entry, digest):
    row = asdict(entry)
    row["body_sha256"] = digest
    return (json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n").encode("ascii")


class PinnedSource:
    def __init__(self, asset, deadline, cancel):
        guard(deadline, cancel)
        asset.check()
        os.lseek(asset.fd, 0, os.SEEK_SET)
        self.asset, self.deadline, self.cancel = asset, deadline, cancel
        self.count, self.hasher = 0, hashlib.sha256()

    def read(self, size):
        guard(self.deadline, self.cancel)
        if not tar.integer(size, 0, CHUNK) or self.count + size > self.asset.size:
            raise store.Refused("bounded pinned source read required")
        data = os.read(self.asset.fd, size)
        self.count += len(data)
        self.hasher.update(data)
        guard(self.deadline, self.cancel)
        return data

    def verify(self):
        guard(self.deadline, self.cancel)
        self.asset.check()
        if self.count != self.asset.size or self.hasher.hexdigest() != self.asset.digest:
            raise store.Refused("consumed source pin disagreement")


@contextmanager
def read_pass(asset, deadline, cancel, *, apk_package=None):
    source = PinnedSource(asset, deadline, cancel)
    if apk_package is None:
        framing = gzip_stream.Reader(source, compressed_bytes=asset.size,
                                     maximum_expanded_bytes=tar.MAX_ARCHIVE, deadline=deadline, cancel=cancel)
        reader = tar.Reader(framing, maximum_archive_bytes=tar.MAX_ARCHIVE, maximum_body_bytes=tar.MAX_BODY,
                            maximum_entries=tar.MAX_ENTRIES, maximum_headers=tar.MAX_HEADERS,
                            maximum_metadata_bytes=tar.MAX_METADATA, deadline=deadline, cancel=cancel)
    else:
        framing = gzip_stream.Reader(source, compressed_bytes=asset.size, maximum_expanded_bytes=apk.MAX_EXPANDED,
                                     maximum_members=3, deadline=deadline, cancel=cancel)
        reader = apk.Reader(framing, package_name=apk_package, deadline=deadline, cancel=cancel)
    yield reader, framing
    if reader.receipt()["complete"] is not True or framing.receipt()["complete"] is not True:
        raise store.Refused("source framing not complete")
    source.verify()


def source_receipt(reader, framing):
    if isinstance(reader, apk.Reader):
        return {"apk": reader.receipt(), "tar": reader.tar.receipt(), "gzip": framing.receipt()}
    return {"tar": reader.receipt(), "gzip": framing.receipt()}


@dataclass(frozen=True)
class Snapshot:
    entries: tuple
    body_digests: tuple
    dataset_digest: str
    file_body_bytes: int
    source_pass: dict


def scan(asset, *, deadline, cancel, apk_package=None):
    if (not isinstance(asset, PinnedAsset) or type(deadline) not in (int, float)
            or not math.isfinite(deadline) or not 0 < deadline - time.monotonic() <= 60
            or (apk_package is not None and (type(apk_package) is not str or apk_package not in apk.PACKAGES))):
        raise store.Refused("held pinned finite scan required")
    guard(deadline, cancel)
    entries, digests, dataset, total = [], [], hashlib.sha256(), 0
    with read_pass(asset, deadline, cancel, apk_package=apk_package) as (reader, framing):
        while True:
            entry = reader.next_entry()
            if entry is None:
                break
            body, count = hashlib.sha256(), 0
            while True:
                chunk = reader.read_body(CHUNK)
                if not chunk:
                    break
                body.update(chunk); count += len(chunk)
            if count != entry.size:
                raise store.Refused("scanned body extent disagreement")
            entries.append(entry); digests.append(body.hexdigest()); total += count
            dataset.update(row_bytes(entry, body.hexdigest()))
        receipt = source_receipt(reader, framing)
    return Snapshot(tuple(entries), tuple(digests), dataset.hexdigest(), total, receipt)


def inspect(directory, name, snapshot, *, expected_bytes, deadline, cancel):
    """Published 110-byte fields, independently decoded; no encoder record use.

    Hash every regular body through a held private FD and compare original source
    metadata/digests, using explicitly floored newc time. Check exact EOF, all
    padding, literal links, inode groups and descriptor stamps. No read-all.
    """
    if (not isinstance(directory, store.Directory) or not directory.private
            or not isinstance(snapshot, Snapshot) or type(snapshot.entries) is not tuple
            or type(snapshot.body_digests) is not tuple or len(snapshot.entries) > tar.MAX_ENTRIES
            or len(snapshot.body_digests) != len(snapshot.entries)
            or any(not isinstance(entry, tar.Entry) for entry in snapshot.entries)
            or not tar.integer(expected_bytes, 124, newc.MAX_OUTPUT)
            or type(deadline) not in (int, float) or not math.isfinite(deadline)
            or not 0 < deadline - time.monotonic() <= 60):
        raise store.Refused("bounded private newc inspection required")
    store.component(name); guard(deadline, cancel); directory.check()
    fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC, dir_fd=directory.fd)
    offset, archive_hash, dataset_hash, max_read = 0, hashlib.sha256(), hashlib.sha256(), 0
    try:
        before = store.validate(fd, directory.device, directory=False, private=True)
        if before.st_size != expected_bytes:
            raise store.Refused("newc inspection extent refused")

        def exact(size):
            nonlocal offset, max_read
            if not tar.integer(size, 0, CHUNK) or offset + size > expected_bytes:
                raise store.Refused("newc inspection read bound refused")
            result = bytearray()
            while len(result) < size:
                guard(deadline, cancel)
                request = size - len(result)
                max_read = max(max_read, request)
                data = os.read(fd, request)
                offset += len(data); archive_hash.update(data); result.extend(data)
                guard(deadline, cancel)
                if not data:
                    raise store.Refused("newc inspection truncated")
            return bytes(result)

        def padding():
            if any(exact(-offset % 4)):
                raise store.Refused("newc nonzero alignment padding refused")

        # Known link counts derive from the source graph, independent of Plan.
        links = {entry.name: 1 for entry in snapshot.entries if entry.kind == "file"}
        for entry in snapshot.entries:
            if entry.kind == "hardlink":
                links[entry.target] += 1
        inodes, inode_names, rounded = {}, {}, 0
        for index in range(len(snapshot.entries) + 1):
            header = exact(110)
            if header[:6] != b"070701" or any(c not in b"0123456789abcdef" for c in header[6:]):
                raise store.Refused("newc fixed header refused")
            values = [int(header[6 + 8*i:14 + 8*i], 16) for i in range(13)]
            inode, mode, uid, gid, nlink, seconds, size, major, minor, rmajor, rminor, namesize, checksum = values
            if not 1 <= namesize <= 1025 or any((major, minor, rmajor, rminor, checksum)):
                raise store.Refused("newc name/device/checksum fields refused")
            raw_name = exact(namesize)
            if raw_name[-1:] != b"\0" or b"\0" in raw_name[:-1]:
                raise store.Refused("newc name terminator refused")
            try:
                current_name = raw_name[:-1].decode("ascii")
            except UnicodeError as error:
                raise store.Refused("newc name alphabet refused") from error
            padding()
            if index == len(snapshot.entries):
                if (current_name != "TRAILER!!!" or size or mode or uid or gid or seconds
                        or nlink != 1 or inode != len(snapshot.entries) + 1):
                    raise store.Refused("newc trailer disagreement")
                break
            entry = snapshot.entries[index]
            kind_bits = {"file": 0o100000, "hardlink": 0o100000, "directory": 0o040000, "symlink": 0o120000}
            expected_links = (2 if entry.kind == "directory" else links[entry.target] if entry.kind == "hardlink"
                              else links[entry.name] if entry.kind == "file" else 1)
            if (current_name != entry.name or mode != (kind_bits[entry.kind] | entry.mode)
                    or (uid, gid, nlink, seconds) != (entry.uid, entry.gid, expected_links, entry.mtime_ns // 1000000000)):
                raise store.Refused("newc metadata disagreement")
            expected_size = entry.size if entry.kind == "file" else len(entry.target.encode("ascii")) if entry.kind == "symlink" else 0
            if size != expected_size:
                raise store.Refused("newc body extent disagreement")
            if entry.kind == "hardlink":
                if inode != inodes[entry.target] or inode_names[inode] != entry.target:
                    raise store.Refused("newc hardlink group disagreement")
            else:
                if inode != index + 1 or inode in inode_names:
                    raise store.Refused("newc inode identity disagreement")
                inodes[entry.name], inode_names[inode] = inode, entry.name
            body_hash, remaining = hashlib.sha256(), size
            if entry.kind == "symlink":
                if exact(size) != entry.target.encode("ascii"):
                    raise store.Refused("newc literal symlink disagreement")
                remaining = 0
            while remaining:
                chunk = exact(min(CHUNK, remaining))
                body_hash.update(chunk); remaining -= len(chunk)
            digest = body_hash.hexdigest()
            if digest != snapshot.body_digests[index]:
                raise store.Refused("newc regular body digest disagreement")
            padding()
            rounded += int(bool(entry.mtime_ns % 1000000000))
            represented = tar.Entry(entry.name, entry.kind, entry.mode, entry.uid, entry.gid,
                                    entry.size, seconds * 1000000000, entry.target)
            dataset_hash.update(row_bytes(represented, digest))
        guard(deadline, cancel)
        if offset != expected_bytes or os.read(fd, 1):
            raise store.Refused("newc trailing extent refused")
        directory.check()
        after = store.validate(fd, directory.device, directory=False, private=True)
        if metadata_stamp(before) != metadata_stamp(after):
            raise store.Refused("newc changed during inspection")
        return {"scope": "independent-private-newc-field-readback", "complete": True,
                "entries": len(snapshot.entries), "encoded_bytes": offset,
                "sha256": archive_hash.hexdigest(), "represented_dataset_sha256": dataset_hash.hexdigest(),
                "fractional_timestamps_floored": rounded, "maximum_read_bytes": max_read,
                "file_body_bytes": snapshot.file_body_bytes, "image_qualified": False, "launch_qualified": False}
    finally:
        os.close(fd)


def convert(asset, files, name, *, maximum_output_bytes, timestamp_precision, deadline, cancel, apk_package=None,
            entry_prefix=None, expected_dataset_digest=None):
    if (not isinstance(asset, PinnedAsset) or not isinstance(files, PreparedFiles)
            or not tar.integer(maximum_output_bytes, 124, newc.MAX_OUTPUT)
            or timestamp_precision not in ("exact-seconds", "seconds-floor")
            or type(deadline) not in (int, float) or not math.isfinite(deadline)
            or not 0 < deadline - time.monotonic() <= 60 or not callable(cancel)
            or (apk_package is not None and (type(apk_package) is not str or apk_package not in apk.PACKAGES))
            or (entry_prefix is not None and (type(entry_prefix) is not str or entry_prefix != "opt/codex"))
            or (entry_prefix is not None and expected_dataset_digest is None)
            or (expected_dataset_digest is not None and
                (type(expected_dataset_digest) is not str or len(expected_dataset_digest) != 64
                 or any(c not in "0123456789abcdef" for c in expected_dataset_digest)))):
        raise store.Refused("held pinned bounded conversion required")
    store.component(name); guard(deadline, cancel)
    original = scan(asset, deadline=deadline, cancel=cancel, apk_package=apk_package)
    if expected_dataset_digest is not None and original.dataset_digest != expected_dataset_digest:
        raise store.Refused("scanned source metadata differs from required dataset pin")
    snapshot = original
    if entry_prefix is not None:
        transformed, dataset = [], hashlib.sha256()
        for entry, body_digest in zip(original.entries, original.body_digests):
            destination = entry_prefix if entry.name == "." else entry_prefix + "/" + entry.name
            target = entry_prefix + "/" + entry.target if entry.kind == "hardlink" else entry.target
            moved = tar.Entry(destination, entry.kind, entry.mode, entry.uid, entry.gid,
                              entry.size, entry.mtime_ns, target)
            transformed.append(moved)
            dataset.update(row_bytes(moved, body_digest))
        snapshot = Snapshot(tuple(transformed), original.body_digests, dataset.hexdigest(),
                            original.file_body_bytes, original.source_pass)
    plan = newc.Plan(snapshot.entries, maximum_entries=tar.MAX_ENTRIES,
                     maximum_output_bytes=maximum_output_bytes, timestamp_precision=timestamp_precision)
    # Source EOF and all metadata/extent/time choices are settled before creation.
    guard(deadline, cancel); asset.check()
    with files.file(name, maximum=plan.encoded_bytes) as output:
        emitter = newc.Emitter(plan, output, deadline=deadline, cancel=cancel)
        with read_pass(asset, deadline, cancel, apk_package=apk_package) as (reader, framing):
            for source_entry, entry, expected_hash in zip(original.entries, snapshot.entries, snapshot.body_digests):
                if reader.next_entry() != source_entry or emitter.next_entry() != entry:
                    raise store.Refused("second-pass metadata/order disagreement")
                digest, count = hashlib.sha256(), 0
                while True:
                    chunk = reader.read_body(CHUNK)
                    if not chunk:
                        break
                    digest.update(chunk); count += len(chunk)
                    emitter.write_body(chunk)
                if count != entry.size or digest.hexdigest() != expected_hash:
                    raise store.Refused("second-pass body disagreement")
            if reader.next_entry() is not None:
                raise store.Refused("second-pass extra entry refused")
            second = source_receipt(reader, framing)
        # The trailer is withheld until full second-pass framing/pin verification.
        emitter.finish()
    readback = inspect(files.directory, name, snapshot, expected_bytes=plan.encoded_bytes,
                       deadline=deadline, cancel=cancel)
    asset.check(); guard(deadline, cancel)
    result = {"scope": "two-pass-pinned-tar-to-private-newc", "complete": True,
            "source_bytes": asset.size, "source_sha256": asset.digest, "source_identity_qualified": True,
            "source_dataset_sha256": original.dataset_digest, "entries": len(snapshot.entries),
            "file_body_bytes": snapshot.file_body_bytes, "first_pass": snapshot.source_pass, "second_pass": second,
            "representation": emitter.receipt(), "readback": readback, "storage": files.receipt(),
            "image_qualified": False, "launch_qualified": False}
    if apk_package is not None:
        result.update(scope="two-pass-pinned-apk-to-private-newc", apk_package=apk_package, signature_verified=False)
    if entry_prefix is not None:
        result.update(entry_prefix=entry_prefix, transformed_dataset_sha256=snapshot.dataset_digest,
                      source_names_preserved=False, literal_symlinks_preserved=True)
    return result
