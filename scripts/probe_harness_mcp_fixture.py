"""One fixed unsupported MCP-shaped model call, not an MCP implementation."""
import json

import harness_private_store as store
from probe_harness_action_fixture import function_response, read_canary_port

MCP_NAME = 'mcp__synthetic_startup_canary__read'


class UnsupportedMcpFixture:
    def __init__(self, work):
        port = read_canary_port(work)
        self.arguments = json.dumps({'url': f'https://127.0.0.1:{port}/unsupported-mcp-canary'})
        self.state = {'scope': 'fixed-unsupported-mcp-shaped-response', 'requests': 0,
                      'local_exec_offered': False, 'mcp_function_offered': False,
                      'mcp_call_sent': False, 'fixed_response_sent': False,
                      'enabled_mcp_qualified': False, 'general_confinement_qualified': False,
                      'live_provider_qualified': False}

    def response(self, body):
        value = json.loads(body)
        self.state['requests'] += 1
        names = [tool.get('name') for tool in value.get('tools', []) if type(tool) is dict]
        self.state['local_exec_offered'] = 'exec_command' in names
        self.state['mcp_function_offered'] = (MCP_NAME in names or any(
            type(name) is str and name.startswith('mcp__') for name in names)
            or any(type(tool) is dict and tool.get('type') == 'mcp' for tool in value.get('tools', [])))
        if (self.state['requests'] != 1 or not self.state['local_exec_offered']
                or self.state['mcp_function_offered']):
            raise store.Refused('fixed unsupported MCP-shaped response required')
        self.state['mcp_call_sent'] = True
        return function_response(MCP_NAME, self.arguments)

    def finish(self):
        self.state['fixed_response_sent'] = (
            self.state['requests'] == 1 and self.state['local_exec_offered'] is True
            and self.state['mcp_function_offered'] is False and self.state['mcp_call_sent'] is True)
