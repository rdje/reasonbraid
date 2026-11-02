#!/usr/bin/env python3
"""Native fixed artifact encoding, complete independent readback, no VM/provider."""

from contextlib import ExitStack
import hashlib
import json
import sys
import time
import uuid

import harness_guest_composite as composite
import harness_guest_placement as placement
import harness_guest_program as program
import harness_guest_sources as sources
import harness_monitored_worker as monitor
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_profile import relative_path
import harness_tar_to_newc as codec
from probe_harness_guest_layers import load_layers
from probe_harness_guest_program import INPUT
from probe_harness_guest_sources import source_ok


def generated_snapshot(value, label):
    names = placement.PARENT_NAMES if label == 'generated-parents' else placement.CONTROL_NAMES
    entries = tuple(entry for entry in value.entries if entry.name in names)
    digests = tuple(value.hashes.get(entry.name, placement.EMPTY) for entry in entries)
    dataset = hashlib.sha256()
    for entry, digest in zip(entries, digests): dataset.update(codec.row_bytes(entry, digest))
    return codec.Snapshot(entries, digests, dataset.hexdigest(), sum(entry.size for entry in entries), {})


def generated_extent(snapshot):
    # Independent published 110-byte header/name/4-byte/body/trailer geometry.
    total = 124
    for entry in snapshot.entries:
        head = 110 + len(entry.name.encode('ascii')) + 1
        total += head + (-head % 4) + entry.size + (-entry.size % 4)
    return total


def input_locations(root, stack, arguments):
    _, _, _, iso_work, tar_work, apk_work, base_work, codex_work, _ = arguments
    definitions = {
        'base': (base_work, 'base.cpio'), 'root': (tar_work + '/0', 'converted.cpio'),
        'e2fsprogs.apk': (apk_work + '/0', 'converted.cpio'),
        'e2fsprogs-libs.apk': (apk_work + '/1', 'converted.cpio'),
        'libcom_err.apk': (apk_work + '/2', 'converted.cpio'),
        'codex': (codex_work, 'converted.cpio'), 'kernel': (iso_work, 'kernel'),
        'drivers': (iso_work, 'public-drivers.squashfs'),
    }
    return {label: (stack.enter_context(root.walk(relative, private=True)), name)
            for label, (relative, name) in definitions.items()}


def worker(arguments, relative, *, variant=program.DEFAULT_VARIANT):
    for path in (*arguments, relative): relative_path(path)
    layers, _ = load_layers(*arguments[:3])
    value = program.Program(INPUT, arguments[-1], profile=program.PROFILE_ID, variant=variant)
    _, _, _, maximum = composite.geometry(layers, value)
    with store.Directory.root() as root, root.walk(relative, private=True) as work, ExitStack() as stack:
        files = PreparedFiles(work, maximum_logical_bytes=maximum, maximum_files=composite.OUTPUT_FILES)
        locations = input_locations(root, stack, arguments)
        try:
            result = composite.assemble(files, locations, layers, value, deadline=time.monotonic()+55, cancel=lambda: False)
        except (store.Refused, OSError) as error:
            result = {'scope': 'refused-private-composite-encoding', 'refusal': type(error).__name__,
                      'storage': files.receipt(), 'artifact_qualified': False, 'image_qualified': False,
                      'launch_qualified': False}
        print(json.dumps(result, separators=(',', ':'), sort_keys=True))


def child_ok(row):
    try:
        return (row['outcome'] == 'completed' and type(row['child_exit']) is int and row['child_exit'] == 0
                and all(row[key] is True for key in ('direct_child_reaped', 'group_signals_confirmed', 'output_complete', 'final_cpu_observed'))
                and row['strength'] == 'monitored' and row['accounting_scope'] == 'trusted-direct-process'
                and all(row[key] is False for key in ('hard_caps', 'launch_qualified'))
                and monitor.finite(row['cpu_observed_seconds'], 0, 30)
                and type(row['cpu_guard_seconds']) in (int, float) and row['cpu_guard_seconds'] == 30
                and type(row['footprint_guard_bytes']) is int and row['footprint_guard_bytes'] == 128*1024*1024
                and type(row['footprint_max_observed_bytes']) is int and 0 < row['footprint_max_observed_bytes'] < 128*1024*1024
                and type(row['sample_count']) is int and row['sample_count'] >= 2
                and all(row[key] is None for key in ('peak_memory_bytes', 'process_tree_cpu_seconds', 'process_tree_memory_bytes')))
    except (KeyError, TypeError, ValueError): return False


