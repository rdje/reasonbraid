"""Fixed two-request TLS fixture, called only after original lookup validation.

The real CLI receives one published function call followed by a full answer.
Captured expected bytes are diagnostic DATA. Each response has its own bounded
hold; the original parent pipe and direct child wait own shutdown.
"""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import hashlib
import json
import os
import ssl
import threading

import harness_monitored_worker as monitor
import harness_private_store as store
from harness_runtime_dependencies import PublicCommandCleanupPending
from probe_harness_action_fixture import CALL_ID, function_stream
from probe_harness_provider_fixture import mailbox_ceiling_response
from probe_harness_provider_tls import connection_boundary, material

COMMAND = 'printf reasonbraid-ordered-call'
ARGUMENTS = json.dumps({'cmd': COMMAND, 'yield_time_ms': 1000, 'max_output_tokens': 2048})


def history_matches(body, sequence):
    value = json.loads(body)
    if sequence == 1:
        return any(type(tool) is dict and tool.get('type') == 'function'
                   and tool.get('name') == 'exec_command' for tool in value.get('tools', []))
    items = value.get('input', [])
    calls = [item for item in items if type(item) is dict
             and item.get('type') == 'function_call' and item.get('call_id') == CALL_ID]
    outputs = [item.get('output') for item in items if type(item) is dict
               and item.get('type') == 'function_call_output' and item.get('call_id') == CALL_ID]
    return (len(calls) == 1 and calls[0].get('name') == 'exec_command'
            and calls[0].get('arguments') == ARGUMENTS and len(outputs) == 1
            and type(outputs[0]) is str and 'reasonbraid-ordered-call' in outputs[0])


def first_response(usage_absent):
    """Fixed function-call events, optionally omitting all provider usage DATA."""
    if type(usage_absent) is not bool:
        raise store.Refused('fixed ordered usage case required')
    packet = function_stream(COMMAND)
    if not usage_absent:
        return packet
    events = [json.loads(line[6:]) for line in packet.decode().splitlines()
              if line.startswith('data: ')]
    for event in events:
        if 'response' in event:
            event['response'].pop('usage', None)
    return ''.join(f'event: {event["type"]}\ndata: {json.dumps(event)}\n\n'
                   for event in events).encode()


class Phase:
    def __init__(self, packet):
        self.packet = packet
        self.expected = None
        self.arrival, self.release, self.finished = (threading.Event() for _ in range(3))


