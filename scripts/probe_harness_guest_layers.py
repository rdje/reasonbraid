#!/usr/bin/env python3
"""Qualified private metadata layer inventory; no composed image or launch."""

import hashlib
import json
import sys

import harness_private_store as store
from harness_runtime_profile import relative_path
import probe_harness_initramfs_contract as base
import probe_harness_tar_stream as tar
import probe_harness_apk_stream as apk

# Public diagnostic helper names preserved after moving pure placement routines.
from harness_guest_placement import (EMPTY, ROW_MAX, ENTRY_FIELDS, LAYERS, tar_rows,
                                     prefixed_codex, prefix_metrics, inventory)


def load_layers(base_work,tar_work,apk_work):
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
    layers.append(('codex', codex))
    return layers, sources


def probe(base_work,tar_work,apk_work):
    layers, sources = load_layers(base_work,tar_work,apk_work)
    codex = layers.pop()[1]
    transformed = prefixed_codex(codex)
    layers.append(('codex', transformed))
    result = inventory(layers);result['sources'] = sources;result['source_metadata_qualified'] = True
    result['codex_prefix_plan'] = prefix_metrics(codex, transformed)
    return result


if __name__ == '__main__':
    if len(sys.argv) != 4: raise store.Refused('qualified base/tar/APK private directories required')
    print(json.dumps(probe(*sys.argv[1:]),indent=2))
