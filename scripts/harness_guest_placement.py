"""Fixed-profile guest metadata placement; never source or launch authority."""

from collections import Counter
from dataclasses import fields
import hashlib
import json
from types import MappingProxyType

from harness_guest_paths import archive_name, link_target
from harness_guest_assets import PROFILE_ID
import harness_newc_stream as newc
import harness_private_store as store
from harness_tar_stream import Entry
from harness_tar_to_newc import row_bytes


def digest(value):
    return type(value) is str and len(value) == 64 and all(c in "0123456789abcdef" for c in value)


EMPTY = hashlib.sha256(b"").hexdigest()
ROW_MAX = 4096
ENTRY_FIELDS = tuple(f.name for f in fields(Entry))
LAYERS = ("base", "root", "e2fsprogs.apk", "e2fsprogs-libs.apk", "libcom_err.apk", "codex")


def tar_rows(data, expected_sha):
    if (not isinstance(data, bytes) or not 0 < len(data) <= store.MAX_BYTES or not data.endswith(b"\n")
            or hashlib.sha256(data).hexdigest() != expected_sha): raise store.Refused("complete qualified layer dataset required")
    lines = data.splitlines()
    if not 1 <= len(lines) <= 8192 or any(len(line) > ROW_MAX for line in lines): raise store.Refused("layer row bounds refused")
    rows, entries = [], []
    required = {f.name for f in fields(Entry)} | {"body_sha256"}
    for line in lines:
        try: row = json.loads(line)
        except (ValueError, UnicodeError, RecursionError) as error: raise store.Refused("layer row JSON refused") from error
        if type(row) is not dict or set(row) != required or not digest(row["body_sha256"]):
            raise store.Refused("layer row fields/digest refused")
        entry = Entry(**{key: row[key] for key in required if key != "body_sha256"})
        if entry.kind != "file" and row["body_sha256"] != EMPTY:
            raise store.Refused("tar nonregular body digest refused")
        entries.append(entry); rows.append(row)
    newc.Plan(entries, maximum_entries=8192, maximum_output_bytes=newc.MAX_OUTPUT, timestamp_precision="seconds-floor")
    return rows


def prefixed_codex(rows):
    entries = []
    for row in rows:
        name = "opt/codex" if row["name"] == "." else "opt/codex/" + row["name"]
        target = "opt/codex/" + row["target"] if row["kind"] == "hardlink" else row["target"]
        if row["kind"] == "symlink": link_target(name, target)
        entries.append(dict(row, name=name, target=target))
    newc.Plan([Entry(**{k:r[k] for k in ENTRY_FIELDS}) for r in entries],
              maximum_entries=8192, maximum_output_bytes=newc.MAX_OUTPUT, timestamp_precision="seconds-floor")
    return entries


def prefix_metrics(original, transformed):
    plans = [newc.Plan([Entry(**{k: row[k] for k in ENTRY_FIELDS}) for row in rows],
                      maximum_entries=8192, maximum_output_bytes=newc.MAX_OUTPUT,
                      timestamp_precision="seconds-floor") for rows in (original, transformed)]
    return {"scope": "metadata-only-codex-prefix-plans", "prefix": "opt/codex",
            "original_encoded_bytes": plans[0].encoded_bytes, "prefixed_encoded_bytes": plans[1].encoded_bytes,
            "encoded_delta_bytes": plans[1].encoded_bytes - plans[0].encoded_bytes,
            "fractional_timestamps_requiring_floor": plans[1].rounded_timestamps,
            "hardlink_targets_rebased": sum(row["kind"] == "hardlink" for row in original),
            "literal_symlinks_preserved": sum(row["kind"] == "symlink" for row in original),
            "generated_parent_entries_included": False, "output_created": False}


