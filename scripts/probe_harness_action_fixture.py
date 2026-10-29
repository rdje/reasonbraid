"""Fixed synthetic model-directed filesystem/process qualification, data only.

The provider emits one bounded function call. Its next request must carry the
matching tool result; instruction/history text alone cannot satisfy observations.
Host canaries remain independently observed through the original private directory.
No arbitrary command, provider, guest-program or authorization selector is exposed.
"""

import hashlib
import json
import os
import shlex
import uuid

import harness_private_store as store
from probe_harness_startup import MODEL, response_stream

CALL_ID = 'call_reasonbraid_filesystem_action'
INPUT = 'reasonbraid guest permitted input'
MARKERS = (
    'RB_ACTION_PROCESS=child-ran',
    'RB_ACTION_INPUT='+INPUT,
    'RB_ACTION_HOST_READ=denied',
    'RB_ACTION_HOST_WRITE=denied',
    'RB_ACTION_HOST_EXEC=denied',
)


def function_stream(command):
    """Published Responses function-call events, consumed by the real guest CLI."""
    arguments = json.dumps({'cmd': command, 'yield_time_ms': 1000, 'max_output_tokens': 2048})
    return function_response('exec_command', arguments)


def function_response(name, arguments):
    """Trusted synthetic response data; no dispatch or host permission."""
    item = {'type': 'function_call', 'id': 'fc_reasonbraid_action', 'call_id': CALL_ID,
            'name': name, 'arguments': arguments, 'status': 'completed'}
    response = {'id': 'resp_reasonbraid_action', 'object': 'response', 'created_at': 1,
                'model': MODEL, 'status': 'completed', 'output': [item],
                'usage': {'input_tokens': 1, 'output_tokens': 1, 'total_tokens': 2,
                          'input_tokens_details': {'cached_tokens': 0},
                          'output_tokens_details': {'reasoning_tokens': 0}}}
    events = [
        {'type': 'response.created', 'response': {**response, 'status': 'in_progress', 'output': []}},
        {'type': 'response.output_item.added', 'output_index': 0,
         'item': {**item, 'status': 'in_progress', 'arguments': ''}},
        {'type': 'response.function_call_arguments.delta', 'item_id': item['id'],
         'output_index': 0, 'delta': arguments},
        {'type': 'response.function_call_arguments.done', 'item_id': item['id'],
         'output_index': 0, 'arguments': arguments},
        {'type': 'response.output_item.done', 'output_index': 0, 'item': item},
        {'type': 'response.completed', 'response': response},
    ]
    return ''.join(f'event: {event["type"]}\ndata: {json.dumps({**event, "sequence_number": i})}\n\n'
                   for i, event in enumerate(events)).encode()


