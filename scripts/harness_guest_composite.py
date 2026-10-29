"""Fixed-profile private guest artifact encoding; physical guest proof is separate.

All eight original input descriptors are fully pinned before creating outputs.
Serial trusted workers own cooperative cancellation and the outer monitored guard.
"""

from contextlib import ExitStack
import hashlib
import os
from types import MappingProxyType
import zlib

import harness_guest_placement as placement
import harness_guest_program as program
import harness_guest_sources as sources
import harness_gzip_encoder as gzip_encoder
import harness_gzip_stream as gzip
import harness_newc_stream as newc
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_tar_to_newc import guard
from harness_runtime_profile import metadata_stamp

PINS = MappingProxyType({
    'base': sources.BASE_RAW,
    'root': (8727472, 'b22f05ab4d52ef266333e2b01f04a3b5fd6dd95985c1b07b59d7cc2616fce5c2'),
    'e2fsprogs.apk': (484628, '411b8898d37db148d1e4587f876bf9fd050fc71721ff56e3747778213d593de2'),
    'e2fsprogs-libs.apk': (600372, 'accfed00fcefc5a3431e1c10612583b4c0c30368ce648b00ea01f2e82900eb47'),
    'libcom_err.apk': (67972, '02ec7bdf12e8c93260a7bd0d574c328bad6e732eb705b6e6d4e10ffe3ec6c999'),
    'codex': (401687156, 'a31f709b627d494a2415dd58d95c5a2a729fcf99ec829ae4dd46d2a0892c341e'),
    'kernel': (10387968, 'e45e1f6083d1ed45db6647b422e32b6ae6dc54de7b8190b7b97744fb293412e3'),
    'drivers': (17743872, '32a189d5e4ae4417cf65bfcc91d2cc8ffdf5957fbbc1f055b037861c595b7328'),
})
GENERATED_NAMES = {'generated-parents': 'parents.cpio', 'generated-controls': 'controls.cpio'}
COMPRESSED_MAX = gzip.MAX_COMPRESSED
DISK_BYTES = 1024 * 1024 * 1024
OUTPUT_FILES = 6


def bound_program(value):
    """Reconstruct trusted templates; mutated attributes cannot become authority."""
    if type(value) is not program.Program:
        raise store.Refused('fixed generated guest Program required')
    try:
        expected = program.Program(value.bodies['probe/input.txt'],
                                   value.bodies['probe/private-relative'].decode('ascii'),
                                   profile=program.PROFILE_ID, variant=value.variant)
        if (value.entries != expected.entries or dict(value.bodies) != dict(expected.bodies)
                or dict(value.hashes) != dict(expected.hashes)):
            raise store.Refused('generated program differs from fixed trusted content')
    except (KeyError, TypeError, AttributeError, UnicodeError) as error:
        raise store.Refused('bounded trusted generated content required') from error
    return expected


def geometry(layers, value):
    value = bound_program(value)
    plan = placement.Placement(layers, value.entries, profile=program.PROFILE_ID)
    for label in placement.LAYERS[1:]:
        if plan.plans[label].encoded_bytes != PINS[label][0]:
            raise store.Refused('prepared archive pin differs from metadata geometry')
    expanded = sum(PINS[label][0] for label in placement.LAYERS)
    generated = sum(plan.plans[label].encoded_bytes for label in GENERATED_NAMES)
    expanded += generated
    if not gzip.integer(expanded, 1, gzip.MAX_EXPANDED - 1):
        raise store.Refused('bounded composite expansion required')
    maximum = COMPRESSED_MAX + DISK_BYTES + PINS['kernel'][0] + PINS['drivers'][0] + generated
    return value, plan, expanded, maximum


def emit_generated(files, label, plan, value, *, deadline, cancel):
    name = GENERATED_NAMES[label]
    with files.file(name, maximum=plan.encoded_bytes) as output:
        emitter = newc.Emitter(plan, output, deadline=deadline, cancel=cancel)
        while True:
            entry = emitter.next_entry()
            if entry is None:
                break
            if entry.kind == 'file':
                body = value.bodies[entry.name]
                if len(body) != entry.size or hashlib.sha256(body).hexdigest() != value.hashes[entry.name]:
                    raise store.Refused('generated body differs from bound metadata/hash')
                for offset in range(0, len(body), sources.CHUNK):
                    emitter.write_body(body[offset:offset + sources.CHUNK])
        emitter.finish()
        # Hash the finite emitted representation without moving the Writer cursor.
        output.check()
        digest, count = hashlib.sha256(), 0
        while count < output.count:
            guard(deadline, cancel)
            data = os.pread(output.fd, min(sources.CHUNK, output.count - count), count)
            if not data:
                raise store.Refused('generated private readback truncated')
            digest.update(data); count += len(data)
        output.check()
        expected = count, digest.hexdigest()
    return expected, emitter.receipt()


