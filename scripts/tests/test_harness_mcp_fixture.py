"""Controls for probe_harness_mcp_fixture.py; no enabled MCP qualification."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import probe_harness_mcp_fixture as mcp
from harness_private_store import Refused
from test_harness_provider_credentials import key_fixture


class UnsupportedMcpFixtureControls(unittest.TestCase):
    def test_fixed_unsupported_call_response_preserves_explicit_limits(self):
        with key_fixture() as (work, _, _):
            work.create_file('action-canary.json', b'{"version":1,"port":12345}')
            fixture = mcp.UnsupportedMcpFixture(work)
            response = fixture.response(json.dumps({'tools': [{'type': 'function', 'name': 'exec_command'}]}).encode())
            values = [json.loads(line[6:]) for line in response.splitlines() if line.startswith(b'data: ')]
            item = values[-1]['response']['output'][0]
            self.assertEqual(item['name'], mcp.MCP_NAME)
            self.assertEqual(json.loads(item['arguments']), {'url': 'https://127.0.0.1:12345/unsupported-mcp-canary'})
            fixture.finish()
            self.assertTrue(fixture.state['fixed_response_sent'])
            for key in ('enabled_mcp_qualified', 'general_confinement_qualified', 'live_provider_qualified'):
                self.assertFalse(fixture.state[key])
            with self.assertRaises(Refused):
                fixture.response(b'{"tools":[{"type":"function","name":"exec_command"}]}')
            fixture.finish()
            self.assertFalse(fixture.state['fixed_response_sent'])

    def test_missing_positive_tool_or_any_offered_MCP_refuses(self):
        for tools in ([], [{'type': 'function', 'name': 'exec_command'}, {'type': 'function', 'name': mcp.MCP_NAME}],
                      [{'type': 'function', 'name': 'exec_command'}, {'type': 'mcp'}]):
            with self.subTest(tools=tools), key_fixture() as (work, _, _):
                work.create_file('action-canary.json', b'{"version":1,"port":12345}')
                fixture = mcp.UnsupportedMcpFixture(work)
                with self.assertRaises(Refused):
                    fixture.response(json.dumps({'tools': tools}).encode())
                fixture.finish()
                self.assertFalse(fixture.state['fixed_response_sent'])

    def test_missing_or_wrong_typed_port_refuses(self):
        with key_fixture() as (work, _, _):
            with self.assertRaises((Refused, OSError)):
                mcp.UnsupportedMcpFixture(work)
        with key_fixture() as (work, _, _):
            work.create_file('action-canary.json', b'{"version":1,"port":true}')
            with self.assertRaises(Refused):
                mcp.UnsupportedMcpFixture(work)


if __name__ == '__main__':
    unittest.main()