def inventory(layers):
    if type(layers) is not list or tuple(name for name, _ in layers) != LAYERS:
        raise store.Refused("fixed ordered qualified guest layers required")
    current, overlaps, ancestors, counts = {}, [], [], []
    for label, rows in layers:
        if type(rows) is not list or not 1 <= len(rows) <= 8192: raise store.Refused("finite layer entries required")
        counts.append({"name": label, "entries":len(rows), "kinds":dict(Counter(r["kind"] for r in rows)),
                       "uid_values":sorted({r["uid"] for r in rows}), "gid_values":sorted({r["gid"] for r in rows}),
                       "fractional_timestamps":sum(bool(r["mtime_ns"] % 10**9) for r in rows)})
        for row in rows:
            name = archive_name(row["name"])
            if name != row["name"]: raise store.Refused("normalized layer entry required")
            parts = name.split('/')
            for i in range(1,len(parts)):
                prefix = '/'.join(parts[:i]); prior = current.get(prefix)
                if prior and prior["row"]["kind"] != "directory":
                    ancestors.append({"layer":label,"name":name,"ancestor":prefix,"prior_layer":prior["layer"],"kind":prior["row"]["kind"]})
            old = current.get(name)
            if old:
                before = old["row"]
                overlaps.append({"name":name,"from":old["layer"],"to":label,"old_kind":before["kind"],"new_kind":row["kind"],
                                 "file_body_same":before["body_sha256"] == row["body_sha256"] if before["kind"] == row["kind"] == "file" else None,
                                 "literal_target_same":before["target"] == row["target"] if before["kind"] == row["kind"] == "symlink" else None,
                                 "metadata_same":all(before[k] == row[k] for k in ("mode","uid","gid","mtime_ns","target"))})
            current[name] = {"layer":label,"row":row}
    transitions = Counter(r["old_kind"] + '->' + r["new_kind"] for r in overlaps)
    links = []
    for name, value in current.items():
        row = value["row"]
        if row["kind"] == "symlink":
            lexical = link_target(name,row["target"]).lstrip('/') or '.'
            links.append({"name":name,"literal_target":row["target"],"lexical_target":lexical,
                          "lexical_target_present":lexical in current})
    return {"scope":"qualified-ordered-guest-layer-metadata-inventory","layers":counts,
            "entries":sum(r["entries"] for r in counts),"unique_paths":len(current),"overlap_count":len(overlaps),
            "transition_counts":dict(transitions),"overlaps":overlaps,"non_directory_ancestors":ancestors,
            "final_literal_links":links,"generated_init_prior":current.get('init'),
            "generated_probe_namespace":[x for x in current if x == 'probe' or x.startswith('probe/')],
            "generated_codex_parents":[current.get(x) for x in ('opt','opt/codex')],
            "generated_files_built":False,"image_qualified":False,"launch_qualified":False,
            "vm_children":0,"provider_calls":0}


# Canonical Entry/body-digest rows measured by DOC-0276 for this profile only.
METADATA_PINS = MappingProxyType({
    "base": (307, "8a8ba94bc0b934f36afb58e1755edfc86ef34370372c8fb06d34d732b3d87dd6"),
    "root": (515, "73ef1dfb2473be8bb4f6ff7ba9171d094ddfc84c3b3781e99e9ba5184ab195c1"),
    "e2fsprogs.apk": (12, "5600eb35c70427eb0852f2ec70ca52a5923ad1ec32b684aef0a18fbc22d8cd98"),
    "e2fsprogs-libs.apk": (8, "cf6fc5da7d2f62d2ca1229d33322b87c9169ea54a6370f74607342341e25c95a"),
    "libcom_err.apk": (4, "66d308719ba62a2427e034d2d9e5bd27026140cb124a162733881341264cf612"),
    "codex": (54, "aabc40fc7a25c24b4e9499b9483cd9253f11e6eaee91ce03ce1ac6964af59712"),
})
ROOT_DIRECTORY_OVERLAYS = frozenset((
    ".", "sys", "run", "proc", "media", "media/usb", "media/floppy", "media/cdrom", "dev", "usr",
    "usr/lib", "usr/bin", "usr/share", "usr/share/udhcpc", "usr/sbin", "etc", "etc/apk", "etc/apk/keys",
    "etc/modprobe.d", "var", "var/cache", "var/cache/misc",
))
ROOT_FILE_OVERLAYS = frozenset((
    "usr/lib/libapk.so.3.0.0", "usr/lib/libz.so.1.3.2", "usr/lib/libssl.so.3", "usr/lib/libcrypto.so.3",
    "usr/share/udhcpc/default.script", "etc/apk/keys/alpine-devel@lists.alpinelinux.org-616ae350.rsa.pub",
    "etc/apk/keys/alpine-devel@lists.alpinelinux.org-58199dcc.rsa.pub", "etc/modprobe.d/i386.conf",
    "etc/modprobe.d/blacklist.conf", "etc/modprobe.d/aliases.conf", "etc/passwd", "etc/group", "etc/fstab",
))
DIRECTORY_TRANSITIONS = frozenset(("bin", "sbin", "lib"))
KNOWN_OVERLAYS = frozenset(
    [(name, "base", "root", "directory", "directory") for name in ROOT_DIRECTORY_OVERLAYS]
    + [(name, "base", "root", "file", "file") for name in ROOT_FILE_OVERLAYS]
    + [(name, "base", "root", "symlink", "directory") for name in DIRECTORY_TRANSITIONS]
    + [("usr/lib/libz.so.1", "base", "root", "symlink", "symlink")]
    + [(name, "root", "e2fsprogs.apk", "directory", "directory") for name in ("etc", "sbin")]
    + [(name, "root", "e2fsprogs-libs.apk", "directory", "directory") for name in ("usr", "usr/lib")]
    + [(name, "e2fsprogs-libs.apk", "libcom_err.apk", "directory", "directory") for name in ("usr", "usr/lib")]
)
GENERATED_RULES = MappingProxyType({
    "opt": ("directory", 0o755, 0), "opt/codex": ("directory", 0o700, 0), "probe": ("directory", 0o700, 0),
    "probe/input.txt": ("file", 0o400, 65536), "probe/private-relative": ("file", 0o400, 1024),
    "probe/run.sh": ("file", 0o700, 65536), "probe/additional-controls.sh": ("file", 0o700, 65536),
    "probe/http-bridge.sh": ("file", 0o700, 65536),
    "init": ("file", 0o700, 65536),
})
PARENT_NAMES = tuple(name for name, rule in GENERATED_RULES.items() if rule[0] == "directory")
CONTROL_NAMES = tuple(name for name, rule in GENERATED_RULES.items() if rule[0] == "file")
ROOT_OPT = MappingProxyType({"name": "opt", "kind": "directory", "mode": 0o755,
                             "uid": 0, "gid": 0, "mtime_ns": 1789666341000000000,
                             "size": 0, "target": "", "body_sha256": EMPTY})