def consume(source, sink):
    while True:
        data = source.read(sources.CHUNK)
        if not data:
            break
        sink(data)
    source.verify()


def assemble(files, locations, layers, value, *, deadline, cancel):
    guard(deadline, cancel)
    value, plan, expanded, maximum = geometry(layers, value)
    if (not isinstance(files, PreparedFiles) or files.entries or files.reserved
            or files.maximum_files != OUTPUT_FILES or files.maximum_logical_bytes != maximum
            or type(locations) is not dict or set(locations) != set(PINS)):
        raise store.Refused('exact empty composite reservation and input locations required')
    for label, item in locations.items():
        if type(item) is not tuple or len(item) != 2 or not isinstance(item[0], store.Directory) or not item[0].private:
            raise store.Refused('held private fixed input directory/name required')
        store.component(item[1])
    emissions, extents = {}, []
    with ExitStack() as stack:
        held = {label: stack.enter_context(sources.PreparedSource(directory, name, PINS[label],
                        deadline=deadline, cancel=cancel)) for label, (directory, name) in locations.items()}
        for label in GENERATED_NAMES:
            expected, emissions[label] = emit_generated(files, label, plan.plans[label], value,
                                                        deadline=deadline, cancel=cancel)
            held[label] = stack.enter_context(sources.PreparedSource(files.directory, GENERATED_NAMES[label], expected,
                                                                     deadline=deadline, cancel=cancel))
        order = tuple(plan.entries)
        offset = 0
        for label in order:
            source = held[label]
            extents.append({'layer': label, 'offset': offset, 'bytes': source.size, 'sha256': source.digest})
            offset += source.size
        if offset != expanded:
            raise store.Refused('composite exact extent disagreement')

        def checkpoint():
            guard(deadline, cancel)
            for label in order:
                source = held[label]
                source.check()
                if not source.verified or source.count != source.size:
                    raise store.Refused('all consumed archive pins required before gzip footer')

        with files.file('initramfs.gz', maximum=COMPRESSED_MAX) as output:
            encoder = gzip_encoder.Encoder(output, expanded_bytes=expanded, maximum_compressed_bytes=COMPRESSED_MAX,
                                            verify_input=checkpoint, deadline=deadline, cancel=cancel)
            for label in order:
                consume(held[label], encoder.write)
            encoder.finish()
        copies = {}
        for label, name in (('kernel', 'kernel'), ('drivers', 'drivers.squashfs')):
            with files.file(name, maximum=PINS[label][0]) as output:
                consume(held[label], output.write)
                guard(deadline, cancel); output.check()
            copies[label] = held[label].receipt()
        guard(deadline, cancel)
        with files.file('disk.raw', maximum=DISK_BYTES) as output:
            output.truncate_sparse(DISK_BYTES)
            guard(deadline, cancel); output.check()
        # Every input remains held/checkable until the complete serial unit ends.
        for source in held.values():
            source.check()
        inputs = {label: source.receipt() for label, source in held.items()}
    return {'scope': 'fixed-profile-private-composite-encoding', 'profile': program.PROFILE_ID,
            'program': value.receipt(), 'placement': plan.receipt(), 'expanded_bytes': expanded,
            'extents': extents, 'generated': emissions, 'sources': inputs, 'copies': copies,
            'gzip': encoder.receipt(), 'storage': files.receipt(), 'base_reencoded': False,
            'composite_encoded': True, 'artifact_qualified': False, 'image_qualified': False,
            'launch_qualified': False, 'vm_children': 0, 'provider_calls': 0}


def extent_contract(extents):
    if type(extents) is not list or len(extents) != 8:
        raise store.Refused('eight exact composite extents required')
    offset = 0
    order = tuple(placement.LAYERS[:-1]) + ('generated-parents', 'codex', 'generated-controls')
    for label, item in zip(order, extents):
        if (type(item) is not dict or set(item) != {'layer', 'offset', 'bytes', 'sha256'}
                or item['layer'] != label or type(item['offset']) is not int or item['offset'] != offset
                or not sources.pin((item['bytes'], item['sha256']))
                or (label in PINS and (item['bytes'], item['sha256']) != PINS[label])):
            raise store.Refused('composite extent fields/order/source pin refused')
        offset += item['bytes']
    if not 0 < offset < gzip.MAX_EXPANDED:
        raise store.Refused('composite extent ceiling refused')
    return offset


