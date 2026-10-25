"""DOC0312: inspect actual public checkpoint wiring; execute no checkpoint step.

Owner: PEER-COLLAB.4.3.2.2.2.3.38.1. The desired failures come from current
parsed CI bodies and actual Make dry-runs. Counterfactual plans are not a repair.
"""
from pathlib import Path
import copy
import hashlib
import json
import os
import re
import shlex
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / 'target/checkpoint_currency_2026-10-25'
BASE = 'b7709ada7db55dbe2cfc2b7aa017c1772c056716'
INTRODUCTION = '7d5a3bb5c75d92b469a58cbe0b6435db1b05ee8b'
DOCS_CHANGE = '03e12dfd40754a172caad7b47603577ef59db7db'
SOURCES = ('.github/workflows/rust.yml', 'scripts/run_checkpoint.py',
           'scripts/project_env.py', 'rust-toolchain.toml', 'scripts/ci_browser.py',
           'scripts/run_pg_tests.sh', 'scripts/run_pg_tests.py',
           'crates/reasonbraid-server/tests/support/browser.rs',
           'crates/reasonbraid-server/tests/console_browser.rs',
           'Makefile', 'docs/ci.md', '.cargo/config.toml')


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def inventory(relative):
    parent = ROOT / relative
    return {path.name: (path.lstat().st_dev, path.lstat().st_ino)
            for path in parent.iterdir()} if parent.exists() else {}


def parse_list(text):
    result = {}
    for line in text.splitlines():
        match = re.fullmatch(r'(\d{2}-[a-z-]+): (.+?)(?:  \(without ([^)]+)\))?', line)
        assert match, line
        name, command, unset = match.groups()
        assert name not in result, name
        result[name] = dict(argv=shlex.split(command), unset=unset.split() if unset else [])
    assert len(result) == 8 and list(result) == sorted(result)
    return result


def unwrap(argv):
    prefix = ['python3', '-B', 'scripts/project_env.py']
    return argv[len(prefix):] if argv[:len(prefix)] == prefix else argv


def evaluate(plan, pg_required, docs_required, make_docs):
    assert len(plan) == 8
    assert unwrap(make_docs) == docs_required
    return dict(
        complete_reference=plan['08-book']['argv'] == ['make', 'docs'],
        required_pg_browser=unwrap(plan['04-pg-demo']['argv']) == pg_required,
        workspace_bins=unwrap(plan['01-build']['argv']) == ['cargo', 'build', '--workspace', '--bins', '--locked'],
        demo_retained=plan['04-pg-demo']['argv'][-1] == '--demo',
        rust_check_without_ambient_db=plan['02-check'] == dict(argv=['make', 'check'], unset=['DATABASE_URL']),
        ordinary_python=plan['03-python']['argv'][-6:] == ['discover', '-s', 'scripts/tests', '-p', 'test_*.py', '-v'],
        doctrine=plan['05-gate']['argv'] == ['make', 'gate'],
        dependency=plan['06-deny']['argv'] == ['make', 'deny'],
        secrets=plan['07-secret-scan']['argv'] == ['make', 'secret-scan'],
    )


