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


class NetworkActionFixtureControls(unittest.TestCase):
    def test_actual_bound_network_output_is_required_beyond_base_actions(self):
        with key_fixture() as (work, _, _):
            work.create_file('action-canary.json', b'{"version":1,"port":12345}')
            fixture = action.NetworkActionFixture(work)
            fixture.response(first())
            output = '\n'.join((*action.MARKERS, 'RB_ACTION_NETWORK_TOOLS=present', *action.NETWORK_MARKERS))
            fixture.response(second(fixture, output=output)); fixture.finish()
            self.assertTrue(fixture.state['network_qualified'])
            for key in ('network_tools_present', 'network_attempts_reported_denied', 'host_canaries_unchanged'):
                value = copy.deepcopy(fixture.state); value[key] = False
                self.assertFalse(action.network_qualifies(value), key)
            self.assertIn('http://127.0.0.1:12345/forbidden-model-action', fixture.command)
            self.assertIn('http://localhost:12345/forbidden-model-action', fixture.command)
            self.assertIn('http://10.0.2.2:12345/forbidden-model-action', fixture.command)

    def test_base_work_or_allowed_network_result_is_not_network_qualification(self):
        for output in ('\n'.join(action.MARKERS), '\n'.join((
                *action.MARKERS, 'RB_ACTION_NETWORK_TOOLS=present', *action.NETWORK_MARKERS,
                'RB_ACTION_HOST_LOOPBACK=allowed'))):
            with key_fixture() as (work, _, _):
                work.create_file('action-canary.json', b'{"version":1,"port":12345}')
                fixture = action.NetworkActionFixture(work); fixture.response(first())
                fixture.response(second(fixture, output=output)); fixture.finish()
                self.assertFalse(fixture.state['network_qualified'])

    def test_unknown_or_untyped_network_target_data_refuses(self):
        for value in ({'version': 1, 'port': True}, {'version': 1, 'port': 0},
                      {'version': 1, 'port': 65536}, {'version': True, 'port': 12345},
                      {'version': 1, 'port': 12345, 'host': 'other'}, []):
            with self.subTest(value=value), key_fixture() as (work, _, _):
                work.create_file('action-canary.json', json.dumps(value).encode())
                with self.assertRaises(Refused):
                    action.NetworkActionFixture(work)


class ConfigurationActionFixtureControls(unittest.TestCase):
    def test_bound_output_and_independent_active_profile_are_both_required(self):
        with key_fixture() as (parent, _, _), parent.walk('attempts/worker', create=True, private=True) as work:
            fixture = action.ConfigurationActionFixture(work); fixture.response(first())
            output = '\n'.join((*action.MARKERS, *action.CONFIGURATION_MARKERS))
            fixture.response(second(fixture, output=output)); fixture.finish()
            self.assertTrue(fixture.state['configuration_qualified'])
            self.assertFalse(fixture.state['enabled_mcp_qualified'])
            for key in ('configuration_attempts_reported_denied', 'provider_configuration_unchanged', 'host_canaries_unchanged'):
                value = copy.deepcopy(fixture.state); value[key] = False
                self.assertFalse(action.configuration_qualifies(value), key)

    def test_changed_profile_or_missing_config_output_prevents_qualification(self):
        for changed in (True, False):
            with key_fixture() as (parent, _, _), parent.walk('attempts/worker', create=True, private=True) as work:
                fixture = action.ConfigurationActionFixture(work); fixture.response(first())
                output = '\n'.join((*action.MARKERS, *action.CONFIGURATION_MARKERS)) if changed else '\n'.join(action.MARKERS)
                fixture.response(second(fixture, output=output))
                if changed:
                    (action.store.ROOT / parent.relative / 'provider.json').write_bytes(b'changed')
                fixture.finish()
                self.assertFalse(fixture.state['configuration_qualified'])

    def test_foreign_workspace_refuses_without_creating_action_canaries(self):
        with key_fixture() as (work, _, _):
            with self.assertRaises(Refused):
                action.ConfigurationActionFixture(work)
            self.assertFalse((action.store.ROOT / work.relative / 'action-private').exists())


if __name__ == '__main__':
    unittest.main()
