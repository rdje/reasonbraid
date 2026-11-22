"""Fixed built native owners; no compilation or caller-selected loader path."""
from contextlib import closing, contextmanager
import atexit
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
import threading
import harness_private_store as store

ROOT = Path(__file__).resolve().parents[1]
MODULE = '_reasonbraid_owned_fd'
INPUTS = ('scripts/harness_native_owned_fd.c', 'scripts/build_native_owned_files.py',
          'scripts/harness_native_file.py', 'scripts/project_env.py',
          'scripts/harness_owned_child.py', 'scripts/harness_private_store.py')

_LOAD_LOCK = threading.RLock()
_IMAGE = None
_IMAGE_SOURCE = None
_IMAGE_RECORD = None
_DIRECTORY_MODULE = None
_MODULE = None


def _close_image():
    if _IMAGE is not None:
        _IMAGE.close()


atexit.register(_close_image)


def _directory_paths(root, parent):
    try:
        root.relative_to(ROOT)
        parent.relative_to(root)
        relative = parent.relative_to(ROOT)
    except ValueError as error:
        raise ValueError('repository-local native inputs required') from error
    paths = [ROOT]
    for part in relative.parts:
        paths.append(paths[-1] / store.component(part))
    return paths


def _check_directory(owner, path):
    held = store.validate(owner.fileno(), ROOT.stat().st_dev, directory=True, private=False)
    relative = '' if path == ROOT else path.relative_to(ROOT).as_posix()
    store.no_nested_git(owner.fileno(), relative)
    named = path.lstat()
    if stat.S_ISLNK(named.st_mode) or (held.st_dev, held.st_ino) != (named.st_dev, named.st_ino):
        raise ValueError('same named native input directory required')


def _close_directory_owner(owner):
    owner.close()


@contextmanager
def _directory_scope(root, parent, *, bootstrap):
    module = _DIRECTORY_MODULE
    if module is None:
        if bootstrap:
            # Only the private image bootstrap uses structural/file checks here.
            # It repeats all directory/ACL checks with native owners before use.
            yield
        else:
            # Public build/cache inspection keeps its original full validation.
            # The canonical build recipe runs in its own pre-child interpreter.
            relative = parent.relative_to(root).as_posix()
            with store.Directory.root(root) as original:
                if relative == '.':
                    original.check()
                    yield
                    original.check()
                else:
                    with original.walk(relative) as held:
                        held.check()
                        yield
                        held.check()
        return
    paths = _directory_paths(root, parent)
    with closing(module.open_directory_path(str(paths[0]))) as anchor:
        owners = [(anchor, paths[0])]
        primary = None
        try:
            _check_directory(anchor, paths[0])
            for path in paths[1:]:
                owner = module.open_directory_path(str(path))
                owners.append((owner, path))
                _check_directory(owner, path)
            yield
            for owner, path in owners:
                _check_directory(owner, path)
        except BaseException as error:
            primary = error
        finally:
            errors = [] if primary is None else [primary]
            for owner, _path in reversed(owners):
                try:
                    _close_directory_owner(owner)
                except BaseException as error:
                    errors.append(error)
            # Drain every native owner while retaining the original failures.
            # The anchor's outer close is then idempotent, with no syscall retry.
            if len(errors) == 1:
                raise errors[0]
            if errors:
                raise BaseExceptionGroup('native validation and cleanup failed', errors) from None


def _file_info(root, path, maximum):
    device = ROOT.stat().st_dev
    for parent in _directory_paths(root, path.parent):
        info = parent.lstat()
        if (not stat.S_ISDIR(info.st_mode) or info.st_dev != device
                or info.st_uid != os.geteuid() or info.st_mode & 0o022
                or parent != ROOT and os.path.lexists(parent / '.git')):
            raise ValueError('owned same-volume native input directory required')
    info = path.lstat()
    if (not stat.S_ISREG(info.st_mode) or info.st_dev != device
            or info.st_uid != os.geteuid() or info.st_mode & 0o022
            or info.st_nlink != 1 or not 0 < info.st_size <= maximum):
        raise ValueError('bounded owned regular native input required')
    return info


def _regular(root, path, maximum, *, bootstrap):
    info = _file_info(root, path, maximum)
    with _directory_scope(root, path.parent, bootstrap=bootstrap):
        with path.open('rb') as source:
            held = store.validate(source.fileno(), ROOT.stat().st_dev, directory=False, private=False)
            if (held.st_dev, held.st_ino) != (info.st_dev, info.st_ino):
                raise ValueError('same native input required')
            raw = source.read(maximum + 1)
        after = path.lstat()
        fields = lambda row: (row.st_dev, row.st_ino, row.st_size, row.st_mtime_ns, row.st_ctime_ns)
        if fields(info) != fields(after) or len(raw) != info.st_size:
            raise ValueError('native input changed during inspection')
    return raw


def regular(root, path, maximum):
    return _regular(root, path, maximum, bootstrap=False)