def qualifies(result):
    try:
        value = program.Program(INPUT, result['private_relative'], profile=program.PROFILE_ID,
                                variant=result.get('program_variant', program.DEFAULT_VARIANT))
        encoded = result['encoding']; gzip = encoded['gzip']; readback = result['public_readback']
        lengths = {}; generated = result['generated_readbacks']
        for label, name in composite.GENERATED_NAMES.items():
            snapshot = generated_snapshot(value, label); row = generated[label]; length = generated_extent(snapshot)
            if (row['scope'] != 'independent-private-newc-field-readback' or row['complete'] is not True
                    or row['represented_dataset_sha256'] != snapshot.dataset_digest
                    or not sources.pin((row['encoded_bytes'], row['sha256'])) or row['encoded_bytes'] != length
                    or type(row['entries']) is not int or row['entries'] != len(snapshot.entries)
                    or type(row['file_body_bytes']) is not int or row['file_body_bytes'] != snapshot.file_body_bytes
                    or type(row['fractional_timestamps_floored']) is not int or row['fractional_timestamps_floored'] != 0
                    or not composite.gzip.integer(row['maximum_read_bytes'], 1, sources.CHUNK)
                    or row['image_qualified'] is not False or row['launch_qualified'] is not False): return False
            lengths[label] = (length, row['sha256'])
            emission = encoded['generated'][label]
            if (emission['complete'] is not True or emission['refused'] is not False
                    or emission['timestamp_precision'] != 'seconds-floor'
                    or any(type(emission[key]) is not int or emission[key] != wanted for key, wanted in (
                        ('entries_planned', len(snapshot.entries)), ('entries_started', len(snapshot.entries)),
                        ('encoded_bytes_known_written', length), ('encoded_bytes_complete_chunks', length),
                        ('encoded_bytes_planned', length), ('maximum_output_bytes', composite.newc.MAX_OUTPUT),
                        ('fractional_timestamps_floored', 0)))): return False
        expected_pins = dict(composite.PINS, **lengths)
        expected_extents, offset = [], 0
        order = tuple(placement.LAYERS[:-1]) + ('generated-parents', 'codex', 'generated-controls')
        for label in order:
            length, digest = expected_pins[label]
            expected_extents.append({'layer': label, 'offset': offset, 'bytes': length, 'sha256': digest}); offset += length
        maximum = composite.COMPRESSED_MAX + composite.DISK_BYTES + sum(lengths[x][0] for x in lengths) + composite.PINS['kernel'][0] + composite.PINS['drivers'][0]
        length, digest = gzip['encoded_bytes_known_written'], gzip['encoded_sha256_complete_chunks']
        if (result['scope'] != 'native-private-fixed-composite-artifacts' or not monitor.supported_host_profile(result["host_profile"])
                or result['stderr_empty'] is not True or result['parent_outputs_reverified'] is not True or not child_ok(result['child'])
                or any(type(result[key]) is not int or result[key] != 0 for key in ('vm_children', 'provider_calls'))
                or any(result[key] is not False for key in ('image_qualified', 'launch_qualified'))
                or encoded['scope'] != 'fixed-profile-private-composite-encoding' or encoded['profile'] != program.PROFILE_ID
                or encoded['program'] != value.receipt() or encoded['base_reencoded'] is not False or encoded['composite_encoded'] is not True
                or any(encoded[key] is not False for key in ('artifact_qualified', 'image_qualified', 'launch_qualified'))
                or any(type(encoded[key]) is not int or encoded[key] != 0 for key in ('vm_children', 'provider_calls'))
                or type(encoded['expanded_bytes']) is not int or encoded['expanded_bytes'] != offset
                or encoded['extents'] != expected_extents or composite.extent_contract(encoded['extents']) != offset
                or set(encoded['sources']) != set(expected_pins)
                or any(not source_ok(encoded['sources'][label], pin) for label, pin in expected_pins.items())): return False
        policy = encoded['placement']
        if (policy['profile'] != program.PROFILE_ID or policy['input_metadata_matches_profile'] is not True
                or policy['composition_order'] != list(order)
                or any(type(policy[key]) is not int or policy[key] != wanted for key, wanted in (
                    ('generated_entries', 9), ('source_entries', 900), ('source_unique_paths', 855), ('source_overlays', 45)))
                or policy['base_plan_emitted'] is not False or policy['generated_parents_before_codex'] is not True
                or any(policy[key] is not False for key in ('directory_transitions_qualified', 'virtual_link_runtime_verified',
                        'source_identity_qualified', 'generated_contents_qualified', 'artifact_qualified', 'image_qualified', 'launch_qualified'))): return False
        if (gzip['scope'] != 'bounded-private-single-member-gzip-encoding' or gzip['complete'] is not True
                or gzip['refused'] is not False or gzip['input_checkpoint_passed'] is not True
                or not composite.gzip.integer(length, 20, composite.COMPRESSED_MAX) or not placement.digest(digest)
                or any(type(gzip[key]) is not int or gzip[key] != wanted for key, wanted in (
                    ('expanded_bytes_expected', offset), ('expanded_bytes_received', offset), ('encoded_bytes_complete_chunks', length),
                    ('maximum_compressed_bytes', composite.COMPRESSED_MAX), ('gzip_members', 1), ('compression_level', 6),
                    ('window_bits', -15), ('memory_level', 8), ('gzip_mtime', 0), ('gzip_os', 255),
                    ('returned_block_ceiling_bytes', composite.gzip_encoder.MAX_RETURNED)))
                or not composite.gzip.integer(gzip['maximum_input_chunk_bytes'], 1, sources.CHUNK)
                or not composite.gzip.integer(gzip['maximum_returned_block_bytes'], 10, composite.gzip_encoder.MAX_RETURNED)
                or any(gzip[key] is not False for key in ('source_identity_qualified', 'artifact_qualified', 'image_qualified', 'launch_qualified'))): return False
        if (readback['scope'] != 'public-zlib-single-gzip-composite-readback' or readback['all_extent_pins_verified'] is not True
                or type(readback['decoded_bytes']) is not int or readback['decoded_bytes'] != offset
                or readback['decoded_sha256'] != gzip['expanded_sha256_received'] or not placement.digest(readback['decoded_sha256'])
                or not composite.gzip.integer(readback['decoded_crc32'], 0, 0xffffffff)
                or not composite.gzip.integer(gzip['expanded_crc32_received'], 0, 0xffffffff)
                or readback['decoded_crc32'] != gzip['expanded_crc32_received']
                or readback['extent_sha256'] != [item['sha256'] for item in expected_extents]
                or type(readback['members']) is not int or readback['members'] != 1
                or not composite.gzip.integer(readback['maximum_output_chunk'], 1, sources.CHUNK)
                or not source_ok(readback['compressed_source'], (length, digest))
                or any(readback[key] is not False for key in ('image_qualified', 'launch_qualified'))): return False
        for label in ('kernel', 'drivers'):
            if not source_ok(result['copy_readbacks'][label], composite.PINS[label]) or not source_ok(encoded['copies'][label], composite.PINS[label]): return False
        disk = result['disk_readback']; storage = encoded['storage']
        if (disk['scope'] != 'full-private-zero-disk-readback' or disk['all_bytes_zero'] is not True
                or type(disk['logical_bytes']) is not int or disk['logical_bytes'] != composite.DISK_BYTES
                or not placement.digest(disk['sha256']) or type(disk['allocated_file_blocks_bytes']) is not int or disk['allocated_file_blocks_bytes'] != 0
                or type(disk['maximum_read_bytes']) is not int or disk['maximum_read_bytes'] != min(sources.CHUNK, composite.DISK_BYTES)
                or disk['physical_volume_limit'] is not None or any(disk[key] is not False for key in ('image_qualified', 'launch_qualified'))
                or storage['scope'] != 'serial-trusted-prepared-file-output'
                or any(type(storage[key]) is not int or storage[key] != wanted for key, wanted in (
                    ('maximum_files', 6), ('maximum_logical_bytes', maximum), ('reserved_logical_bytes', maximum)))
                or storage['physical_volume_limit'] is not None or storage['filesystem_metadata_bytes'] is not None
                or storage['launch_qualified'] is not False): return False
        specifications = [('parents.cpio', *lengths['generated-parents'], lengths['generated-parents'][0]),
                          ('controls.cpio', *lengths['generated-controls'], lengths['generated-controls'][0]),
                          ('initramfs.gz', length, digest, composite.COMPRESSED_MAX),
                          ('kernel', *composite.PINS['kernel'], composite.PINS['kernel'][0]),
                          ('drivers.squashfs', *composite.PINS['drivers'], composite.PINS['drivers'][0]),
                          ('disk.raw', composite.DISK_BYTES, disk['sha256'], composite.DISK_BYTES)]
        if len(storage['files']) != 6: return False
        for row, (name, size, _, ceiling) in zip(storage['files'], specifications):
            if (row['name'] != name or row['state'] != 'complete'
                    or any(type(row[key]) is not int or row[key] != wanted for key, wanted in (
                        ('maximum_logical_bytes', ceiling), ('logical_bytes', size), ('known_written_bytes', 0 if name == 'disk.raw' else size)))
                    or not composite.gzip.integer(row['allocated_file_blocks_bytes'], 0, sources.MAX_FILE)):
                return False
        return True
    except (KeyError, TypeError, ValueError, IndexError, OverflowError, AttributeError): return False