def public_readback(source, extents, *, deadline, cancel):
    """Independent public zlib gzip-wrapper decode; hash every full archive extent.

    Does not use Encoder or the private gzip Reader, nor infer physical extraction.
    Supplied generated extent pins must separately match the trusted program.
    """
    expected = extent_contract(extents)
    if (not isinstance(source, sources.PreparedSource) or source.count or source.verified
            or not 20 <= source.size <= COMPRESSED_MAX):
        raise store.Refused('fresh bounded private compressed source required')
    decoder, pending = zlib.decompressobj(31), b''
    index, total, part = 0, 0, 0
    hashes = [hashlib.sha256() for _ in extents]
    full_hash = hashlib.sha256()
    crc32 = 0
    maximum_output = 0
    try:
        while not decoder.eof:
            guard(deadline, cancel)
            if not pending:
                pending = source.read(sources.CHUNK)
            incoming = pending
            data = decoder.decompress(incoming, max_length=min(sources.CHUNK, expected + 1 - total))
            pending = decoder.unused_data if decoder.eof else decoder.unconsumed_tail
            maximum_output = max(maximum_output, len(data))
            if total + len(data) > expected:
                raise store.Refused('public composite expansion exceeds exact extent')
            full_hash.update(data)
            crc32 = zlib.crc32(data, crc32)
            position = 0
            while position < len(data):
                if index >= len(extents):
                    raise store.Refused('public composite extent overflow')
                count = min(len(data) - position, extents[index]['bytes'] - part)
                hashes[index].update(data[position:position + count])
                position += count; total += count; part += count
                if part == extents[index]['bytes']:
                    if hashes[index].hexdigest() != extents[index]['sha256']:
                        raise store.Refused('public decoded archive extent pin differs')
                    index += 1; part = 0
            if not decoder.eof and not data and pending == incoming:
                raise store.Refused('public composite gzip truncated or stalled')
        if pending or source.count != source.size or total != expected or index != len(extents) or part:
            raise store.Refused('single exact public gzip member and complete extents required')
        source.verify(); guard(deadline, cancel)
    except zlib.error as error:
        raise store.Refused('public composite gzip CRC/framing refused') from error
    return {'scope': 'public-zlib-single-gzip-composite-readback', 'decoded_bytes': total,
            'decoded_sha256': full_hash.hexdigest(),
            'decoded_crc32': crc32,
            'extent_sha256': [digest.hexdigest() for digest in hashes], 'all_extent_pins_verified': True,
            'members': 1, 'maximum_output_chunk': maximum_output, 'compressed_source': source.receipt(),
            'image_qualified': False, 'launch_qualified': False}


def sparse_readback(directory, *, deadline, cancel):
    """Full finite zero readback of the fresh disk; allocated blocks are observed."""
    guard(deadline, cancel); directory.check()
    fd = os.open('disk.raw', os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC, dir_fd=directory.fd)
    try:
        metadata = store.validate(fd, directory.device, directory=False, private=True)
        if metadata.st_size != DISK_BYTES:
            raise store.Refused('exact private disk logical length required')
        stamp, count, digest = metadata_stamp(metadata), 0, hashlib.sha256()
        zero = b'\0' * sources.CHUNK
        while count < DISK_BYTES:
            guard(deadline, cancel); directory.check()
            data = os.pread(fd, min(sources.CHUNK, DISK_BYTES - count), count)
            if not data or data != zero[:len(data)]:
                raise store.Refused('complete private zero disk readback required')
            digest.update(data); count += len(data)
            if metadata_stamp(store.validate(fd, directory.device, directory=False, private=True)) != stamp:
                raise store.Refused('private disk changed during readback')
        if os.pread(fd, 1, count):
            raise store.Refused('private disk grew during readback')
        guard(deadline, cancel)
        return {'scope': 'full-private-zero-disk-readback', 'logical_bytes': count,
                'sha256': digest.hexdigest(), 'allocated_file_blocks_bytes': metadata.st_blocks * 512,
                'all_bytes_zero': True, 'maximum_read_bytes': min(sources.CHUNK, count),
                'physical_volume_limit': None, 'image_qualified': False, 'launch_qualified': False}
    finally:
        os.close(fd)