def checked_rows(rows):
    if type(rows) is not list or not 1 <= len(rows) <= 8192:
        raise store.Refused("finite typed layer metadata required")
    required = set(ENTRY_FIELDS) | {"body_sha256"}
    copied, entries = [], []
    for row in rows:
        if type(row) is not dict or set(row) != required or not digest(row["body_sha256"]):
            raise store.Refused("layer row fields/digest refused")
        entry = Entry(**{key: row[key] for key in ENTRY_FIELDS})
        if entry.kind != "file" and row["body_sha256"] != EMPTY:
            raise store.Refused("tar nonregular body digest refused")
        copied.append(dict(row))
        entries.append(entry)
    # Validate finite scalar fields/paths before any JSON serialization. A forged
    # nested or oversized value must not allocate an unbounded canonical buffer.
    newc.Plan(entries, maximum_entries=8192, maximum_output_bytes=newc.MAX_OUTPUT,
              timestamp_precision="seconds-floor")
    total = 0
    for entry, row in zip(entries, copied):
        encoded = row_bytes(entry, row["body_sha256"])
        total += len(encoded)
        if len(encoded) - 1 > ROW_MAX or total > store.MAX_BYTES:
            raise store.Refused("canonical layer metadata bounds refused")
    return copied


def fixed_layers(layers):
    return (type(layers) is list and len(layers) == len(LAYERS)
            and all(type(item) is tuple and len(item) == 2 and type(item[0]) is str
                    and item[0] == label for item, label in zip(layers, LAYERS)))