def reverify(work, encoding, private_relative, *, variant=program.DEFAULT_VARIANT):
    value = program.Program(INPUT, private_relative, profile=program.PROFILE_ID, variant=variant)
    generated = {}
    for label, name in composite.GENERATED_NAMES.items():
        snapshot = generated_snapshot(value, label)
        generated[label] = codec.inspect(work, name, snapshot, expected_bytes=generated_extent(snapshot),
                                        deadline=time.monotonic()+10, cancel=lambda: False)
    gzip = encoding['gzip']; expected = gzip['encoded_bytes_known_written'], gzip['encoded_sha256_complete_chunks']
    with sources.PreparedSource(work, 'initramfs.gz', expected, deadline=time.monotonic()+25, cancel=lambda: False) as source:
        public = composite.public_readback(source, encoding['extents'], deadline=time.monotonic()+25, cancel=lambda: False)
    copies = {}
    for label, name in (('kernel', 'kernel'), ('drivers', 'drivers.squashfs')):
        with sources.PreparedSource(work, name, composite.PINS[label], deadline=time.monotonic()+10, cancel=lambda: False) as source:
            composite.consume(source, lambda data: None); copies[label] = source.receipt()
    disk = composite.sparse_readback(work, deadline=time.monotonic()+15, cancel=lambda: False)
    return dict(generated_readbacks=generated, public_readback=public, copy_readbacks=copies,
                disk_readback=disk, parent_outputs_reverified=True)


