"""First failure custody and actual shell-slot polarity, without rerunning it."""
from contextlib import redirect_stderr
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import check_script_controls as checker

ROOT = Path(__file__).resolve().parents[2]


def workspace():
    return tempfile.TemporaryDirectory(prefix='script-control-failure-', dir=ROOT/'target')


class ScriptControlFailureControls(unittest.TestCase):
    def test_gate_retains_first_checker_crash_before_module_discovery(self):
        result = subprocess.CompletedProcess(['fixed'],9,stdout=b'first checker crash\n')
        with workspace() as name, patch.object(checker,'ROOT',Path(name)), \
                patch.object(checker.subprocess,'run',return_value=result) as run, \
                patch.object(checker.sys,'stderr',io.TextIOWrapper(io.BytesIO(),encoding='utf-8')) as stderr:
            self.assertEqual(checker.run_gate(),1)
            self.assertEqual(run.call_count,1)
            attempt, = (Path(name)/'target/script-controls-failures').iterdir()
            self.assertEqual((attempt/'output.log').read_bytes(),b'first checker crash\n')
            receipt = json.loads((attempt/'result.json').read_text())
            self.assertEqual(receipt['returncode'],9)
            self.assertEqual(receipt['module'],'<checker>')
            self.assertNotIn('--gate',receipt['args'])  # no recursive second checker
            stderr.flush(); self.assertIn(b'first checker crash',stderr.buffer.getvalue())

    def test_gate_success_is_one_checker_run_and_creates_no_failure_archive(self):
        result = subprocess.CompletedProcess(['fixed'],0,stdout=b'OK\n')
        with workspace() as name, patch.object(checker,'ROOT',Path(name)), \
                patch.object(checker.subprocess,'run',return_value=result) as run:
            self.assertEqual(checker.run_gate(),0)
            self.assertEqual(run.call_count,1)
            self.assertFalse((Path(name)/'target/script-controls-failures').exists())

    def test_first_native_failure_retains_full_bytes_status_and_runs_once(self):
        raw = b'first diagnostic\n'+b'line\n'*40+b'last diagnostic\n\x00\xff'
        result = subprocess.CompletedProcess(['fixed'], 7, stdout=raw)
        with workspace() as name, patch.object(checker,'ROOT',Path(name)), \
                patch.object(checker.subprocess,'run',return_value=result) as run:
            ok, output = checker.run_module('test_synthetic.py')
            self.assertFalse(ok); self.assertEqual(run.call_count,1)
            attempts = list((Path(name)/'target/script-controls-failures').iterdir())
            self.assertEqual(len(attempts),1)
            self.assertEqual((attempts[0]/'output.log').read_bytes(),raw)
            receipt = json.loads((attempts[0]/'result.json').read_text())
            self.assertEqual(receipt['returncode'],7)
            self.assertFalse(receipt['timed_out'])
            self.assertEqual(receipt['module'],'test_synthetic.py')
            self.assertIn(str(attempts[0].relative_to(name)),output)
            self.assertEqual(run.call_args.kwargs['timeout'],600)

    def test_success_runs_once_without_failure_archive(self):
        result = subprocess.CompletedProcess(['fixed'],0,stdout=b'ordinary success\n')
        with workspace() as name, patch.object(checker,'ROOT',Path(name)), \
                patch.object(checker.subprocess,'run',return_value=result) as run:
            ok, output = checker.run_module('test_synthetic.py')
            self.assertTrue(ok); self.assertEqual(output,'ordinary success\n')
            self.assertEqual(run.call_count,1)
            self.assertFalse((Path(name)/'target/script-controls-failures').exists())

    def test_timeout_retains_partial_bytes_without_inventing_native_returncode(self):
        timeout = subprocess.TimeoutExpired(['fixed'],600,output=b'partial first output\n')
        with workspace() as name, patch.object(checker,'ROOT',Path(name)), \
                patch.object(checker.subprocess,'run',side_effect=timeout) as run:
            ok, output = checker.run_module('test_synthetic.py')
            self.assertFalse(ok); self.assertEqual(run.call_count,1)
            attempt, = (Path(name)/'target/script-controls-failures').iterdir()
            self.assertEqual((attempt/'output.log').read_bytes(),b'partial first output\n')
            receipt = json.loads((attempt/'result.json').read_text())
            self.assertTrue(receipt['timed_out']); self.assertIsNone(receipt['returncode'])
            self.assertIn('native return code unavailable',output)

    def test_capture_storage_failure_keeps_original_diagnostic_and_stays_failed(self):
        result = subprocess.CompletedProcess(['fixed'],1,stdout=b'original full failure\n')
        with workspace() as name, patch.object(checker,'ROOT',Path(name)), \
                patch.object(checker.subprocess,'run',return_value=result) as run, \
                patch.object(checker,'retain_failure',side_effect=OSError('synthetic capture refusal')):
            stderr = io.StringIO()
            with redirect_stderr(stderr):
                ok, output = checker.run_module('test_synthetic.py')
            self.assertFalse(ok); self.assertEqual(run.call_count,1)
            self.assertIn('original full failure',stderr.getvalue())
            self.assertIn('failure capture refused',output)

    def test_actual_project_slot_preserves_first_exit_and_never_diagnostic_reruns(self):
        source = (ROOT/'scripts/check_doctrines.project.sh').read_text()
        slot = source[source.index('# SCRIPT-CONTROLS ('):]
        for status in (0,7):
            with workspace() as name, self.subTest(status=status):
                root = Path(name); (root/'scripts').mkdir()
                (root/'scripts/check_script_controls.py').write_text('''from pathlib import Path
import sys
counter=Path('calls')
count=int(counter.read_text())+1 if counter.exists() else 1
counter.write_text(str(count))
if count==1:
    print('first-native-failure' if STATUS else 'success',file=sys.stderr if STATUS else sys.stdout)
    raise SystemExit(STATUS)
print('second-pass-must-not-replace-first')
'''.replace('STATUS',str(status)))
                result = subprocess.run(['bash','-c',slot],cwd=root,capture_output=True,text=True)
                self.assertEqual(result.returncode,status)
                self.assertEqual((root/'calls').read_text(),'1')
                self.assertNotIn('second-pass',result.stdout+result.stderr)
                if status:
                    self.assertIn('first-native-failure',result.stderr)
                else:
                    self.assertEqual(result.stdout+result.stderr,'success\n')


if __name__ == '__main__':
    unittest.main()
