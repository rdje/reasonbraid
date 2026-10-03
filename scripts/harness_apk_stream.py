"""Strict measured APK v2 selected data; signatures and controls stay inert.

Trusted callers own pinned source identity and outer monitoring. Bodies stream;
all selected entries remain provisional until complete framing/datahash/sections.
No package scripts, host extraction, signature or image/launch qualification.
"""

import hashlib
import re

import harness_gzip_stream as framing
import harness_tar_stream as tar
from harness_private_store import Refused

MAX_METADATA = tar.MAX_METADATA
MAX_EXPANDED = 16 * 1024 * 1024
MAX_ENTRIES = 256
SIGNATURE = ".SIGN.RSA.alpine-devel@lists.alpinelinux.org-616ae350.rsa.pub"
PACKAGES = frozenset(("e2fsprogs", "e2fsprogs-libs", "libcom_err"))
CHECKSUM = "APK-TOOLS.checksum.SHA1"

def pax_rows(data):
    if not isinstance(data, bytes) or len(data) > MAX_METADATA:
        raise Refused("bounded PAX body required")
    rows, offset = {}, 0
    while offset < len(data):
        separator = data.find(b" ", offset, min(len(data), offset + 10))
        if separator < 0 or not data[offset:separator].isdigit():
            raise Refused("APK PAX length refused")
        size = int(data[offset:separator])
        if not separator - offset + 3 <= size <= len(data) - offset:
            raise Refused("APK PAX extent refused")
        record = data[separator + 1:offset + size]
        key, equals, value = record[:-1].partition(b"=")
        if record[-1:] != b"\n" or not equals or not 0 < len(key) <= 128 or len(value) > 1024:
            raise Refused("APK PAX field bound refused")
        try:
            key, value = key.decode("ascii"), value.decode("ascii")
        except UnicodeError as error:
            raise Refused("APK PAX alphabet refused") from error
        if (any(c not in "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_.-" for c in key)
                or any(not 32 <= ord(c) <= 126 for c in value) or key in rows or len(rows) >= 32):
            raise Refused("APK PAX keys/values refused")
        rows[key] = value; offset += size
    return rows


def package_info(data):
    if not isinstance(data, bytes) or len(data) > MAX_METADATA:
        raise Refused("bounded PKGINFO body required")
    try:
        lines = data.decode("ascii").splitlines()
    except UnicodeError as error:
        raise Refused("PKGINFO alphabet refused") from error
    selected = {}
    if len(lines) > 128 or any(len(line) > 1024 for line in lines):
        raise Refused("PKGINFO line bound refused")
    for line in lines:
        if not line or line.startswith("#"):
            continue
        key, separator, value = line.partition(" = ")
        if not separator:
            raise Refused("PKGINFO framing refused")
        if key in ("pkgname", "pkgver", "arch", "datahash"):
            if key in selected or len(value) > 256:
                raise Refused("PKGINFO selected field refused")
            selected[key] = value
    return selected


class _TarReader(tar.Reader):
    """Narrow published POSIX tar/PAX policy for the measured APK inputs."""

    def __init__(self, *args, **kwargs):
        self.expected_sha1 = None
        self.body_sha1 = None
        self.checksum_fields, self.checksums_verified = 0, 0
        self.checksum_fields_by_kind = {"file": 0, "symlink": 0}
        self.checksums_verified_by_kind = {"file": 0, "symlink": 0}
        super().__init__(*args, **kwargs)

    def entry_header(self, header):
        if header[257:265] != b"ustar\00000":
            raise Refused("unmeasured APK header dialect refused")
        return tar.header_entry(header)

    def metadata(self, data):
        fields = pax_rows(data)
        if (set(fields) not in ({"atime", "ctime"}, {"atime", "ctime", CHECKSUM})
                or fields["atime"] != "0" or fields["ctime"] != "0"
                or (CHECKSUM in fields and re.fullmatch(r"[0-9a-f]{40}", fields[CHECKSUM]) is None)):
            raise Refused("unmeasured APK PAX effects refused")
        return fields

    def apply_metadata(self, entry, metadata):
        if metadata is None:
            raise Refused("APK local metadata required for every entry")
        checksum = metadata.get(CHECKSUM)
        if checksum is not None and entry.kind not in ("file", "symlink"):
            raise Refused("APK checksum on unmeasured entry kind refused")
        self.expected_sha1 = checksum
        self.body_sha1 = hashlib.sha1(usedforsecurity=False) if checksum is not None else None
        self.checksum_fields += int(checksum is not None)
        if checksum is not None:
            self.checksum_fields_by_kind[entry.kind] += 1
            if entry.kind == "symlink":
                self.body_sha1.update(entry.target.encode("ascii"))
        return entry

    def observe_body(self, data):
        if self.body_sha1 is not None:
            self.body_sha1.update(data)

    def settle_body(self):
        if self.body_sha1 is not None:
            if self.body_sha1.hexdigest() != self.expected_sha1:
                raise Refused("APK regular body checksum disagreement")
            self.checksums_verified += 1
            self.checksums_verified_by_kind[self.current.kind] += 1
            self.body_sha1 = None