class Placement:
    """No IO: bind known input metadata before planning conditional composition.

    Base is copied byte-for-byte from its qualified decoded source, not emitted
    from a re-numbered Plan. Caller owns full source pins, body binding and trusted
    generated contents. Planned overlays are not physical guest qualification.
    """

    def __init__(self, layers, generated, *, profile):
        if type(profile) is not str or profile != PROFILE_ID or not fixed_layers(layers):
            raise store.Refused("fixed protected guest placement profile required")
        source, binding, validated = {}, [], []
        for label, rows in layers:
            rows = checked_rows(rows)
            pin = METADATA_PINS[label]
            hasher = hashlib.sha256()
            for row in rows:
                hasher.update(row_bytes(Entry(**{k: row[k] for k in ENTRY_FIELDS}), row["body_sha256"]))
            hashed = hasher.hexdigest()
            if len(rows) != pin[0] or hashed != pin[1]:
                raise store.Refused("layer metadata differs from fixed qualified profile")
            source[label] = tuple(Entry(**{k: row[k] for k in ENTRY_FIELDS}) for row in rows)
            validated.append((label, rows))
            binding.append({"layer": label, "entries": len(rows), "metadata_sha256": hashed})
        transformed = prefixed_codex(validated[-1][1])
        measured_layers = validated[:-1] + [("codex", transformed)]
        measured = inventory(measured_layers)
        overlays = frozenset((r["name"], r["from"], r["to"], r["old_kind"], r["new_kind"]) for r in measured["overlaps"])
        expected_parents = [{"layer": "root", "row": dict(ROOT_OPT)}, None]
        if (overlays != KNOWN_OVERLAYS or len(measured["overlaps"]) != len(KNOWN_OVERLAYS)
                or measured["non_directory_ancestors"] or measured["generated_probe_namespace"]
                or measured["generated_codex_parents"] != expected_parents):
            raise store.Refused("unmeasured overlap or generated namespace collision refused")
        absent = [r for r in measured["final_literal_links"] if not r["lexical_target_present"]]
        if absent != [{"name": "etc/mtab", "literal_target": "../proc/mounts", "lexical_target": "proc/mounts", "lexical_target_present": False}]:
            raise store.Refused("unmeasured absent virtual link target refused")
        if (type(generated) is not tuple or any(not isinstance(entry, Entry) for entry in generated)
                or tuple(entry.name for entry in generated) != tuple(GENERATED_RULES)):
            raise store.Refused("fixed ordered generated metadata required")
        for entry in generated:
            kind, mode, limit = GENERATED_RULES[entry.name]
            if (entry.kind != kind or entry.mode != mode or type(entry.uid) is not int or entry.uid != 0
                    or type(entry.gid) is not int or entry.gid != 0 or type(entry.mtime_ns) is not int or entry.mtime_ns != 0
                    or entry.target or not newc.integer(entry.size, 0 if kind == "directory" else 1, limit)):
                raise store.Refused("generated kind/mode/ownership/time/size refused")
        parents = tuple(entry for entry in generated if entry.name in PARENT_NAMES)
        controls = tuple(entry for entry in generated if entry.name in CONTROL_NAMES)
        # Parents precede Codex so opt/codex exists before its first entry.
        rows = [(label, source[label]) for label in LAYERS[:-1]]
        rows += [("generated-parents", parents), ("codex", tuple(Entry(**{k:r[k] for k in ENTRY_FIELDS}) for r in transformed)),
                 ("generated-controls", controls)]
        self.entries = MappingProxyType(dict(rows))
        self.plans = MappingProxyType({label: newc.Plan(entries, maximum_entries=8192,
                                                     maximum_output_bytes=newc.MAX_OUTPUT, timestamp_precision="seconds-floor")
                                       for label, entries in rows if label != "base"})
        self.binding, self.measured = binding, measured
        self.prefix = prefix_metrics(validated[-1][1], transformed)

    def receipt(self):
        return {"scope": "fixed-profile-conditional-guest-placement-metadata", "profile": PROFILE_ID,
                "input_metadata_matches_profile": True, "sources": self.binding,
                "source_entries": self.measured["entries"], "source_unique_paths": self.measured["unique_paths"],
                "source_overlays": self.measured["overlap_count"], "overlay_policy": "exact-measured-set-with-later-metadata",
                "base_strategy": "unchanged-qualified-decoded-source", "base_plan_emitted": False,
                "composition_order": list(self.entries), "generated_parents_before_codex": True,
                "generated_parent_overlay": "root-opt-directory-replaced-with-fixed-generated-metadata",
                "planned_archives": [{"layer": label, "entries": len(plan.records),
                                      "encoded_bytes": plan.encoded_bytes,
                                      "fractional_timestamps_floored": plan.rounded_timestamps}
                                     for label, plan in self.plans.items()],
                "directory_transitions": sorted(DIRECTORY_TRANSITIONS), "directory_transitions_qualified": False,
                "virtual_link_exception": "etc/mtab->mounted-proc/mounts", "virtual_link_runtime_verified": False,
                "codex_prefix": self.prefix, "generated_entries": sum(len(self.entries[k]) for k in ("generated-parents", "generated-controls")),
                "source_identity_qualified": False, "generated_contents_qualified": False, "artifact_qualified": False,
                "image_qualified": False, "launch_qualified": False, "output_files_created": 0}
