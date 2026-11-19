#!/usr/bin/env python3
"""Re-derive the R0738 administrative populations from authored Rust sources.

This is a bounded lexical diagnostic, not a guard/liveness judgement. The
canonical historical decision owns those authored judgements and native limits.
Uses census_admission_paths.py for API-only potential free-function reach.
"""
import ast
import json
from pathlib import Path
import re
import sys
import subprocess

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / '.githooks'))
sys.path.insert(0, str(ROOT / 'scripts'))
from check_source_reviews import GitSources, git
import census_admission_paths as api
from pg_preparation_profiles_inputs import output_path

IMPLEMENTATION = 'REASONBRAID-REPAIR-0738'
EFFECT = 'crates/reasonbraid-core/src/authority/effect.rs'
AUTHORITY = 'crates/reasonbraid-server/src/authority/'
WRITER = re.compile(r'pub\(crate\)\s+async\s+fn\s+(\w+_in_one_transaction)\s*\(')


def operation_kinds(text):
    code = api.code_text(text)
    implementations = list(re.finditer(r'\bimpl\s+AdministrativeOperation\s*\{', code))
    if len(implementations) != 1:
        raise ValueError('one authored AdministrativeOperation implementation required')
    start = code.index('{', implementations[0].start())
    end, depth = start + 1, 1
    while end < len(code) and depth:
        depth += (code[end] == '{') - (code[end] == '}')
        end += 1
    if depth:
        raise ValueError('balanced authored operation implementation required')
    records = re.findall(r'pub const KINDS:\s*\[&\x27static str;\s*(\d+)\]\s*=\s*\[(.*?)\];',
                         text[start + 1:end - 1], re.S)
    if len(records) != 1:
        raise ValueError('one literal operation vocabulary required')
    extent, body = records[0]
    kinds = ast.literal_eval('[' + body + ']')
    if (len(kinds) != int(extent) or not kinds
            or any(type(kind) is not str or not re.fullmatch(r'[a-z][a-z0-9_]*', kind) for kind in kinds)
            or len(set(kinds)) != len(kinds)):
        raise ValueError('exact unique literal operation vocabulary required')
    return kinds


def populations(view):
    kinds = operation_kinds(view.read(EFFECT).decode())
    writers = {}
    for name in sorted(view.paths):
        if not name.startswith(AUTHORITY) or not name.endswith('.rs'):
            continue
        code = api.code_text(view.read(name).decode())
        if not re.search(r'\bAdministrativeOperation\s*::', code):
            continue
        for writer in WRITER.findall(code):
            if writer in writers:
                raise ValueError('unambiguous direct writer names required')
            writers[writer] = name
    if not writers:
        raise ValueError('authored administrative writers required')
    text = view.read(api.SOURCE).decode()
    sources = api.api_sources(text, lambda name: view.read(name).decode() if name in view.paths else None)
    graph = api.api_graph(sources)
    registered = api.classify(text, sources)
    routes = {}
    for row in registered:
        closure, bodies = api.api_reachable(row['handler'], sources, graph)
        calls = {call.split('::')[-1] for function in closure for call in api.function_calls(bodies[function])}
        reached = sorted(calls & set(writers))
        if reached:
            if row['route'] in routes:
                raise ValueError('unique administrative route registration required')
            routes[row['route']] = reached
    if set(writers) != {writer for reached in routes.values() for writer in reached}:
        raise ValueError('every selected writer needs an API-local caller witness')
    return {'operation_kinds': kinds, 'writers': dict(sorted(writers.items())),
            'routes': dict(sorted(routes.items())), 'registered_http_routes': len(registered),
            'limits': 'Separate source-derived populations; no operation-to-writer dataflow proof, '
                      'guard/qualification inference or native runtime result. API-local lexical potential reach; '
                      'external services matched by terminal name, without Rust callable binding.'}


def main():
    if len(sys.argv) != 2:
        print('usage: admin_writer_populations.py target/FRESH/populations.json', file=sys.stderr)
        return 2
    try:
        output = output_path(ROOT, Path(sys.argv[1]))
        revisions = git(ROOT, 'log', '--format=%H', f'--grep=^{IMPLEMENTATION} ', 'HEAD').decode().splitlines()
        if len(revisions) != 1:
            raise ValueError('one available authored implementation required')
        result = {'source_revision': revisions[0], **populations(GitSources(ROOT, revisions[0]))}
        with output.open('x') as stream:
            json.dump(result, stream, indent=2)
            stream.write('\n')
        print('Administrative populations regenerated; canonical decision owns historical judgements; no runtime qualification.')
    except (OSError, ValueError, SyntaxError, subprocess.SubprocessError) as error:
        print(f'administrative population regeneration refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