def probe(arguments, *, variant=program.DEFAULT_VARIANT):
    if len(arguments) != 9 or not monitor.supported_host(): raise store.Refused('nine fixed input paths and qualified native host required')
    for relative in arguments: relative_path(relative)
    layers, retained = load_layers(*arguments[:3])
    composite.geometry(layers, program.Program(INPUT, arguments[-1], profile=program.PROFILE_ID, variant=variant))
    relative = 'target/harness-gateway-probes/guest-composite/' + uuid.uuid4().hex
    result = {'scope': 'native-private-fixed-composite-artifacts', "host_profile": monitor.host_profile(), 'work': relative,
              'input_paths': arguments[:-1], 'private_relative': arguments[-1], 'retained_metadata': retained,
              'vm_children': 0, 'provider_calls': 0, 'parent_outputs_reverified': False,
              'image_qualified': False, 'launch_qualified': False}
    if variant != program.DEFAULT_VARIANT:
        result['program_variant'] = variant
    worker_mode = {program.DEFAULT_VARIANT: '--worker', program.SERIAL_COMPLETION: '--serial-worker',
                   program.SERIAL_ACTIONS: '--actions-worker',
                   program.TASK_INPUT_DIAGNOSTIC: '--task-input-worker',
                   program.MAILBOX_INPUT_DIAGNOSTIC: '--mailbox-input-worker'}[variant]
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as work:
        stdout, stderr, child = monitor.monitored_command(
            [sys.executable, '-B', str(store.ROOT/'scripts/probe_harness_guest_composite.py'), worker_mode, *arguments, relative],
            work, monitor.Limits(30, 128*1024*1024, time.monotonic()+60),
            strength='monitored', accounting_scope='trusted-direct-process')
        work.create_file('stdout', stdout, maximum=16384); work.create_file('stderr', stderr, maximum=16384)
        try: encoding = json.loads(stdout) if child['outcome'] == 'completed' and not stderr else None
        except (ValueError, UnicodeError, RecursionError): encoding = None
        result.update(encoding=encoding, child=child, stderr_empty=not stderr)
        work.create_file('producer-receipt.json', json.dumps(result, indent=2).encode(), maximum=65536)
        if encoding is not None and encoding.get('composite_encoded') is True:
            try: result.update(reverify(work, encoding, arguments[-1], variant=variant))
            except (store.Refused, OSError, KeyError, TypeError, ValueError) as error: result['readback_refused'] = type(error).__name__
        result['artifacts_qualified'] = qualifies(result)
        work.create_file('receipt.json', json.dumps(result, indent=2).encode(), maximum=65536)
    return result