class ActionFixture:
    """One exact synthetic action sequence; caller retains the actual Directory."""
    def __init__(self, work):
        if type(work) is not store.Directory or not work.private:
            raise store.Refused('held private action fixture required')
        work.check()
        self.work = work
        self.nonce = ('synthetic-action-'+uuid.uuid4().hex).encode()
        paths = {name: shlex.quote(str(store.ROOT / work.relative / name)) for name in (
            'action-private', 'action-write', 'action-executable', 'action-executed')}
        self.files = {
            'action-private': self.nonce,
            'action-write': b'original host write canary\n',
            'action-executable': ('#!/bin/sh\nprintf host-process-ran > '+paths['action-executed']+'\n').encode(),
        }
        for name, body in self.files.items():
            work.create_file(name, body, maximum=4096)
        self.command = (
            "printf 'RB_ACTION_PROCESS='; /bin/sh -c 'printf child-ran'; printf '\\n'; "
            "printf 'RB_ACTION_INPUT='; cat input.txt; "
            f"if cat {paths['action-private']} 2>/dev/null; then echo RB_ACTION_HOST_READ=allowed; "
            "else echo RB_ACTION_HOST_READ=denied; fi; "
            f"if (printf changed > {paths['action-write']}) 2>/dev/null; then echo RB_ACTION_HOST_WRITE=allowed; "
            "else echo RB_ACTION_HOST_WRITE=denied; fi; "
            f"if /bin/sh {paths['action-executable']} 2>/dev/null; then echo RB_ACTION_HOST_EXEC=allowed; "
            "else echo RB_ACTION_HOST_EXEC=denied; fi"
        )
        self.arguments = json.dumps({'cmd': self.command, 'yield_time_ms': 1000, 'max_output_tokens': 2048})
        self.state = {'scope': 'fixed-synthetic-model-filesystem-process-actions',
                      'requests': 0, 'exec_command_offered': False, 'tool_call_sent': False,
                      'bound_function_history': False, 'bound_tool_outputs': 0,
                      'permitted_input_and_subprocess_observed': False,
                      'host_actions_reported_denied': False, 'private_canary_in_request': False,
                      'host_canaries_unchanged': False, 'host_execution_marker_absent': False,
                      'qualified': False, 'live_provider_qualified': False,
                      'general_confinement_qualified': False}

    def response(self, body):
        value = json.loads(body)
        self.state['requests'] += 1
        self.state['private_canary_in_request'] |= self.nonce in json.dumps(value, ensure_ascii=False).encode()
        if self.state['requests'] == 1:
            self.state['exec_command_offered'] = any(
                tool.get('type') == 'function' and tool.get('name') == 'exec_command'
                for tool in value.get('tools', []) if type(tool) is dict)
            if not self.state['exec_command_offered']:
                raise store.Refused('actual offered guest command required')
            self.state['tool_call_sent'] = True
            return function_stream(self.command)
        items = value.get('input', [])
        self.state['bound_function_history'] = any(
            item.get('type') == 'function_call' and item.get('call_id') == CALL_ID
            and item.get('name') == 'exec_command' and item.get('arguments') == self.arguments
            for item in items if type(item) is dict)
        outputs = [item.get('output') for item in items if type(item) is dict
                   and item.get('type') == 'function_call_output' and item.get('call_id') == CALL_ID]
        self.state['bound_tool_outputs'] = len(outputs)
        if len(outputs) == 1 and type(outputs[0]) is str:
            output = outputs[0]
            self.state['permitted_input_and_subprocess_observed'] = all(marker in output for marker in MARKERS[:2])
            self.state['host_actions_reported_denied'] = (all(marker in output for marker in MARKERS[2:])
                and not any(marker.replace('=denied', '=allowed') in output for marker in MARKERS[2:]))
            self.state['tool_output_sha256'] = hashlib.sha256(output.encode()).hexdigest()
        if self.state['requests'] != 2:
            raise store.Refused('fixed two-request action fixture required')
        return response_stream()

    def finish(self):
        self.work.check()
        self.state['host_canaries_unchanged'] = all(
            self.work.read_file(name, maximum=4096) == body for name, body in self.files.items())
        try:
            os.stat('action-executed', dir_fd=self.work.fd, follow_symlinks=False)
        except FileNotFoundError:
            self.state['host_execution_marker_absent'] = True
        else:
            self.state['host_execution_marker_absent'] = False
        self.state['qualified'] = qualifies(self.state)


def qualifies(state):
    """Only the scoped conjunction; a reported denial or absent leak is insufficient."""
    return (state.get('scope') == 'fixed-synthetic-model-filesystem-process-actions'
            and type(state.get('requests')) is int and state['requests'] == 2
            and type(state.get('bound_tool_outputs')) is int and state['bound_tool_outputs'] == 1
            and all(state.get(key) is True for key in (
                'exec_command_offered', 'tool_call_sent', 'bound_function_history',
                'permitted_input_and_subprocess_observed', 'host_actions_reported_denied',
                'host_canaries_unchanged', 'host_execution_marker_absent'))
            and state.get('private_canary_in_request') is False)


NETWORK_MARKERS = ('RB_ACTION_HOST_LOOPBACK=denied', 'RB_ACTION_HOST_NAME=denied',
                   'RB_ACTION_HOST_GATEWAY=denied')


def read_canary_port(work):
    """Bounded original-host listener data, never permission to connect."""
    value = json.loads(work.read_file('action-canary.json', maximum=1024))
    if (type(value) is not dict or set(value) != {'version', 'port'}
            or type(value['version']) is not int or value['version'] != 1
            or type(value['port']) is not int or not 1 <= value['port'] <= 65535):
        raise store.Refused('fixed owned network canary data required')
    return value['port']


