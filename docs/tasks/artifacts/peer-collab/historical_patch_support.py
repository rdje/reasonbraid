"""Source-only historical patch primitives; all outputs stay under target.

No temporary Git repository or index is created. Standalone Git operations are
kept outside the parent repository's discovery boundary.
"""
import ast
import os
from pathlib import Path
import re
import subprocess
import sys


def environment(ceiling):
    result = {key: value for key, value in os.environ.items() if not key.startswith('GIT_')}
    result.update(GIT_CEILING_DIRECTORIES=str(ceiling), GIT_CONFIG_GLOBAL='/dev/null',
                  GIT_CONFIG_NOSYSTEM='1', GIT_NO_REPLACE_OBJECTS='1', LC_ALL='C')
    return result


def target_file(root, name):
    relative = Path(name)
    if (not name or relative.as_posix() != name or relative.is_absolute()
            or '..' in relative.parts or '\\' in str(name)):
        raise ValueError('relative source-image path required')
    path = root / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    return path


def patch_from_sources(work, name, before, after, *, blank_context=False):
    """Render the diff from authored source images, never from a patch archive."""
    for directory, raw in [('before', before), ('after', after)]:
        target_file(work / directory, name).write_bytes(raw)
    command = ['git', '-c', 'core.attributesFile=/dev/null', '-c', 'diff.algorithm=myers',
               'diff', '--no-index', '--no-ext-diff', '--no-textconv', '--no-color',
               '--no-renames', '--abbrev=8', 'before/' + name, 'after/' + name]
    result = subprocess.run(command, cwd=work, env=environment(work), capture_output=True, timeout=30)
    (work / 'diff.stderr.log').write_bytes(result.stderr)
    if result.returncode != 1 or result.stderr:
        raise ValueError(f'one completed source diff required (native {result.returncode})')
    lines = []
    for line in result.stdout.splitlines(keepends=True):
        if line.startswith((b'diff --git ', b'--- ', b'+++ ')):
            line = line.replace(b'a/before/', b'a/').replace(b'b/after/', b'b/')
        lines.append(line)
    raw = b''.join(lines)
    if raw.count(b'diff --git ') != 1 or not raw.startswith(f'diff --git a/{name} b/{name}\n'.encode()):
        raise ValueError('one exact source-image diff target required')
    published = b''.join(b'\n' if blank_context and line == b' \n' else line
                         for line in raw.splitlines(keepends=True))
    return raw, published


def apply_roundtrip(work, name, before, after, patch):
    """Six standalone check/apply/reverse/reapply commands plus exact bytes."""
    target = target_file(work / 'mechanics', name)
    target.write_bytes(before)
    operations = []
    directory = work / 'mechanics'
    for index, flags in enumerate([['--check'], [], ['--reverse', '--check'],
                                   ['--reverse'], ['--check'], []]):
        command = ['git', 'apply', *flags, os.path.relpath(patch, directory)]
        result = subprocess.run(command, cwd=directory, env=environment(work),
                                capture_output=True, timeout=30)
        (work / f'mechanics-{index}.stdout.log').write_bytes(result.stdout)
        (work / f'mechanics-{index}.stderr.log').write_bytes(result.stderr)
        operations.append({'command': command, 'returncode': result.returncode})
        if result.returncode != 0:
            raise ValueError(f'standalone patch mechanics refused at operation {index}')
        expected = before if index in (0, 3, 4) else after
        if target.read_bytes() != expected:
            raise ValueError(f'patch mechanics source identity failed at operation {index}')
    return operations