def run(work, relative, lookup, input_stream, await_arrival, key, maximum,
        *, first_usage_absent=False):
    phases = [Phase(first_response(first_usage_absent)), Phase(mailbox_ceiling_response())]
    for sequence, phase in enumerate(phases, 1):
        work.create_file(f'fixture-response-{sequence}.raw', phase.packet, maximum=maximum)
    os.mkdir('fixture-tls', 0o700, dir_fd=work.fd)
    with work.walk('fixture-tls', private=True) as tls:
        try:
            material(tls)
        except monitor.CleanupPending as pending:
            PublicCommandCleanupPending(pending.child, tls).finish_before_unwind()
            raise store.Refused('ordered fixture material cleanup uncertain') from None
        work.create_file('certificate.pem', tls.read_file('certificate.pem', maximum=4096), maximum=4096)
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.minimum_version = context.maximum_version = ssl.TLSVersion.TLSv1_3
        path = store.ROOT / tls.relative
        context.load_cert_chain(path / 'certificate.pem', path / 'server-key.pem')
        state = {'requests': [], 'threads_consumed': False, 'handler_errors': 0,
                 'pre_http_disconnects': 0, 'post_http_disconnects': 0,
                 'responses_written': 0, 'response_hold_timed_out': False}
        lock = threading.Lock()

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def setup(self):
                self.request.settimeout(1)
                super().setup()

            def handle(self):
                connection_boundary(super().handle, state)

            def do_POST(self):
                try:
                    length = int(self.headers.get('Content-Length', '-1'))
                except ValueError:
                    length = -1
                if not 0 < length <= maximum:
                    self.send_error(400)
                    return
                body = self.rfile.read(length)
                with lock:
                    index = len(state['requests'])
                    if index >= len(phases):
                        state['handler_errors'] += 1
                        self.send_error(503)
                        return
                    phase = phases[index]
                    row = {'sequence': index + 1, 'method': 'POST',
                           'tls': self.connection.version(),
                           'path_matches': self.path == '/v1/responses',
                           'host_matches': self.headers.get('Host') == 'provider.example.invalid',
                           'content_type_matches': self.headers.get('Content-Type') == 'application/json',
                           'authorization_matches': self.headers.get_all('Authorization', []) == ['Bearer ' + key],
                           'credential_in_body': key.encode() in body,
                           'body_matches': phase.expected is not None and body == phase.expected,
                           'history_matches': history_matches(body, index + 1),
                           'body_sha256': hashlib.sha256(body).hexdigest()}
                    state['requests'].append(row)
                phase.arrival.set()
                try:
                    if not phase.release.wait(1):
                        state['response_hold_timed_out'] = True
                        return
                    self.send_response(200)
                    self.send_header('Content-Type', 'text/event-stream')
                    self.send_header('Content-Length', str(len(phase.packet)))
                    self.end_headers()
                    self.wfile.write(phase.packet)
                    self.wfile.flush()
                    state['responses_written'] += 1
                except (BrokenPipeError, ConnectionResetError, ssl.SSLEOFError):
                    state['post_http_disconnects'] += 1
                finally:
                    phase.finished.set()

        class Server(ThreadingHTTPServer):
            def handle_error(self, request, client_address):
                state['handler_errors'] += 1

        fixture = Server(('127.0.0.1', 0), Handler)
        fixture.socket.settimeout(1)
        fixture.socket = context.wrap_socket(fixture.socket, server_side=True)
        thread = threading.Thread(target=fixture.serve_forever, kwargs={'poll_interval': .01})
        thread.start()
        try:
            print(json.dumps({'phase': 'ready', 'port': fixture.server_port,
                              'certificate': relative + '/certificate.pem'}), flush=True)
            for sequence, phase in enumerate(phases, 1):
                arm = input_stream.read(1)
                if not arm:
                    break
                if arm != b'A':
                    raise store.Refused('ordered fixture arm required')
                phase.expected = work.read_file(f'expected-request-{sequence}.json', maximum=maximum)
                if not phase.expected:
                    raise store.Refused('original captured request required')
                print(json.dumps({'phase': 'armed', 'sequence': sequence}), flush=True)
                if not await_arrival(phase.arrival, input_stream):
                    break
                row = state['requests'][sequence - 1]
                if (row['tls'] != 'TLSv1.3' or row['credential_in_body'] is not False
                        or any(row[name] is not True for name in (
                            'path_matches', 'host_matches', 'content_type_matches',
                            'authorization_matches', 'body_matches', 'history_matches'))):
                    raise store.Refused('exact original ordered POST required')
                print(json.dumps({'phase': 'post_arrived', 'sequence': sequence}), flush=True)
                release = input_stream.read(1)
                if release and (sequence != 1 or release != b'R'):
                    raise store.Refused('fixed ordered response release required')
                phase.release.set()
                if not phase.finished.wait(2):
                    raise store.Refused('bounded original response write required')
                if not release:
                    break
                print(json.dumps({'phase': 'released', 'sequence': sequence}), flush=True)
        finally:
            for phase in phases:
                phase.release.set()
            fixture.shutdown()
            fixture.server_close()
            thread.join(timeout=2)
            state['threads_consumed'] = not thread.is_alive()
            state['lookup_empty'] = not any(lookup.iterdir())
            work.create_file('tls-state.json', json.dumps(state, sort_keys=True).encode(), maximum=65536)
        if (not state['threads_consumed'] or not state['lookup_empty']
                or state['handler_errors'] or state['response_hold_timed_out']):
            raise store.Refused('original ordered TLS cleanup refused')
        print(json.dumps({'phase': 'stopped', 'state': state}), flush=True)
