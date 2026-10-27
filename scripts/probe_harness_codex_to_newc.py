#!/usr/bin/env python3
"""Pinned Codex prefix conversion; prior public rows and full private readback."""

from dataclasses import replace
import hashlib
import json
import sys
import time
import uuid

from harness_guest_assets import ASSETS, CODEX_PACKAGE
import harness_guest_placement as placement
import harness_monitored_worker as monitor
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_dependencies import diagnostic_command as bounded_command
from harness_runtime_profile import PinnedAsset, relative_path
import harness_tar_to_newc as codec
import probe_harness_apk_to_newc as readers
import probe_harness_tar_to_newc as public

PREFIX = 'opt/codex'
EXTENT = 401687156
BODIES = 401678403
TRANSFORMED = '4bffaea8fc4bf23755b4508a4b8f3287457d69a2562cccaa4a3c07cf53c247fa'
REPRESENTED = 'c2a3054d5a8b65358a3380a5f289b6dd828f0209dd0278f3a5eb301fb4f06a53'
SOURCE_DATASET = placement.METADATA_PINS['codex'][1]


def reference(directory):
    data = directory.read_file('entries.jsonl', maximum=store.MAX_BYTES)
    rows = placement.tar_rows(data, SOURCE_DATASET)
    if len(rows) != 54 or any(row['kind'] not in ('file', 'directory') for row in rows):
        raise store.Refused('fixed prior public Codex reference required')
    transformed = placement.prefixed_codex(rows)
    entries = tuple(codec.tar.Entry(**{k: row[k] for k in placement.ENTRY_FIELDS}) for row in transformed)
    digests = tuple(row['body_sha256'] for row in transformed)
    dataset, represented, extent = hashlib.sha256(), hashlib.sha256(), 124
    for entry, digest in zip(entries, digests):
        dataset.update(codec.row_bytes(entry, digest))
        represented.update(codec.row_bytes(replace(entry, mtime_ns=entry.mtime_ns // 10**9 * 10**9), digest))
        # Published header/name/body/alignment geometry; no Plan extent oracle.
        header_name = 110 + len(entry.name.encode('ascii')) + 1
        extent += header_name + (-header_name % 4) + entry.size + (-entry.size % 4)
    if (extent != EXTENT or sum(entry.size for entry in entries) != BODIES
            or dataset.hexdigest() != TRANSFORMED or represented.hexdigest() != REPRESENTED):
        raise store.Refused('independent fixed reference geometry disagrees')
    return codec.Snapshot(entries, digests, dataset.hexdigest(), BODIES, {})


def worker(relative):
    with store.Directory.root() as root, root.walk(relative, private=True) as work:
        files = PreparedFiles(work, maximum_logical_bytes=codec.newc.MAX_OUTPUT, maximum_files=1)
        with root.walk('target/harness-gateway-probes/assets', private=True) as assets:
            with PinnedAsset(assets, CODEX_PACKAGE, ASSETS[CODEX_PACKAGE]) as asset:
                result = codec.convert(asset, files, 'converted.cpio', maximum_output_bytes=codec.newc.MAX_OUTPUT,
                                       timestamp_precision='seconds-floor', deadline=time.monotonic() + 40,
                                       cancel=lambda: False, entry_prefix=PREFIX,
                                       expected_dataset_digest=SOURCE_DATASET)
        result['name'] = CODEX_PACKAGE
    print(json.dumps(result, sort_keys=True))


def equal_ints(value, expected):
    return all(type(value[key]) is int and value[key] == count for key, count in expected.items())


def child_ok(child):
    return (child['outcome'] == 'completed' and equal_ints(child, {'child_exit':0, 'cpu_guard_seconds':30,
            'footprint_guard_bytes':256*1024*1024}) and child['direct_child_reaped'] is True
            and child['group_signals_confirmed'] is True and child['output_complete'] is True
            and child['final_cpu_observed'] is True and child['strength'] == 'monitored'
            and child['accounting_scope'] == 'trusted-direct-process'
            and child['hard_caps'] is False and child['launch_qualified'] is False
            and monitor.finite(child['cpu_observed_seconds'], 0, 30)
            and codec.tar.integer(child['footprint_max_observed_bytes'], 1, 256*1024*1024-1)
            and codec.tar.integer(child['sample_count'], 2, 100000)
            and all(child[key] is None for key in ('peak_memory_bytes','process_tree_cpu_seconds','process_tree_memory_bytes')))


def qualifies(result):
    try:
        value = result['conversion']; encoding = value['representation']; readback = value['readback']
        if (result['scope'] != 'native-pinned-prefixed-codex-to-private-newc'
                or not monitor.supported_host_profile(result["host_profile"]) or result['public_reader'] != public.PUBLIC_VERSION
                or result['reference_qualified'] is not True or result['private_output_reverified'] is not True
                or result['stderr_empty'] is not True or not child_ok(result['child'])
                or not equal_ints(result, {'vm_children':0, 'provider_calls':0, 'public_commands_consumed':4})
                or result['image_qualified'] is not False or result['launch_qualified'] is not False
                or value['scope'] != 'two-pass-pinned-tar-to-private-newc' or value['name'] != CODEX_PACKAGE
                or value['source_sha256'] != ASSETS[CODEX_PACKAGE][1]
                or not equal_ints(value, {'source_bytes':ASSETS[CODEX_PACKAGE][0], 'entries':54, 'file_body_bytes':BODIES})
                or value['source_dataset_sha256'] != SOURCE_DATASET or value['transformed_dataset_sha256'] != TRANSFORMED
                or value['entry_prefix'] != PREFIX or value['source_names_preserved'] is not False
                or value['literal_symlinks_preserved'] is not True or value['complete'] is not True
                or value['source_identity_qualified'] is not True): return False
        for phase in ('first_pass','second_pass'):
            part = value[phase]
            if (part['tar']['complete'] is not True or part['tar']['refused'] is not False
                    or part['gzip']['complete'] is not True or part['gzip']['refused'] is not False
                    or not equal_ints(part['tar'], {'entry_count':54, 'declared_body_bytes':BODIES})
                    or part['tar']['scope'] != 'bounded-tar-measured-subset'
                    or part['gzip']['scope'] != 'bounded-gzip-exact-extent'
                    or not equal_ints(part['gzip'], {'compressed_bytes':ASSETS[CODEX_PACKAGE][0],
                                                   'compressed_read_bytes':ASSETS[CODEX_PACKAGE][0],
                                                   'compressed_consumed_bytes':ASSETS[CODEX_PACKAGE][0]})
                    or not codec.tar.integer(part['tar']['archive_bytes_read'],1024,codec.tar.MAX_ARCHIVE)
                    or type(part['gzip']['expanded_bytes']) is not int
                    or part['gzip']['expanded_bytes'] != part['tar']['archive_bytes_read']
                    or part['gzip']['launch_qualified'] is not False
                    or not equal_ints(part['gzip'], {'maximum_expanded_bytes':codec.tar.MAX_ARCHIVE,
                                                    'maximum_members':64, 'maximum_header_bytes':8192})
                    or len(part['gzip']['members']) != 1
                    or part['gzip']['members'][0]['compressed_sha256'] != ASSETS[CODEX_PACKAGE][1]
                    or not equal_ints(part['gzip']['members'][0], {'compressed_bytes':ASSETS[CODEX_PACKAGE][0],
                                                                 'compressed_start':0,'compressed_end':ASSETS[CODEX_PACKAGE][0]})
                    or not codec.tar.integer(part['gzip']['maximum_decoded_chunk_bytes'],1,65536)
                    or not codec.tar.integer(part['gzip']['maximum_source_request_bytes'],1,65536)): return False
        if (encoding['complete'] is not True or encoding['refused'] is not False
                or encoding['source_identity_qualified'] is not False or encoding['timestamp_precision'] != 'seconds-floor'
                or not equal_ints(encoding, {'entries_planned':54, 'entries_started':54, 'fractional_timestamps_floored':51,
                                            'encoded_bytes_known_written':EXTENT, 'encoded_bytes_complete_chunks':EXTENT,
                                            'encoded_bytes_planned':EXTENT, 'maximum_output_bytes':codec.newc.MAX_OUTPUT})
                or not codec.tar.integer(encoding['maximum_body_chunk_bytes'],1,65536)
                or readback['complete'] is not True or readback['scope'] != 'independent-private-newc-field-readback'
                or readback['represented_dataset_sha256'] != REPRESENTED or not placement.digest(readback['sha256'])
                or not equal_ints(readback, {'entries':54, 'encoded_bytes':EXTENT, 'file_body_bytes':BODIES,
                                           'fractional_timestamps_floored':51})
                or not codec.tar.integer(readback['maximum_read_bytes'],1,65536)
                or result['independent_readback'] != readback): return False
        storage = value['storage']; item = storage['files'][0]
        if (not equal_ints(storage, {'reserved_logical_bytes':EXTENT,'maximum_files':1,
                                    'maximum_logical_bytes':codec.newc.MAX_OUTPUT})
                or len(storage['files']) != 1 or item['name'] != 'converted.cpio' or item['state'] != 'complete'
                or not equal_ints(item, {'logical_bytes':EXTENT,'known_written_bytes':EXTENT,'maximum_logical_bytes':EXTENT})
                or storage['scope'] != 'serial-trusted-prepared-file-output'
                or storage['physical_volume_limit'] is not None or storage['filesystem_metadata_bytes'] is not None
                or storage['launch_qualified'] is not False
                or any(part[k] is not False for part in (value, encoding, readback) for k in ('image_qualified','launch_qualified'))):
            return False
        samples = result['public_metadata']
        return (samples['scope'] == 'fixed-public-newc-names-metadata' and equal_ints(samples, {'commands_consumed':2})
                and samples['all_names_match'] is True and samples['all_metadata_links_match'] is True
                and samples['host_extraction'] is False and samples['cpu_memory_accounting'] is None
                and result['public_body_matches'] is True)
    except (KeyError, TypeError, ValueError, IndexError, OverflowError): return False


def probe(reference_work):
    if not monitor.supported_host(): raise store.Refused('qualified native monitored host required')
    relative_path(reference_work)
    relative = 'target/harness-gateway-probes/codex-prefix/' + uuid.uuid4().hex
    result = {'scope':'native-pinned-prefixed-codex-to-private-newc',"host_profile": monitor.host_profile(),'work':relative,
              'reference_work':reference_work,'image_qualified':False,'launch_qualified':False,'vm_children':0,'provider_calls':0,
              'private_output_reverified':False,'public_commands_consumed':0}
    with store.Directory.root() as root, root.walk(reference_work,private=True) as ref:
        snapshot = reference(ref); result['reference_qualified'] = True
        with root.walk(relative,create=True,private=True) as work:
            stdout, stderr = bounded_command(['/usr/bin/tar','--version'],work,deadline=time.monotonic()+5)
            work.create_file('public-version.stdout',stdout);work.create_file('public-version.stderr',stderr)
            result['public_reader'] = stdout.decode('ascii').strip() if not stderr else None
            result['public_commands_consumed'] += 1
            if result['public_reader'] != public.PUBLIC_VERSION: raise store.Refused('fixed public reader version required')
            stdout,stderr,child = monitor.monitored_command(
                [sys.executable,'-B',str(store.ROOT/'scripts/probe_harness_codex_to_newc.py'),'--worker',relative],work,
                monitor.Limits(30,256*1024*1024,time.monotonic()+45),strength='monitored',accounting_scope='trusted-direct-process')
            work.create_file('stdout',stdout,maximum=16384);work.create_file('stderr',stderr,maximum=16384)
            try: conversion = json.loads(stdout) if child['outcome']=='completed' and not stderr else None
            except (ValueError, UnicodeError, RecursionError): conversion = None
            result.update(conversion=conversion,child=child,stderr_empty=not stderr)
            # Save lifecycle before any dependent public/private readback.
            work.create_file('producer-receipt.json',json.dumps(result,indent=2).encode(),maximum=65536)
            if conversion is not None:
                try:
                    result['independent_readback'] = codec.inspect(work,'converted.cpio',snapshot,expected_bytes=EXTENT,
                                                                   deadline=time.monotonic()+15,cancel=lambda:False)
                    result['private_output_reverified'] = public.verify_output(work,conversion,expected=EXTENT)
                    result['public_metadata'] = readers.public_metadata(work,snapshot)
                    result['public_commands_consumed'] += 2
                    stdout,stderr = bounded_command(['/usr/bin/tar','-xOf','converted.cpio','opt/codex/codex-package.json'],
                                                     work,deadline=time.monotonic()+5)
                    work.create_file('public-body.stdout',stdout);work.create_file('public-body.stderr',stderr)
                    result['public_commands_consumed'] += 1
                    _,size,digest = public.BODY_SAMPLE[CODEX_PACKAGE]
                    result['public_body_matches'] = not stderr and len(stdout)==size and hashlib.sha256(stdout).hexdigest()==digest
                except (store.Refused,OSError,ValueError) as error:
                    result['readback_refused'] = type(error).__name__
            result['conversion_qualified'] = qualifies(result)
            work.create_file('receipt.json',json.dumps(result,indent=2).encode(),maximum=65536)
    return result


if __name__ == '__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--worker': worker(sys.argv[2])
    elif len(sys.argv)==2:
        result=probe(sys.argv[1]);print(json.dumps(result,indent=2))
        raise SystemExit(0 if result['conversion_qualified'] else 1)
    else: raise store.Refused('fixed prior public Codex reference directory required')
