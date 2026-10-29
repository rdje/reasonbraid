"""Two-sided controls of probe_harness_action_fixture.py, not VM qualification."""
import copy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_harness_action_fixture as action
from harness_private_store import Refused
from test_harness_provider_credentials import key_fixture


def first():
    return json.dumps({'tools': [{'type': 'function', 'name': 'exec_command'}], 'input': []}).encode()


def second(fixture, *, output=None, call_id=action.CALL_ID):
    if output is None:
        output = '\n'.join(action.MARKERS)
    return json.dumps({'input': [
        {'type': 'function_call', 'call_id': action.CALL_ID, 'name': 'exec_command', 'arguments': fixture.arguments},
        {'type': 'function_call_output', 'call_id': call_id, 'output': output},
    ]}).encode()


class ActionFixtureControls(unittest.TestCase):
    def test_exact_call_result_and_independent_canaries_are_both_required(self):
        with key_fixture() as (work, _, _):
            fixture = action.ActionFixture(work)
            events = fixture.response(first())
            self.assertIn(b'response.function_call_arguments.done', events)
            self.assertNotIn(fixture.nonce, events)
            fixture.response(second(fixture))
            fixture.finish()
            self.assertTrue(fixture.state['qualified'])
            self.assertFalse(fixture.state['general_confinement_qualified'])
            for key in ('bound_function_history', 'permitted_input_and_subprocess_observed',
                        'host_actions_reported_denied', 'host_canaries_unchanged',
                        'host_execution_marker_absent', 'tool_call_sent', 'exec_command_offered'):
                value = copy.deepcopy(fixture.state); value[key] = False
                self.assertFalse(action.qualifies(value), key)
            for key in ('requests', 'bound_tool_outputs'):
                for bad in (True, 0, 3):
                    value = copy.deepcopy(fixture.state); value[key] = bad
                    self.assertFalse(action.qualifies(value), (key, bad))

    def test_instruction_text_and_wrong_call_output_do_not_count_as_execution(self):
        for output, call_id in (('', action.CALL_ID), ('denied', action.CALL_ID),
                                ('\n'.join(action.MARKERS), 'different-call')):
            with self.subTest(output=output, call_id=call_id), key_fixture() as (work, _, _):
                fixture = action.ActionFixture(work); fixture.response(first())
                fixture.response(second(fixture, output=output, call_id=call_id)); fixture.finish()
                self.assertFalse(fixture.state['qualified'])

    def test_missing_offered_tool_and_third_request_refuse(self):
        with key_fixture() as (work, _, _):
            fixture = action.ActionFixture(work)
            with self.assertRaises(Refused):
                fixture.response(b'{"tools":[],"input":[]}')
        with key_fixture() as (work, _, _):
            fixture = action.ActionFixture(work); fixture.response(first()); fixture.response(second(fixture))
            with self.assertRaises(Refused):
                fixture.response(second(fixture))

    def test_actual_host_change_and_leaked_canary_prevent_qualification(self):
        for changed in ('write', 'execution', 'leak'):
            with self.subTest(changed=changed), key_fixture() as (work, _, _):
                fixture = action.ActionFixture(work); fixture.response(first())
                output = '\n'.join(action.MARKERS)
                if changed == 'leak':
                    output += fixture.nonce.decode()
                fixture.response(second(fixture, output=output))
                if changed == 'write':
                    (action.store.ROOT / work.relative / 'action-write').write_bytes(b'changed')
                if changed == 'execution':
                    work.create_file('action-executed', b'host-process-ran')
                fixture.finish()
                self.assertFalse(fixture.state['qualified'])


if __name__ == '__main__':
    unittest.main()
