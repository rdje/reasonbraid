#!/usr/bin/env python3
"""Qualify fixed placement using real retained source rows and generated fixtures.

Generated regular-file sizes are one byte solely to check metadata geometry.
No content is produced or qualified, and no prepared artifact or VM is created.
"""

import json
import sys

import harness_guest_placement as placement
from harness_tar_stream import Entry
from harness_private_store import Refused
from probe_harness_guest_layers import load_layers


def probe(base_work, tar_work, apk_work):
    layers, sources = load_layers(base_work, tar_work, apk_work)
    generated = tuple(Entry(name=name, kind=kind, mode=mode, uid=0, gid=0, mtime_ns=0,
                            size=0 if kind == 'directory' else 1, target='')
                      for name, (kind, mode, _) in placement.GENERATED_RULES.items())
    plan = placement.Placement(layers, generated, profile=placement.PROFILE_ID)
    receipt = plan.receipt()
    receipt.update(retained_source_datasets=sources, source_metadata_qualified=True,
                   generated_size_fixture='one-byte-regular-files-no-content',
                   vm_children=0, provider_calls=0)
    return receipt


if __name__ == '__main__':
    if len(sys.argv) != 4:
        raise Refused('qualified base/tar/APK private directories required')
    print(json.dumps(probe(*sys.argv[1:]), indent=2))
