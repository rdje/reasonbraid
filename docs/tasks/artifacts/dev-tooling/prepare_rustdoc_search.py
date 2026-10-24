"""Prepare the pinned upstream search-test integration in owned local evidence.

The normal documentation build does not need Node or this diagnostic adapter.
"""
import hashlib
import json
import os
from pathlib import Path
import stat
import urllib.request

ROOT = Path(__file__).resolve().parents[4]
BASE = ROOT / 'target/dev_tooling/docs_confirmation/browser_search'
SOURCE_URL = 'https://raw.githubusercontent.com/rust-lang/rust/1.98.0/src/tools/rustdoc-js/tester.js'
SOURCE_SHA256 = '427b891c0fdc2b90617a35ce4fe5abc95af8ced9c721b47dc5c251be81f92231'


def directory(path):
    current = ROOT
    for component in path.relative_to(ROOT).parts:
        current /= component
        current.mkdir(mode=0o700, exist_ok=True)
        info = current.lstat()
        if not stat.S_ISDIR(info.st_mode) or info.st_dev != ROOT.stat().st_dev:
            raise ValueError('diagnostic directory leaves the owned volume/type')
        if os.path.lexists(current / '.git'):
            raise ValueError('diagnostic directory crosses a Git boundary')


def regular(path):
    info = path.lstat()
    if not stat.S_ISREG(info.st_mode) or info.st_dev != ROOT.stat().st_dev:
        raise ValueError('diagnostic file leaves the owned volume/type')


def write_owned(path, data):
    if os.path.lexists(path):
        regular(path)
    pending = path.with_name(path.name + '.next')
    with pending.open('xb') as output:
        os.fchmod(output.fileno(), 0o600)
        output.write(data)
        output.flush()
        os.fsync(output.fileno())
    os.replace(pending, path)


def main():
    directory(BASE)
    source = BASE / 'rustdoc_tester_1.98.0.js'
    if os.path.lexists(source):
        regular(source)
        content = source.read_bytes()
    else:
        with urllib.request.urlopen(SOURCE_URL, timeout=20) as response:
            content = response.read(256 * 1024 + 1)
        if hashlib.sha256(content).hexdigest() != SOURCE_SHA256:
            raise ValueError('upstream helper hash does not match the reviewed pin')
        with source.open('xb') as output:
            os.fchmod(output.fileno(), 0o600)
            output.write(content)
    if hashlib.sha256(content).hexdigest() != SOURCE_SHA256:
        raise ValueError('cached upstream helper differs from the reviewed pin')
    suffix = b'\nmain(process.argv).catch(e => {'
    if content.count(suffix) != 1:
        raise ValueError('upstream CLI suffix changed')
    prefix = content.split(suffix)[0]
    needle = b'    return {\n        doSearch: async function'
    if prefix.count(needle) != 1:
        raise ValueError('upstream loader return shape changed')
    adapter = prefix.replace(needle, b'    return {\n'
                             b'        diagnosticDocSearch: docSearch,\n'
                             b'        diagnosticDocSearchClass: DocSearch,\n'
                             b'        doSearch: async function')
    adapter += b'\nmodule.exports = {loadSearchJS};\n'
    write_owned(BASE / 'upstream_adapter.js', adapter)
    record = {'source_url': SOURCE_URL, 'source_sha256': SOURCE_SHA256,
              'adapter_sha256': hashlib.sha256(adapter).hexdigest(),
              'changes': 'omit CLI execution suffix; expose loader and decoded object; search logic unchanged'}
    write_owned(BASE / 'adapter_identity.json', (json.dumps(record, indent=2) + '\n').encode())
    print('pinned upstream search adapter: OK')


if __name__ == '__main__':
    main()
