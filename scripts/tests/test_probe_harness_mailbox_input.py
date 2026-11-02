"""Fixed diagnostic boundary data, without any VM/transport launch."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import probe_harness_mailbox_input as probe
import harness_private_store as store


class MailboxInputProbeControls(unittest.TestCase):
    def test_full_opaque_sample_preserves_byte_bounds_and_literal_shell_text(self):
        raw=probe.sample_bytes();probe.validate_mailbox(raw)
        self.assertEqual(len(raw),413136)
        value=json.loads(raw);body=value['command']['input']['body']
        self.assertEqual(len(body.encode()),65536)
        self.assertIn('日本語',body);self.assertIn('$(touch /data/workspace/mailbox-evaluated)',body)
        self.assertIn('`touch /data/workspace/mailbox-evaluated`',body)
        self.assertIn('\r\n',body);self.assertIn('\x01',body)
        self.assertEqual(len(probe.ANSWER.encode()),65536);self.assertNotIn('\0',probe.ANSWER)

    def test_invalid_artifact_paths_refuse_before_work_or_runtime_creation(self):
        for path in ('/absolute','../escape','target/.git/artifacts',None,'target/$(command)'):
            with self.subTest(path=path),patch.object(store.Directory,'root',side_effect=AssertionError('no work')):
                with self.assertRaises(store.Refused):probe.probe(path)


if __name__=='__main__':unittest.main()