class Reader:
    """Return selected data only; source pin verification remains the caller's job."""

    def __init__(self, source, *, package_name, deadline, cancel):
        if (not isinstance(source, framing.Reader) or type(package_name) is not str or package_name not in PACKAGES
                or source.member_max != 3 or source.maximum != MAX_EXPANDED
                or source.expanded != 0 or source.consumed != 0 or source.complete or source.failed):
            raise Refused("fresh bounded measured APK framing/package required")
        self.framing, self.package_name = source, package_name
        self.tar = _TarReader(source, maximum_archive_bytes=MAX_EXPANDED,
                              maximum_body_bytes=2 * 1024 * 1024,
                              maximum_entries=MAX_ENTRIES, maximum_headers=2 * MAX_ENTRIES,
                              maximum_metadata_bytes=MAX_METADATA, deadline=deadline, cancel=cancel)
        self.stage, self.payload_entries, self.spans = 0, 0, []
        self.info, self.complete, self.failed = None, False, False

    def _small_body(self, entry):
        if entry.kind != "file" or not tar.integer(entry.size, 1, MAX_METADATA):
            raise Refused("bounded regular APK metadata body required")
        body = bytearray()
        while True:
            chunk = self.tar.read_body(tar.CHUNK)
            if not chunk:
                return bytes(body)
            body.extend(chunk)

    def _finish(self):
        stream = self.framing.receipt()
        if (self.stage != 2 or self.payload_entries == 0 or self.tar.receipt()["complete"] is not True
                or stream["complete"] is not True or stream["refused"] is not False
                or len(stream["members"]) != 3 or self.info is None
                or self.info["datahash"] != stream["members"][2]["compressed_sha256"]):
            raise Refused("APK full framing/datahash/selection required")
        start = 0
        for index, member in enumerate(stream["members"]):
            end = start + member["expanded_bytes"]
            spans = [(a, b) for a, b, section in self.spans if section == index]
            if (not spans or spans[0][0] != start or any(not start <= a < b <= end for a, b in spans)
                    or any(left[1] != right[0] for left, right in zip(spans, spans[1:]))
                    or (index < 2 and (len(spans) != 1 or spans[-1][1] != end))
                    or (index == 2 and end - spans[-1][1] < 1024)):
                raise Refused("APK entries or local metadata cross section boundary")
            start = end
        if start != self.tar.count or self.tar.checksum_fields != self.tar.checksums_verified:
            raise Refused("APK complete archive/checksum settlement required")
        self.complete = True

    def next_entry(self):
        try:
            if self.failed:
                raise Refused("APK reader already refused")
            if self.complete:
                return None
            while True:
                entry = self.tar.next_entry()
                if entry is None:
                    self._finish()
                    return None
                start = self.tar.current_start
                end = self.tar.count + entry.size + (-entry.size % 512)
                if self.stage == 0:
                    if entry.name != SIGNATURE or self.tar.expected_sha1 is not None:
                        raise Refused("one inert measured APK signature required first")
                    self._small_body(entry)
                    self.spans.append((start, end, 0))
                    self.stage = 1
                elif self.stage == 1:
                    if entry.name != ".PKGINFO" or self.tar.expected_sha1 is not None:
                        raise Refused("one inert APK package identity required second")
                    info = package_info(self._small_body(entry))
                    if (info.get("pkgname") != self.package_name or info.get("pkgver") != "1.47.4-r0"
                            or info.get("arch") != "aarch64"
                            or re.fullmatch(r"[0-9a-f]{64}", info.get("datahash", "")) is None):
                        raise Refused("APK fixed package identity/datahash refused")
                    self.info = info
                    self.spans.append((start, end, 1))
                    self.stage = 2
                else:
                    if (entry.name.startswith(".") or entry.kind not in ("file", "directory", "symlink")
                            or (entry.kind in ("file", "symlink") and self.tar.expected_sha1 is None)):
                        raise Refused("APK unmeasured payload or missing file checksum refused")
                    self.spans.append((start, end, 2))
                    self.payload_entries += 1
                    return entry
        except Exception as error:
            self.failed = True
            if isinstance(error, Refused):
                raise
            raise Refused("APK source or metadata refused") from error

    def read_body(self, size):
        try:
            if self.failed or self.stage != 2 or self.payload_entries == 0:
                raise Refused("active selected APK body required")
            return self.tar.read_body(size)
        except Exception as error:
            self.failed = True
            if isinstance(error, Refused):
                raise
            raise Refused("APK body source refused") from error

    def receipt(self):
        return {"scope": "bounded-apk-v2-selected-data", "package_name": self.package_name,
                "payload_entries": self.payload_entries, "package_info": dict(self.info) if self.info is not None else None,
                "atime_ctime_policy": "measured-zero-not-represented",
                "regular_body_sha1_fields": self.tar.checksum_fields_by_kind["file"],
                "regular_body_sha1_verified": self.tar.checksums_verified_by_kind["file"],
                "symlink_target_sha1_fields": self.tar.checksum_fields_by_kind["symlink"],
                "symlink_target_sha1_verified": self.tar.checksums_verified_by_kind["symlink"],
                "tar": self.tar.receipt(), "gzip": self.framing.receipt(),
                "complete": self.complete and not self.failed, "refused": self.failed, "signature_verified": False,
                "source_identity_qualified": False, "image_qualified": False, "launch_qualified": False}