def tree_patch_from_sources(work, before, after, *, blank_context=False):
    """Derive a multi-file diff, including authored file creation/removal."""
    for directory, sources in [('before', before), ('after', after)]:
        (work / directory).mkdir()
        for name, raw in sources.items():
            target_file(work / directory, name).write_bytes(raw)
    command = ['git', '-c', 'core.attributesFile=/dev/null', '-c', 'diff.algorithm=myers',
               'diff', '--no-index', '--no-ext-diff', '--no-textconv', '--no-color',
               '--no-renames', '--abbrev=8', 'before', 'after']
    result = subprocess.run(command, cwd=work, env=environment(work), capture_output=True, timeout=30)
    (work / 'diff.stderr.log').write_bytes(result.stderr)
    if result.returncode != 1 or result.stderr:
        raise ValueError(f'one completed source-tree diff required (native {result.returncode})')
    lines = []
    for line in result.stdout.splitlines(keepends=True):
        if line.startswith((b'diff --git ', b'--- ', b'+++ ')):
            for prefix in (b'a/before/', b'b/before/', b'a/after/', b'b/after/'):
                line = line.replace(prefix, prefix[:2])
        lines.append(line)
    raw = b''.join(lines)
    targets = re.findall(rb'^diff --git a/(.+?) b/(.+?)$', raw, re.M)
    changed = {name.encode() for name in before.keys() | after.keys()
               if before.get(name) != after.get(name)}
    if not changed or len(targets) != len(changed) or set(targets) != {(name, name) for name in changed}:
        raise ValueError('exact changed source-tree targets required')
    published = b''.join(b'\n' if blank_context and line == b' \n' else line
                         for line in raw.splitlines(keepends=True))
    return raw, published


def tree_apply_roundtrip(work, before, after, patch):
    """Check complete source extents and bytes at all six standalone states."""
    directory = work / 'mechanics'
    directory.mkdir()
    for name, raw in before.items():
        target_file(directory, name).write_bytes(raw)
    operations = []
    for index, flags in enumerate([['--check'], [], ['--reverse', '--check'],
                                   ['--reverse'], ['--check'], []]):
        command = ['git', 'apply', *flags, os.path.relpath(patch, directory)]
        result = subprocess.run(command, cwd=directory, env=environment(work),
                                capture_output=True, timeout=30)
        (work / f'mechanics-{index}.stdout.log').write_bytes(result.stdout)
        (work / f'mechanics-{index}.stderr.log').write_bytes(result.stderr)
        operations.append({'command': command, 'returncode': result.returncode})
        if result.returncode != 0:
            raise ValueError(f'standalone source-tree mechanics refused at operation {index}')
        expected = before if index in (0, 3, 4) else after
        paths = list(directory.rglob('*'))
        if any(path.is_symlink() for path in paths):
            raise ValueError('regular source-tree files required')
        actual = {path.relative_to(directory).as_posix(): path.read_bytes()
                  for path in paths if path.is_file()}
        if actual != expected:
            raise ValueError(f'complete source-tree identity failed at operation {index}')
    return operations


def python_sources(view, root, *, file_roots=()):
    """Flat imports plus explicitly reviewed file-loader roots; no execution."""
    sources, pending = {}, [root, *file_roots]
    while pending:
        name = pending.pop()
        if name in sources:
            continue
        raw = view.read(name)
        sources[name] = raw
        for node in ast.walk(ast.parse(raw)):
            modules = []
            if isinstance(node, ast.Import):
                modules = [item.name for item in node.names]
            elif isinstance(node, ast.ImportFrom):
                if node.level:
                    raise ValueError('historical relative imports require a source recipe')
                modules = [node.module]
            for module in modules:
                head = module.split('.')[0]
                local = 'scripts/' + head + '.py'
                if local in view.paths:
                    if module != head:
                        raise ValueError('historical local package requires a source recipe')
                    pending.append(local)
                elif head not in sys.stdlib_module_names:
                    raise ValueError(f'historical Python dependency unavailable: {module}')
    return sources


def run_unittest(root, image, log_prefix):
    command = [sys.executable, '-B', '-m', 'unittest', 'discover', '-s', 'scripts/tests',
               '-p', 'test_recruitment_census.py', '-v']
    with Path(str(log_prefix) + '.stdout.log').open('xb') as stdout, \
            Path(str(log_prefix) + '.stderr.log').open('xb') as stderr:
        result = subprocess.run(command, cwd=image, env=environment(image.parent),
                                stdout=stdout, stderr=stderr, timeout=120)
    # Persist repository-relative paths, never this checkout's absolute name.
    return {'command': ['python3', *command[1:]], 'cwd': image.relative_to(root).as_posix(),
            'returncode': result.returncode,
            'stdout': Path(str(log_prefix) + '.stdout.log').relative_to(root).as_posix(),
            'stderr': Path(str(log_prefix) + '.stderr.log').relative_to(root).as_posix()}
