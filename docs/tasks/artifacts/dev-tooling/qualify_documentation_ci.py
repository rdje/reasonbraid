"""Exercise the extracted CI shell body with instrumented local tools.

This does not run Linux CI, install Rust/mdBook, or perform an artifact upload.
Ruby's standard YAML reader and the installed Python/Bash are read-only inputs.
"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / 'target/dev_tooling/documentation_ci'
WORKFLOW = ROOT / '.github/workflows/rust.yml'
BASELINE = '2a3b9cdc416f677958b34154c18bb090cdb5834c'


def identity(data):
    return {'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()}


def main():
    OUT.mkdir()
    source = WORKFLOW.read_bytes()
    previous = subprocess.check_output(['git', 'show', BASELINE + ':.github/workflows/rust.yml'], cwd=ROOT)
    assert source.split(b'  book:\n')[0] == previous.split(b'  book:\n')[0]
    parsed = subprocess.run(['ruby', '-rjson', '-ryaml', '-e',
                             'puts JSON.generate(YAML.safe_load(File.read(ARGV[0])))',
                             str(WORKFLOW)], capture_output=True, check=True)
    (OUT / 'workflow.json').write_bytes(parsed.stdout)
    workflow = json.loads(parsed.stdout)
    job = workflow['jobs']['book']
    assert job['runs-on'] == 'ubuntu-24.04' and job['timeout-minutes'] == 90
    checkout, build, upload = job['steps']
    assert checkout == {'uses': 'actions/checkout@v4', 'with': {'persist-credentials': False}}
    assert upload['uses'] == 'actions/upload-artifact@v4'
    assert set(upload) == {'name', 'uses', 'with'}, 'default successful-step condition required'
    assert upload['with'] == {'name': 'reasonbraid-documentation', 'path': 'docs/book/book/',
                              'include-hidden-files': True, 'if-no-files-found': 'error'}
    lines = build['run'].splitlines()
    assert lines[0] == "python3 -B scripts/ci_env.py --rust -- bash -euo pipefail <<'CHECKS'"
    assert lines[-1] == 'CHECKS'
    body = '\n'.join(lines[1:-1]) + '\n'
    (OUT / 'body.sh').write_text(body)
    subprocess.run(['bash', '-n', str(OUT / 'body.sh')], check=True)
    # The instrument checks semantic argv/order/PATH rather than matching the
    # body's whole text; exits distinguish installer/version/task failures.
    instrument = '''import json,os,shutil,sys
from pathlib import Path
root=Path.cwd()
event=root/'events.jsonl'
def record(**data):
    with event.open('a') as output: output.write(json.dumps(data)+'\\n')
args=sys.argv[1:]
record(command='cargo',args=args)
if args and args[0]=='install':
    assert args==['install','mdbook','--version','0.5.4','--locked','--root','.project-data/cargo','--target-dir','target/ci-mdbook-build']
    if os.environ['CASE']=='install_failure': raise SystemExit(37)
    binary=Path(os.environ['CARGO_HOME'])/'bin/mdbook'
    binary.parent.mkdir(parents=True)
    binary.write_text('#!/bin/sh\\n' + ('echo mdbook v0.0.0\\n' if os.environ['CASE']=='wrong_version' else 'echo mdbook v0.5.4\\n'))
    binary.chmod(0o700)
elif args==['xtask','docs']:
    selected=Path(shutil.which('mdbook'))
    assert selected==root/'.project-data/cargo/bin/mdbook'
    record(renderer=str(selected.relative_to(root)))
    if os.environ['CASE']=='docs_failure': raise SystemExit(101)
    book=root/'docs/book/book'
    (book/'api').mkdir(parents=True)
    (book/'index.html').write_text('<a href="api/index.html">API</a>')
    (book/'api/index.html').write_text('<script src="search.js"></script>')
    (book/'api/search.js').write_text('fixture')
    (book/'api/.lock').write_bytes(b'')
else: raise AssertionError(args)
'''
    results = []
    for case, expected, tasks in [('positive', 0, 1), ('install_failure', 37, 0),
                                   ('wrong_version', 1, 0), ('docs_failure', 101, 1)]:
        directory = OUT / case
        tools = directory / 'tools'
        tools.mkdir(parents=True)
        cargo = tools / 'cargo'
        cargo.write_text('#!' + sys.executable + '\n' + instrument)
        cargo.chmod(0o700)
        env = dict(os.environ)
        env.update(CASE=case, CARGO_HOME=str(directory / '.project-data/cargo'),
                   PATH=str(tools) + os.pathsep + os.environ['PATH'])
        child = subprocess.run(['bash', '-euo', 'pipefail', str(OUT / 'body.sh')],
                               cwd=directory, env=env, capture_output=True)
        (directory / 'stdout.log').write_bytes(child.stdout)
        (directory / 'stderr.log').write_bytes(child.stderr)
        assert child.returncode == expected, (case, child.returncode, child.stderr)
        events = [json.loads(line) for line in (directory / 'events.jsonl').read_text().splitlines()]
        assert sum(event.get('args') == ['xtask', 'docs'] for event in events) == tasks
        assert events[0]['args'][0] == 'install'
        if case == 'positive':
            assert sorted(p.relative_to(directory / 'docs/book/book').as_posix()
                          for p in (directory / 'docs/book/book').rglob('*') if p.is_file()) == [
                              'api/.lock', 'api/index.html', 'api/search.js', 'index.html']
        else:
            assert not (directory / 'docs/book/book').exists()
        results.append({'case': case, 'returncode': child.returncode,
                        'expected': expected, 'events': events})
    help_result = subprocess.run(['make', 'help'], cwd=ROOT, capture_output=True, check=True)
    dry_result = subprocess.run(['make', '--dry-run', 'clippy'], cwd=ROOT,
                                capture_output=True, check=True)
    assert b'cargo clippy --all-targets --all-features -- -D warnings' in help_result.stdout
    assert b'cargo clippy --all-targets --all-features -- -D warnings' in dry_result.stdout
    (OUT / 'make_help.log').write_bytes(help_result.stdout)
    (OUT / 'make_clippy_dry_run.log').write_bytes(dry_result.stdout)
    before = subprocess.check_output(['git', 'show', BASELINE + ':Makefile'], cwd=ROOT)
    after = (ROOT / 'Makefile').read_bytes()
    assert before.replace(b'@echo "make clippy          - cargo clippy --all-targets -- -D warnings"',
                          b'@echo "make clippy          - cargo clippy --all-targets --all-features -- -D warnings"') == after
    assert WORKFLOW.read_bytes() == source
    result = {'returncode': 0, 'baseline': BASELINE, 'workflow': identity(source),
              'producer': identity(Path(__file__).read_bytes()), 'other_jobs_byte_exact': True,
              'yaml_and_shell_syntax': True, 'cases': results, 'make_help_matches_recipe': True,
              'scope': 'local instrumented shell-body/status/PATH controls; no Linux CI, compiler installation or remote upload'}
    (OUT / 'verified.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
