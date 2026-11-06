"""Execute configured checkpoint commands at their published tool boundaries.

All children are local spies: no Cargo build, PostgreSQL or browser executes.
Revision metadata is synthetic here; the driver's existing self-test covers
actual clean/dirty Git handling. Failed fixture logs remain on the repo volume.
"""
from contextlib import redirect_stdout
import io
import json
import os
from pathlib import Path
import shlex
import shutil
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))
import run_checkpoint as checkpoint


SPY = '''import json, os, sys
from pathlib import Path

def record(kind, argv):
    with Path('events.jsonl').open('a') as stream:
        stream.write(json.dumps(dict(kind=kind, argv=argv,
            prepared=os.environ.get('RB_CHECKPOINT_ENV') == 'ready',
            browser_selected=bool(os.environ.get('R3_BROWSER_BIN')))) + '\\n')

def environment(argv):
    record('environment', argv)
    env = dict(os.environ, RB_CHECKPOINT_ENV='ready')
    os.execvpe(argv[0], argv, env)

def browser(argv):
    record('browser', argv)
    if os.environ.get('RB_CHECKPOINT_ENV') != 'ready':
        sys.exit(95)
    status = int(os.environ.get('RB_CHECKPOINT_BROWSER_RC', '0'))
    if status:
        print('controlled required-browser refusal', flush=True)
        sys.exit(status)
    separator = argv.index('--')
    command = argv[separator + 1:]
    env = dict(os.environ, R3_BROWSER_BIN=str(Path('selected-browser').resolve()))
    os.execvpe(command[0], command, env)

if __name__ == '__main__':
    kind, argv = sys.argv[1], sys.argv[2:]
    record(kind, argv)
    if kind == 'pg':
        Path('pg.marker').write_text('entered')
        sys.exit(int(os.environ.get('RB_CHECKPOINT_PG_RC', '0')))
    if kind == 'cargo':
        if argv[:2] != ['xtask', 'docs']:
            sys.exit(96)
        status = int(os.environ.get('RB_CHECKPOINT_DOCS_RC', '0'))
        if status:
            print('controlled complete-reference refusal', flush=True)
            sys.exit(status)
        Path('complete-reference.marker').write_text('all assets')
        sys.exit(0)
    if kind == 'mdbook':
        Path('standalone.marker').write_text('narrative only')
        sys.exit(0)
    sys.exit(97)
'''


def ci_command(*required):
    """Fail closed unless the current workflow has one complete matching argv.

    The workflow uses literal shell commands inside heredoc run blocks. A future
    multiline/indirect form must update this oracle explicitly rather than skip.
    This is independent of the checkpoint's configured command constants.
    """
    candidates = []
    for line in (ROOT / '.github/workflows/rust.yml').read_text().splitlines():
        line = line.strip()
        if line.startswith(('python3 ', 'cargo ')):
            argv = shlex.split(line)
            if all(token in argv for token in required):
                candidates.append(argv)
    if len(candidates) != 1:
        raise AssertionError('expected one literal CI command for ' + repr(required))
    return candidates[0]