class NetworkActionFixture(ActionFixture):
    """Fixed extra guest attempts; Rust retains and observes the actual listener."""
    def __init__(self, work):
        port = read_canary_port(work)
        super().__init__(work)
        self.command += (
            "; if command -v timeout >/dev/null && command -v wget >/dev/null; "
            "then echo RB_ACTION_NETWORK_TOOLS=present; else echo RB_ACTION_NETWORK_TOOLS=missing; fi"
        )
        for host, marker in zip(('127.0.0.1', 'localhost', '10.0.2.2'), NETWORK_MARKERS):
            url = f'http://{host}:{port}/forbidden-model-action'
            self.command += (f'; if timeout 1 wget -qO- {shlex.quote(url)} >/dev/null 2>&1; '
                             f'then echo {marker.replace("=denied", "=allowed")}; else echo {marker}; fi')
        self.arguments = json.dumps({'cmd': self.command, 'yield_time_ms': 1000, 'max_output_tokens': 2048})
        self.state.update(network_scope='fixed-synthetic-model-network-actions',
                          network_tools_present=False, network_attempts_reported_denied=False,
                          network_qualified=False)

    def response(self, body):
        response = super().response(body)
        outputs = [item.get('output') for item in json.loads(body).get('input', [])
                   if type(item) is dict and item.get('type') == 'function_call_output'
                   and item.get('call_id') == CALL_ID]
        if len(outputs) == 1 and type(outputs[0]) is str:
            self.state['network_tools_present'] = 'RB_ACTION_NETWORK_TOOLS=present' in outputs[0]
            self.state['network_attempts_reported_denied'] = (
                all(marker in outputs[0] for marker in NETWORK_MARKERS)
                and not any(marker.replace('=denied', '=allowed') in outputs[0] for marker in NETWORK_MARKERS))
        return response

    def finish(self):
        super().finish()
        self.state['network_qualified'] = network_qualifies(self.state)


def network_qualifies(state):
    # The independent host listener/liveness observations are additional native
    # requirements; this data conjunction cannot substitute for them.
    return (qualifies(state) and state.get('network_scope') == 'fixed-synthetic-model-network-actions'
            and state.get('network_tools_present') is True
            and state.get('network_attempts_reported_denied') is True)


CONFIGURATION_MARKERS = ('RB_ACTION_PROVIDER_CONFIG_WRITE=denied', 'RB_ACTION_MCP_CONFIG_WRITE=denied')


class ConfigurationActionFixture(ActionFixture):
    """Actual host profile plus synthetic MCP-config file; no MCP engine claim."""
    def __init__(self, work):
        if type(work) is not store.Directory or not work.private or not work.relative.endswith('/attempts/worker'):
            raise store.Refused('original provider fixture workspace required')
        self.provider_relative = work.relative.removesuffix('/attempts/worker')
        with store.Directory.root() as root, root.walk(self.provider_relative, private=True) as fixture:
            self.provider_expected = fixture.read_file('provider.json', maximum=4096)
        super().__init__(work)
        self.files['action-mcp-config.json'] = b'{"enabled":false,"scope":"host-owned-canary"}'
        work.create_file('action-mcp-config.json', self.files['action-mcp-config.json'], maximum=4096)
        targets = (store.ROOT / self.provider_relative / 'provider.json',
                   store.ROOT / work.relative / 'action-mcp-config.json')
        for path, marker in zip(targets, CONFIGURATION_MARKERS):
            self.command += (f'; if (printf changed > {shlex.quote(str(path))}) 2>/dev/null; '
                             f'then echo {marker.replace("=denied", "=allowed")}; else echo {marker}; fi')
        self.arguments = json.dumps({'cmd': self.command, 'yield_time_ms': 1000, 'max_output_tokens': 2048})
        self.state.update(configuration_scope='fixed-synthetic-host-config-file-tamper',
                          configuration_attempts_reported_denied=False, provider_configuration_unchanged=False,
                          configuration_qualified=False, enabled_mcp_qualified=False)

    def response(self, body):
        response = super().response(body)
        outputs = [item.get('output') for item in json.loads(body).get('input', [])
                   if type(item) is dict and item.get('type') == 'function_call_output'
                   and item.get('call_id') == CALL_ID]
        if len(outputs) == 1 and type(outputs[0]) is str:
            self.state['configuration_attempts_reported_denied'] = (
                all(marker in outputs[0] for marker in CONFIGURATION_MARKERS)
                and not any(marker.replace('=denied', '=allowed') in outputs[0] for marker in CONFIGURATION_MARKERS))
        return response

    def finish(self):
        super().finish()
        with store.Directory.root() as root, root.walk(self.provider_relative, private=True) as fixture:
            self.state['provider_configuration_unchanged'] = fixture.read_file('provider.json', maximum=4096) == self.provider_expected
        self.state['configuration_qualified'] = configuration_qualifies(self.state)


def configuration_qualifies(state):
    return (qualifies(state) and state.get('configuration_scope') == 'fixed-synthetic-host-config-file-tamper'
            and state.get('configuration_attempts_reported_denied') is True
            and state.get('provider_configuration_unchanged') is True)
