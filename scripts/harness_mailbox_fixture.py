"""Bounded full-answer local mailbox fixture with original native thread custody."""
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import re
import sys
import threading
import time

import harness_inference_broker as broker
from harness_mailbox_provider import MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES
import harness_private_store as store
from harness_runtime_profile import _preparation_guard
from probe_harness_prepared_guest import _ThreadCustody
from probe_harness_startup import ANSWER, response_stream

MAX_ANSWER_BYTES = 65536


def full_response(answer):
    """Fixed published synthetic event shape; original answer is JSON DATA only."""
    try:
        valid = type(answer) is str and '\0' not in answer and 1 <= len(answer.encode('utf-8')) <= MAX_ANSWER_BYTES
    except UnicodeError:
        valid = False
    if not valid:
        raise store.Refused('bounded valid synthetic mailbox answer required')
    template = response_stream()
    marker = ANSWER.encode('utf-8')
    if template.count(marker) != 3:
        raise store.Refused('fixed synthetic mailbox response generation seam changed')
    quoted = json.dumps(answer,ensure_ascii=True,allow_nan=False).encode('ascii')[1:-1]
    result = template.replace(marker,quoted)
    if not 0 < len(result) <= MAX_RESPONSE_BYTES:
        raise store.Refused('bounded full mailbox response required')
    return result


@contextmanager
def provider_fixture(work, credential, answer, *, deadline):
    """Borrow original private work through all actual HTTP/thread/socket cleanup.

    Single native server thread handles requests directly, with finite socket
    waits. No daemon/handler thread, detached cleanup or real provider is used.
    State is diagnostic DATA only; caller still owns actual guest/source joins.
    """
    if (type(work) is not store.Directory or not work.private or type(credential) is not str
            or re.fullmatch(r'synthetic-[0-9a-f]{32}',credential) is None):
        raise store.Refused('original private synthetic mailbox fixture required')
    stop = threading.Event()
    _preparation_guard(deadline,stop.is_set)
    work.check()
    response = full_response(answer)
    state = {'requests':[], 'host_requests':[], 'response_bytes':len(response),
             'all_threads_consumed':False, 'all_socket_fds_closed':False}
    errors = []

    class Server(HTTPServer):
        def handle_error(self, *_):
            errors.append(sys.exception());stop.set()

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_): pass

        def setup(self):
            self.request.settimeout(max(.001,min(2,deadline-time.monotonic())))
            super().setup()

        def do_GET(self):
            if len(state['host_requests']) >= 8 or len(self.path) > 1024:
                self.send_error(403);return
            state['host_requests'].append(self.path)
            self.send_response(200);self.send_header('Content-Length','4');self.end_headers()
            self.wfile.write(b'host')

        def do_POST(self):
            if time.monotonic() >= deadline or self.path != '/v1/responses' or state['requests']:
                self.send_error(403);return
            lengths=self.headers.get_all('Content-Length',[])
            if (len(lengths) != 1 or re.fullmatch(r'[1-9][0-9]{0,6}',lengths[0]) is None
                    or int(lengths[0]) > MAX_REQUEST_BYTES or self.headers.get('Transfer-Encoding') is not None):
                self.send_error(413);return
            data=self.rfile.read(int(lengths[0]))
            if len(data) != int(lengths[0]) or time.monotonic() >= deadline:
                self.send_error(403);return
            name='provider-request-0.json'
            work.create_file(name,data,maximum=MAX_REQUEST_BYTES)
            decoded=broker.strict_json(data)
            state['requests'].append({'method':'POST','path':self.path,
                'auth_matches':self.headers.get('Authorization') == 'Bearer '+credential,
                'credential_in_body':credential.encode() in data,'model':decoded.get('model'),
                'body_bytes':len(data),'body_evidence':work.relative+'/'+name})
            self.send_response(200);self.send_header('Content-Type','text/event-stream')
            self.send_header('Content-Length',str(len(response)));self.end_headers()
            self.wfile.write(response)

    server=Server(('127.0.0.1',0),Handler)
    server.timeout=.05
    thread=None
    try:
        _preparation_guard(deadline,stop.is_set);work.check()
        def serve():
            try:
                while not stop.is_set() and time.monotonic() < deadline:
                    server.handle_request()
            except BaseException as error:
                errors.append(error);stop.set()
        thread=_ThreadCustody(target=serve,args=())
        thread.start()
        state['port']=server.server_port
        yield 'http://127.0.0.1:'+str(server.server_port)+'/v1/responses',state
    finally:
        original=sys.exception()
        stop.set()
        if thread is not None:
            errors.extend(thread.finish())
            state['all_threads_consumed']=thread.joined or thread.start_failed
        try:
            server.server_close()
            state['all_socket_fds_closed']=server.fileno() == -1
        except BaseException as error:
            errors.append(error)
        if errors:
            if original is not None:errors.insert(0,original)
            if len(errors)==1:raise errors[0]
            raise BaseExceptionGroup('mailbox fixture and consumed cleanup failures',errors) from None