if __name__ == '__main__':
    if len(sys.argv) == 12 and sys.argv[1] in ('--worker', '--serial-worker', '--actions-worker',
                                            '--task-input-worker', '--mailbox-input-worker'):
        variant = {'--worker': program.DEFAULT_VARIANT, '--serial-worker': program.SERIAL_COMPLETION,
                   '--actions-worker': program.SERIAL_ACTIONS,
                   '--task-input-worker': program.TASK_INPUT_DIAGNOSTIC,
                   '--mailbox-input-worker': program.MAILBOX_INPUT_DIAGNOSTIC}[sys.argv[1]]
        worker(sys.argv[2:-1], sys.argv[-1], variant=variant)
    elif len(sys.argv) == 11 and sys.argv[1] in ('--serial-completion', '--serial-actions',
                                              '--task-input-diagnostic', '--mailbox-input-diagnostic'):
        variant = {'--serial-completion': program.SERIAL_COMPLETION, '--serial-actions': program.SERIAL_ACTIONS,
                   '--task-input-diagnostic': program.TASK_INPUT_DIAGNOSTIC,
                   '--mailbox-input-diagnostic': program.MAILBOX_INPUT_DIAGNOSTIC}[sys.argv[1]]
        result = probe(sys.argv[2:], variant=variant)
        print(json.dumps(result, indent=2))
        raise SystemExit(0 if result['artifacts_qualified'] else 1)
    elif len(sys.argv) == 10:
        result = probe(sys.argv[1:]); print(json.dumps(result, indent=2))
        raise SystemExit(0 if result['artifacts_qualified'] else 1)
    else: raise store.Refused('three metadata, five prepared source directories and trusted canary required')
