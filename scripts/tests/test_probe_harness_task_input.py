import json
from pathlib import Path
import sys
import unittest
from unittest import mock

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import probe_harness_task_input as probe
import harness_private_store as store


class TaskInputControls(unittest.TestCase):
    def test_distinct_opaque_and_exact_boundary_samples_preserve_original_data(self):
        cases = probe.samples()
        self.assertEqual(len(set(cases.values())),3)
        self.assertEqual(len(cases['boundary']),32768)
        for data in cases.values():
            probe.validate_task(data)
            work = json.loads(data)['work']
            self.assertLessEqual(len(work['objective'].encode()),16384)
        text = json.loads(cases['opaque'])['work']['objective']
        self.assertIn('$(touch /data/workspace/task-evaluated)',text)
        self.assertIn('\x00',text)
        self.assertIn('日本語',text)

    def test_invalid_data_refuses_before_artifact_or_runtime_work(self):
        for bad in (b'',b'x'*32769,b'\xff','text',bytearray(b'input'),None):
            with self.subTest(bad=type(bad)), mock.patch.object(store.Directory,'root',
                    side_effect=AssertionError('must refuse before filesystem')):
                with self.assertRaises(store.Refused):
                    probe.probe('unused',bad)

    def test_firmware_file_option_escapes_commas_without_embedding_task(self):
        work = mock.Mock(relative='target/fixture,comma')
        argument = probe.firmware_argument(work)
        self.assertTrue(argument.startswith('name=opt/reasonbraid/task-v1,file='))
        self.assertIn('fixture,,comma/task-input.json',argument)
        self.assertNotIn('$(touch',argument)

    def test_provider_task_is_distinct_from_cli_environment_context(self):
        task = probe.samples()['opaque'].decode()
        body = {'input':[{'role':'system','content':[{'type':'input_text','text':'system'}]},
                         {'role':'user','content':[{'type':'input_text','text':'environment'}]},
                         {'role':'user','content':[{'type':'input_text','text':task}]}]}
        self.assertEqual(probe.user_texts(body),['environment',task])


if __name__ == '__main__':
    unittest.main()
