#!/usr/bin/env python3
"""Qualified private metadata layer inventory; no composed image or launch."""

from collections import Counter
from dataclasses import fields
import hashlib
import json
import sys

from harness_guest_paths import archive_name, link_target
import harness_newc_stream as newc
import harness_private_store as store
from harness_runtime_profile import relative_path
from harness_tar_stream import Entry
import probe_harness_initramfs_contract as base
import probe_harness_tar_stream as tar
import probe_harness_apk_stream as apk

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
        except (ValueError, UnicodeError) as error: raise store.Refused("layer row JSON refused") from error
        if type(row) is not dict or set(row) != required or not base.digest(row["body_sha256"]):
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


def probe(base_work,tar_work,apk_work):
    for relative in (base_work,tar_work,apk_work): relative_path(relative)
    layers, sources = [], []
    with store.Directory.root() as root:
        with root.walk(base_work,private=True) as work:
            receipt = json.loads(work.read_file('current-qualification.json',maximum=65536))
            if not base.qualifies(receipt): raise store.Refused("qualified base producer required")
            data = work.read_file('entries.jsonl',maximum=store.MAX_BYTES)
            rows = base.verify_dataset(data,receipt['measurement']['census'])
            common = [{'name':r['name'],'kind':r['kind'],'mode':r['mode']&0o7777,'uid':r['uid'],'gid':r['gid'],
                       'mtime_ns':r['mtime']*10**9,'size':r['size'] if r['kind']=='file' else 0,'target':r['target'],
                       'body_sha256':r['body_sha256'] if r['kind']=='file' else EMPTY} for r in rows]
            layers.append(('base',common));sources.append({'layer':'base','work':base_work,'dataset_sha256':hashlib.sha256(data).hexdigest()})
        with root.walk(tar_work,private=True) as work:
            receipt = json.loads(work.read_file('receipt.json',maximum=65536))
            if not tar.qualifies(receipt): raise store.Refused("qualified tar producer required")
            for i,name in enumerate(tar.NAMES):
                with work.walk(str(i)+'-reference',private=True) as reference:
                    data = reference.read_file('entries.jsonl',maximum=store.MAX_BYTES)
                rows = tar_rows(data,receipt['assets'][name]['reference']['stream']['entry_dataset_sha256'])
                if i == 0: layers.append(('root',rows))
                else: codex = rows
                sources.append({'layer':'root' if i == 0 else 'codex','work':reference.relative,'dataset_sha256':hashlib.sha256(data).hexdigest()})
        with root.walk(apk_work,private=True) as work:
            receipt = json.loads(work.read_file('receipt.json',maximum=65536))
            if not apk.qualifies(receipt): raise store.Refused("qualified APK producer required")
            for i,name in enumerate(apk.census.PACKAGES):
                with work.walk(str(i),private=True) as selected:
                    data = selected.read_file('selected.jsonl',maximum=store.MAX_BYTES)
                rows = tar_rows(data,receipt['packages'][name]['stream']['dataset_sha256'])
                layers.append((name,rows));sources.append({'layer':name,'work':selected.relative,'dataset_sha256':hashlib.sha256(data).hexdigest()})
    transformed = prefixed_codex(codex)
    layers.append(('codex', transformed))
    result = inventory(layers);result['sources'] = sources;result['source_metadata_qualified'] = True
    result['codex_prefix_plan'] = prefix_metrics(codex, transformed)
    return result


if __name__ == '__main__':
    if len(sys.argv) != 4: raise store.Refused('qualified base/tar/APK private directories required')
    print(json.dumps(probe(*sys.argv[1:]),indent=2))