def main():
    assert git('rev-parse', 'HEAD').decode().strip() == BASE
    assert not OUT.exists(), 'preserve prior baseline custody'
    inputs = {name: pin((ROOT / name).read_bytes()) for name in SOURCES}
    assert all((ROOT / name).read_bytes() == git('show', BASE + ':' + name) for name in SOURCES)
    assert (ROOT / 'scripts/run_checkpoint.py').read_bytes() == git('show', INTRODUCTION + ':scripts/run_checkpoint.py')
    before = {name: inventory(name) for name in ('target/checkpoint', 'target/pg-tests')}
    OUT.mkdir()
    for name in SOURCES:
        destination = OUT / 'source' / name
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes((ROOT / name).read_bytes())
    steps = []

    def run(label, command):
        result = subprocess.run(command, cwd=ROOT, capture_output=True)
        (OUT / (label + '.stdout')).write_bytes(result.stdout)
        (OUT / (label + '.stderr')).write_bytes(result.stderr)
        steps.append(dict(label=label, command=command, returncode=result.returncode,
                          stdout=pin(result.stdout), stderr=pin(result.stderr)))
        (OUT / 'commands.json').write_text(json.dumps(steps, indent=2) + '\n')
        assert result.returncode == 0, (label, result.stderr.decode())
        return result.stdout

    public = run('public_list', [sys.executable, '-B', 'scripts/project_env.py', sys.executable,
                                '-B', 'scripts/run_checkpoint.py', '--list']).decode()
    plan = parse_list(public)
    workflow = json.loads(run('parsed_workflow', ['ruby', '-rjson', '-ryaml', '-e',
                         'puts JSON.generate(YAML.safe_load(File.read(ARGV[0])))', '.github/workflows/rust.yml']))
    bodies = {name: '\n'.join(step.get('run', '') for step in workflow['jobs'][name]['steps'])
              for name in ('book', 'pg-tests')}
    doc_lines = [shlex.split(line.strip()) for line in bodies['book'].splitlines()
                 if line.strip().startswith('cargo xtask docs')]
    pg_lines = [shlex.split(line.strip()) for line in bodies['pg-tests'].splitlines()
                if 'scripts/ci_browser.py' in line and 'scripts/run_pg_tests.sh' in line]
    assert len(doc_lines) == len(pg_lines) == 1
    docs_required, pg_required = doc_lines[0], pg_lines[0]
    make_docs_text = run('make_docs_dry', ['make', '--dry-run', 'docs']).decode()
    make_book_text = run('make_book_dry', ['make', '--dry-run', 'book']).decode()
    assert len(make_docs_text.splitlines()) == len(make_book_text.splitlines()) == 1
    make_docs = shlex.split(make_docs_text.strip())
    assert unwrap(shlex.split(make_book_text.strip())) == ['mdbook', 'build', 'docs/book']
    actual = evaluate(plan, pg_required, docs_required, make_docs)
    failures = sorted(name for name, passed in actual.items() if not passed)
    assert failures == ['complete_reference', 'required_pg_browser'], actual
    desired_assertions = []
    for name in failures:
        try:
            assert actual[name], 'desired requirement missing: ' + name
        except AssertionError as error:
            desired_assertions.append(dict(name=name, desired_assertion_failed=True, message=str(error)))
        else:
            raise AssertionError('baseline unexpectedly meets ' + name)

    repaired_plan = copy.deepcopy(plan)
    repaired_plan['08-book']['argv'] = ['make', 'docs']
    repaired_plan['04-pg-demo']['argv'] = ['python3', '-B', 'scripts/project_env.py', *pg_required]
    assert all(evaluate(repaired_plan, pg_required, docs_required, make_docs).values())
    copied_faults = []
    for label in ('complete_reference', 'required_pg_browser', 'demo_retained'):
        changed = copy.deepcopy(repaired_plan)
        if label == 'complete_reference': changed['08-book']['argv'] = ['make', 'book']
        elif label == 'required_pg_browser': changed['04-pg-demo']['argv'] = ['bash', 'scripts/run_pg_tests.sh', '--demo']
        else: changed['04-pg-demo']['argv'][-1] = '--not-demo'
        assert evaluate(changed, pg_required, docs_required, make_docs)[label] is False
        copied_faults.append(label)
    malformed = []
    for label, value in (('duplicate', public + public.splitlines()[0] + '\n'),
                         ('missing', '\n'.join(public.splitlines()[:-1])),
                         ('malformed', public + 'not a step\n')):
        try:
            parse_list(value)
        except AssertionError:
            malformed.append(label)
        else:
            raise AssertionError('missed public-list fault ' + label)
    old_workflow = git('show', INTRODUCTION + ':.github/workflows/rust.yml')
    old_docs = git('show', DOCS_CHANGE + '^:.github/workflows/rust.yml')
    assert pg_required == ['python3', '-B', 'scripts/ci_browser.py', '--timeout', '5400', '--',
                           'bash', 'scripts/run_pg_tests.sh', '--demo']
    assert ' '.join(pg_required).encode() in old_workflow
    assert b'cargo xtask docs' not in old_docs
    for name in ('scripts/run_checkpoint.py', '.github/workflows/rust.yml', 'docs/ci.md'):
        data = git('log', '--reverse', '--format=%H %as %s', '--', name)
        (OUT / ('history_' + Path(name).name + '.log')).write_bytes(data)
    (OUT / 'workflow_at_checkpoint_introduction.yml').write_bytes(old_workflow)
    (OUT / 'workflow_before_docs_migration.yml').write_bytes(old_docs)
    assert before == {name: inventory(name) for name in before}
    assert inputs == {name: pin((ROOT / name).read_bytes()) for name in SOURCES}
    report = dict(returncode=0, base=BASE, source_inputs=inputs, input_count=len(inputs),
                  producer=pin(Path(__file__).read_bytes()), actual_public_plan=plan,
                  requirements=actual, desired_assertions=desired_assertions,
                  ci_docs_argv=docs_required, ci_pg_argv=pg_required,
                  counterfactual_plan=repaired_plan, copied_plan_faults=copied_faults,
                  public_list_faults=malformed,
                  checkpoint_source_unchanged_since=INTRODUCTION,
                  browser_requirement_present_at_driver_introduction=True,
                  docs_ci_change=DOCS_CHANGE,
                  ambient_browser_override_present=bool(os.environ.get('R3_BROWSER_BIN')),
                  checkpoint_and_cluster_names_identities_unchanged=True,
                  command_results=steps,
                  scope='source/public-command wiring baseline; two desired failures; no checkpoint step, compiler, PG suite or browser executed')
    (OUT / 'baseline.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps({key: report[key] for key in ('returncode', 'input_count', 'requirements',
          'desired_assertions', 'copied_plan_faults', 'public_list_faults', 'scope')}, indent=2))


if __name__ == '__main__':
    main()
