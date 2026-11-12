"""First actual original interface composition in source-main terminal receive mode."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'scripts'))
sys.path.insert(0,str(ROOT/'scripts/tests'))
from test_harness_mailbox_input_export import run_export


class MailboxInterfaceCompositionControls(unittest.TestCase):
    def child(self,case):
        with tempfile.TemporaryDirectory(dir=ROOT/'target',prefix='mailbox-compose-python-lookup-') as lookup:
            self.assertEqual(list(Path(lookup).iterdir()),[])
            result=subprocess.run([sys.executable,'-I','-B','-S','-X','pycache_prefix='+lookup,
                                   __file__,'--child',case],cwd=ROOT,capture_output=True,timeout=20)
            self.assertEqual(list(Path(lookup).iterdir()),[])
        self.assertEqual(result.returncode,0,(result.stdout,result.stderr))
        self.assertEqual(result.stderr,b'')
        record=json.loads(result.stdout)
        self.assertEqual(record['leftovers'],0)
        self.assertTrue(record['export']['terminal'])
        self.assertEqual(record['export']['received'],8)
        self.assertTrue(record['all_threads_joined'])
        self.assertTrue(record['export']['all_sender_threads_joined'])
        print(result.stdout.decode().strip())

    def test_actual_first_interface_terminal_adoption_preserves_separate_reply(self): self.child('normal')
    def test_actual_first_interface_partial_export_terminal_receiver_drains(self): self.child('partial')


if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--child': print(json.dumps(run_export(sys.argv[2],terminal=True),sort_keys=True))
    else: unittest.main()
