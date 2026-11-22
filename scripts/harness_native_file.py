"""Fixed built native file owner; no compilation or caller-selected loader path."""
import functools
import hashlib
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import platform
import re
import stat
import sys
import sysconfig
import harness_private_store as store

ROOT = Path(__file__).resolve().parents[1]
MODULE = '_reasonbraid_owned_fd'
INPUTS = ('scripts/harness_native_owned_fd.c', 'scripts/build_native_owned_files.py',
          'scripts/harness_native_file.py', 'scripts/project_env.py',
          'scripts/harness_owned_child.py', 'scripts/harness_private_store.py')


def regular(root, path, maximum):
    current = root
    for part in path.relative_to(root).parts:
        current /= part
        info = current.lstat()
        if (stat.S_ISLNK(info.st_mode) or info.st_dev != root.stat().st_dev
                or info.st_uid != os.geteuid() or info.st_mode & 0o022
                or current != path and (not stat.S_ISDIR(info.st_mode)
                                         or os.path.lexists(current / '.git'))):
            raise ValueError('owned same-volume native input required')
    if not stat.S_ISREG(info.st_mode) or info.st_nlink != 1 or not 0 < info.st_size <= maximum:
        raise ValueError('bounded regular native input required')
    relative = path.parent.relative_to(root).as_posix()
    with store.Directory.root(root) as original, original.walk(relative) as parent:
        parent.check()
        with path.open('rb') as source:
            held = os.fstat(source.fileno())
            store.no_extended_acl(source.fileno())
            if (held.st_dev, held.st_ino) != (info.st_dev, info.st_ino):
                raise ValueError('same native input required')
            raw = source.read(maximum + 1)
        parent.check()
    after = path.lstat()
    fields = lambda row: (row.st_dev, row.st_ino, row.st_size, row.st_mtime_ns, row.st_ctime_ns)
    if fields(info) != fields(after) or len(raw) != info.st_size:
        raise ValueError('native input changed during inspection')
    return raw


def identity(root=ROOT):
    if sys.implementation.name != 'cpython' or sys.platform not in ('darwin', 'linux'):
        raise ValueError('native file owner requires qualified CPython on Unix')
    abi = str(sysconfig.get_config_var('SOABI')) + '-' + platform.machine()
    suffix = sysconfig.get_config_var('EXT_SUFFIX')
    if not re.fullmatch(r'[A-Za-z0-9_.-]+', abi) or not isinstance(suffix, str) or not re.fullmatch(r'\.[A-Za-z0-9_.-]+', suffix):
        raise ValueError('fixed interpreter ABI required')
    digest = hashlib.sha256()
    for name in INPUTS:
        raw = regular(root, root / name, 256 * 1024)
        digest.update(name.encode() + b'\0')
        digest.update(len(raw).to_bytes(8, 'big'))
        digest.update(raw)
    key = digest.hexdigest()
    directory = root / 'target/native-owned-files' / abi / key
    return key, abi, directory / (MODULE + suffix)


def artifact(root=ROOT):
    key, abi, path = identity(root)
    raw = regular(root, path, 1024 * 1024)
    def unique(pairs):
        result = {}
        for name, value in pairs:
            if name in result:
                raise ValueError('duplicate native build field')
            result[name] = value
        return result
    record = json.loads(regular(root, path.parent / 'build.json', 8192), object_pairs_hook=unique)
    wanted = {'version': 1, 'source_id': key, 'abi': abi,
              'bytes': len(raw), 'sha256': hashlib.sha256(raw).hexdigest()}
    if (type(record) is not dict or set(record) != set(wanted)
            or type(record.get('version')) is not int or type(record.get('bytes')) is not int
            or record != wanted):
        raise ValueError('current native build identity required')
    return path


@functools.lru_cache(maxsize=1)
def _load(key):
    path = artifact()
    if identity()[0] != key:
        raise ValueError('same native source build required')
    spec = importlib.util.spec_from_file_location(MODULE, path)
    if spec is None or type(spec.loader) is not importlib.machinery.ExtensionFileLoader:
        raise ValueError('fixed native extension loader required')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    if type(module.ABI_VERSION) is not int or module.ABI_VERSION != 1:
        raise ValueError('fixed native owner ABI required')
    return module


def open_readonly_at(directory_fd, name):
    """Native owner or original failure; a borrowed number grants no use authority."""
    return _load(identity()[0]).open_readonly_at(directory_fd, name)