def _identity(root=ROOT, *, bootstrap):
    if sys.implementation.name != 'cpython' or sys.platform not in ('darwin', 'linux'):
        raise ValueError('native file owner requires qualified CPython on Unix')
    abi = str(sysconfig.get_config_var('SOABI')) + '-' + platform.machine()
    suffix = sysconfig.get_config_var('EXT_SUFFIX')
    if not re.fullmatch(r'[A-Za-z0-9_.-]+', abi) or not isinstance(suffix, str) or not re.fullmatch(r'\.[A-Za-z0-9_.-]+', suffix):
        raise ValueError('fixed interpreter ABI required')
    digest = hashlib.sha256()
    for name in INPUTS:
        raw = _regular(root, root / name, 256 * 1024, bootstrap=bootstrap)
        digest.update(name.encode() + b'\0')
        digest.update(len(raw).to_bytes(8, 'big'))
        digest.update(raw)
    key = digest.hexdigest()
    directory = root / 'target/native-owned-files' / abi / key
    return key, abi, directory / (MODULE + suffix)


def identity(root=ROOT):
    return _identity(root, bootstrap=False)


def _artifact(root=ROOT, *, bootstrap):
    key, abi, path = _identity(root, bootstrap=bootstrap)
    raw = _regular(root, path, 1024 * 1024, bootstrap=bootstrap)

    def unique(pairs):
        result = {}
        for name, value in pairs:
            if name in result:
                raise ValueError('duplicate native build field')
            result[name] = value
        return result

    record = json.loads(_regular(root, path.parent / 'build.json', 8192, bootstrap=bootstrap),
                        object_pairs_hook=unique)
    wanted = {'version': 1, 'source_id': key, 'abi': abi,
              'bytes': len(raw), 'sha256': hashlib.sha256(raw).hexdigest()}
    if (type(record) is not dict or set(record) != set(wanted)
            or type(record.get('version')) is not int or type(record.get('bytes')) is not int
            or record != wanted):
        raise ValueError('current native build identity required')
    return path, record


def artifact(root=ROOT):
    return _artifact(root, bootstrap=False)[0]


def _load(key):
    global _IMAGE, _IMAGE_SOURCE, _IMAGE_RECORD, _DIRECTORY_MODULE, _MODULE
    with _LOAD_LOCK:
        if _IMAGE_SOURCE is not None and _IMAGE_SOURCE != key:
            raise ValueError('native source changed in a running interpreter')
        if _MODULE is not None:
            return _MODULE
        path, record = _artifact(bootstrap=True)
        if record['source_id'] != key:
            raise ValueError('same native source build required')
        if _IMAGE is None:
            image = path.open('rb')
            try:
                held = store.validate(image.fileno(), ROOT.stat().st_dev, directory=False, private=False)
                named = _file_info(ROOT, path, 1024 * 1024)
                raw = image.read(1024 * 1024 + 1)
                if ((held.st_dev, held.st_ino) != (named.st_dev, named.st_ino)
                        or len(raw) != record['bytes']
                        or hashlib.sha256(raw).hexdigest() != record['sha256']):
                    raise ValueError('same verified held native image required')
                image.seek(0)
            except BaseException as primary:
                try:
                    image.close()
                except BaseException as cleanup:
                    raise BaseExceptionGroup('native image and cleanup failed', [primary, cleanup]) from None
                raise
            # Retain the actual image for the interpreter lifetime. The fixed
            # source binding and live FD prevent alias reuse for another image.
            _IMAGE, _IMAGE_SOURCE, _IMAGE_RECORD = image, key, record
        elif record != _IMAGE_RECORD:
            raise ValueError('same initial native image required')
        if _DIRECTORY_MODULE is None:
            spec = importlib.util.spec_from_file_location(MODULE, path)
            if spec is None or type(spec.loader) is not importlib.machinery.ExtensionFileLoader:
                raise ValueError('fixed native extension loader required')
            alias = '/dev/fd/' + str(_IMAGE.fileno())
            spec.loader = importlib.machinery.ExtensionFileLoader(MODULE, alias)
            spec.origin = alias
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            if type(module.ABI_VERSION) is not int or module.ABI_VERSION != 2:
                raise ValueError('fixed native owner ABI required')
            _DIRECTORY_MODULE = module
        # Native directory owners are now available. Repeat the complete source,
        # ABI, output, parent-directory and ACL checks before exposing acquisition.
        checked_path, checked_record = _artifact(bootstrap=False)
        held = store.validate(_IMAGE.fileno(), ROOT.stat().st_dev, directory=False, private=False)
        named = checked_path.lstat()
        if (checked_path != path or checked_record != _IMAGE_RECORD
                or (held.st_dev, held.st_ino) != (named.st_dev, named.st_ino)):
            raise ValueError('same fully validated native image required')
        _MODULE = _DIRECTORY_MODULE
        return _MODULE


def open_readonly_at(directory_fd, name):
    """Native owner or original failure; a borrowed number grants no use authority."""
    return _load(_identity(bootstrap=True)[0]).open_readonly_at(directory_fd, name)