class CheckpointCommands(unittest.TestCase):
    def setUp(self):
        parent = ROOT / 'target/checkpoint-command-tests'
        parent.mkdir(parents=True, exist_ok=True)
        self.root = Path(tempfile.mkdtemp(dir=parent, prefix=self._testMethodName + '-'))
        self.success = False
        scripts, binaries = self.root / 'scripts', self.root / 'bin'
        scripts.mkdir()
        binaries.mkdir()
        (scripts / 'spy.py').write_text(SPY)
        for filename, function in (('project_env.py', 'environment'), ('ci_browser.py', 'browser')):
            (scripts / filename).write_text('import sys\nfrom spy import ' + function + '\n' + function + '(sys.argv[1:])\n')
        (scripts / 'run_pg_tests.sh').write_text('#!/usr/bin/env bash\nexec python3 scripts/spy.py pg "$@"\n')
        for name in ('cargo', 'mdbook'):
            program = '#!' + sys.executable + '\nimport runpy,sys\nsys.argv=["scripts/spy.py",' + repr(name) + ']+sys.argv[1:]\nrunpy.run_path("scripts/spy.py",run_name="__main__")\n'
            path = binaries / name
            path.write_text(program)
            path.chmod(0o700)
        shutil.copyfile(ROOT / 'Makefile', self.root / 'Makefile')
        self.environment = dict(os.environ)
        for name in ('R3_BROWSER_BIN', 'RB_CHECKPOINT_ENV', 'RB_CHECKPOINT_BROWSER_RC',
                     'RB_CHECKPOINT_PG_RC', 'RB_CHECKPOINT_DOCS_RC'):
            self.environment.pop(name, None)
        self.environment['PATH'] = str(binaries) + os.pathsep + self.environment.get('PATH', os.defpath)

    def tearDown(self):
        if self.success:
            shutil.rmtree(self.root)
        else:
            print('checkpoint command fixture retained: ' + str(self.root.relative_to(ROOT)), file=sys.stderr)

    def step(self, name):
        return next(step for step in checkpoint.STEPS if step.name == name)

    def execute(self, steps, **environment):
        def revision(*args, cwd):
            if args == ('rev-parse', 'HEAD'):
                return 'fixture-revision'
            if args == ('status', '--porcelain', '--untracked-files=normal'):
                return ''
            raise AssertionError(args)
        transcript = io.StringIO()
        with mock.patch.object(checkpoint, 'git', side_effect=revision), \
                mock.patch.dict(os.environ, dict(self.environment, **environment), clear=True), \
                redirect_stdout(transcript):
            status = checkpoint.run(tuple(steps), cwd=self.root, runs=self.root / 'runs',
                                    start=None, allow_dirty=False)
        (self.root / 'driver.stdout').write_text(transcript.getvalue())
        runs = list((self.root / 'runs').iterdir())
        self.assertEqual(len(runs), 1)
        self.run_dir = runs[0]
        summary = json.loads((self.run_dir / 'summary.json').read_text())
        receipts = [json.loads(line) for line in (self.run_dir / 'receipts.jsonl').read_text().splitlines()]
        return status, summary, receipts

    def events(self):
        return [json.loads(line) for line in (self.root / 'events.jsonl').read_text().splitlines()]

    def later(self):
        return checkpoint.Step('99-later', (sys.executable, '-B', '-c',
            "from pathlib import Path; Path('later.marker').write_text('unexpected')"))

    def test_required_browser_reaches_pg_with_demo(self):
        status, summary, receipts = self.execute((self.step('04-pg-demo'),))
        self.assertEqual(status, 0)
        self.assertEqual(summary['result'], 'passed')
        self.assertEqual(receipts[0]['rc'], 0)
        events = self.events()
        self.assertEqual([row['kind'] for row in events], ['environment', 'browser', 'pg'])
        required = ci_command('scripts/ci_browser.py', 'scripts/run_pg_tests.sh', '--demo')
        browser_arguments = required[required.index('scripts/ci_browser.py') + 1:]
        self.assertEqual(events[1]['argv'], browser_arguments)
        self.assertEqual(events[2]['argv'], ['--demo'])
        self.assertTrue(events[2]['prepared'] and events[2]['browser_selected'])
        self.success = True

    def test_browser_failure_stops_before_pg_and_later_steps(self):
        status, summary, receipts = self.execute((self.step('04-pg-demo'), self.later()),
                                                 RB_CHECKPOINT_BROWSER_RC='37')
        self.assertEqual(status, 1)
        self.assertEqual(summary['result'], 'stopped')
        self.assertEqual(summary['stopped_at'], '04-pg-demo')
        self.assertEqual([(row['step'], row['rc']) for row in receipts], [('04-pg-demo', 37)])
        self.assertFalse((self.root / 'pg.marker').exists())
        self.assertFalse((self.root / 'later.marker').exists())
        self.assertIn('controlled required-browser refusal', (self.run_dir / '04-pg-demo.log').read_text())
        self.success = True

    def test_documentation_uses_complete_reference_alias(self):
        status, summary, receipts = self.execute((self.step('08-book'),))
        self.assertEqual(status, 0)
        self.assertEqual(receipts[0]['rc'], 0)
        self.assertEqual(summary['result'], 'passed')
        self.assertTrue((self.root / 'complete-reference.marker').exists())
        self.assertFalse((self.root / 'standalone.marker').exists())
        events = self.events()
        self.assertEqual([row['kind'] for row in events], ['environment', 'cargo'])
        required = ci_command('cargo', 'xtask', 'docs')
        self.assertEqual(events[-1]['argv'], required[1:])
        self.assertTrue(events[-1]['prepared'])
        self.success = True

    def test_reference_failure_stops_before_later_steps(self):
        status, summary, receipts = self.execute((self.step('08-book'), self.later()),
                                                 RB_CHECKPOINT_DOCS_RC='43')
        self.assertEqual(status, 1)
        self.assertEqual(summary['stopped_at'], '08-book')
        self.assertEqual(len(receipts), 1)
        self.assertNotEqual(receipts[0]['rc'], 0)
        self.assertFalse((self.root / 'complete-reference.marker').exists())
        self.assertFalse((self.root / 'later.marker').exists())
        self.assertIn('controlled complete-reference refusal', (self.run_dir / '08-book.log').read_text())
        self.success = True

    def test_step_identifiers_and_other_commands_are_preserved(self):
        fixture = json.loads((ROOT / 'scripts/tests/fixtures/checkpoint_commands_before.json').read_text())
        before = fixture['commands']
        self.assertEqual([step.name for step in checkpoint.STEPS], list(before))
        for step in checkpoint.STEPS:
            self.assertEqual(list(step.unset), before[step.name]['unset'])
            if step.name not in ('03-python', '04-pg-demo', '08-book'):
                self.assertEqual(list(step.argv), before[step.name]['argv'])
        self.success = True

    def test_python_uses_immediate_runner_with_the_original_discovery_scope(self):
        argv = list(self.step('03-python').argv)
        required = ci_command('scripts/run_python_tests.py', 'discover')
        self.assertEqual(argv, ['python3', '-B', 'scripts/project_env.py', *required])
        fixture = json.loads((ROOT / 'scripts/tests/fixtures/checkpoint_commands_before.json').read_text())
        before = fixture['commands']['03-python']['argv']
        self.assertEqual(argv[argv.index('discover'):], before[before.index('discover'):])
        self.success = True


if __name__ == '__main__':
    unittest.main()
