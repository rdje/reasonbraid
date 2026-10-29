"""Subjects: native_wait_fault.py, native_wait_fault.c, native_wait_fault_probe.c.

Standalone native instrument control; no original Node/VM lost-wait claim.
"""
import json
from pathlib import Path
import platform
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts/tests'))
import native_wait_fault as fault


@unittest.skipUnless(platform.system() == 'Darwin' and platform.machine() == 'arm64',
                     'native wait boundary instrument qualified only on Darwin arm64')
class WaitFaultControls(unittest.TestCase):
    def test_actual_owned_children_qualify_selected_fault_and_native_passthrough(self):
        work = fault.build()
        command = [str(work/'wait-probe')]
        with (ROOT/work/'probe.log').open('xb') as log:
            result = subprocess.run(command, cwd=ROOT, env=fault.environment(work),
                                    stdout=log, stderr=subprocess.STDOUT, timeout=10)
        (ROOT/work/'probe.json').write_text(
            json.dumps({'command': command, 'returncode': result.returncode})+'\n')
        self.assertEqual(result.returncode, 0, (ROOT/work/'probe.log').read_text())
        self.assertEqual((ROOT/work/'fault-count').read_bytes(), b'EIO\nEIO\n')
        self.assertFalse((ROOT/work/'fault-arm').exists())
        print((ROOT/work/'probe.log').read_text(), end='')
        print(f'fixed native instrument receipts: {work}')


    def test_broken_instrument_is_observed_red(self):
        work = fault.build(negative=True)
        command = [str(work/'wait-probe')]
        with (ROOT/work/'probe.log').open('xb') as log:
            result = subprocess.run(command, cwd=ROOT, env=fault.environment(work),
                                    stdout=log, stderr=subprocess.STDOUT, timeout=10)
        (ROOT/work/'probe.json').write_text(
            json.dumps({'command': command, 'returncode': result.returncode})+'\n')
        self.assertEqual(result.returncode, 1, (ROOT/work/'probe.log').read_text())
        self.assertIn('native wait instrument control failed', (ROOT/work/'probe.log').read_text())
        print(f'fixed broken wait shim observed RED rc1: {work}')


if __name__ == '__main__':
    unittest.main()
