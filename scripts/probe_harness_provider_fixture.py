#!/usr/bin/env python3
"""One actual synthetic Authorization POST to an owned TLS1.3 fixture only."""

from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import hashlib
import json
import os
import ssl
import sys
import threading
import time
from unittest.mock import patch
import uuid

import harness_monitored_worker as monitor
import harness_private_store as store
import harness_provider_fixture as transport
from harness_provider_credentials import CredentialLease, ValidatedRequest
from harness_provider_profile import QualifiedProviderProfile
from harness_provider_stdin import CredentialStdin
from harness_guest_assets import PROFILE_ID
from probe_harness_provider_tls import material, connection_boundary, completed
from probe_harness_startup import MODEL, response_stream

RESPONSE_CASES = ('positive','raw-key','escaped-value','escaped-key','status','redirect','type','duplicate','partial','oversize')

TASK_ANSWERS = ('reasonbraid alpha task response', 'reasonbraid beta task response')
# Fixed held mailbox fixture DATA: exactly 65,536 UTF-8 bytes, including edge
# whitespace and a multibyte scalar crossing a 1,500-byte wire-chunk boundary.
MAILBOX_CEILING_ANSWER = '\r\n' + '\u20ac' * 21843 + '\t x\r\n'
MAILBOX_USAGE_CASES = ('unknown', 'absent', 'zero', 'over-input', 'over-output')


def mailbox_ceiling_response():
    from harness_mailbox_fixture import full_response
    return full_response(MAILBOX_CEILING_ANSWER)


def mailbox_usage_response(case):
    """Fixed held DATA: partial usage, omitted usage, zero or over-bound counts."""
    if type(case) is not str or case not in MAILBOX_USAGE_CASES:
        raise store.Refused('fixed mailbox usage fixture required')
    usage = {'total_tokens': 73, 'input_tokens_details': {'cached_tokens': 7},
             'output_tokens_details': {'reasoning_tokens': 11}}
    if case == 'zero':
        usage.update(input_tokens=0, output_tokens=0)
    elif case in ('over-input', 'over-output'):
        input_tokens, output_tokens = (11, 1) if case == 'over-input' else (1, 2049)
        usage = {'input_tokens': input_tokens, 'output_tokens': output_tokens,
                 'total_tokens': input_tokens+output_tokens,
                 'input_tokens_details': {'cached_tokens': 0},
                 'output_tokens_details': {'reasoning_tokens': 0}}
    events = [json.loads(line[6:]) for line in response_stream().decode().splitlines()
              if line.startswith('data: ')]
    for event in events:
        if type(event.get('response')) is dict:
            if case == 'absent':
                # A successful CLI turn can omit usage entirely. A present
                # object missing required counts remains a separate source-only
                # fixture; never supply invented counts to make it acceptable.
                event['response'].pop('usage', None)
            else:
                event['response']['usage'] = usage
    return ''.join(f'event: {event["type"]}\ndata: {json.dumps(event)}\n\n'
                   for event in events).encode()


class FixedTaskResponses:
    """Two fixed fixture data responses, never a source grant or callback."""
    def __init__(self):
        self._packets = tuple(response_stream(answer=answer) for answer in TASK_ANSWERS)
        self._next = 0
        self._lock = threading.Lock()

    def next_response(self):
        with self._lock:
            if self._next >= len(self._packets):
                raise store.Refused('fixed task answer sequence exhausted')
            index = self._next
            self._next += 1
            return index, self._packets[index]


def response_case(case, value):
    """Trusted fixed synthetic response controls, never arbitrary provider data."""
    if type(case) is not str or case not in RESPONSE_CASES:
        raise store.Refused('fixed response fixture required')
    body = response_stream()
    if case == 'raw-key':
        body = b'data: '+json.dumps({'type':'response.completed','text':value}).encode()+b'\n\n'
    elif case in ('escaped-value','escaped-key'):
        escaped = ''.join('\\u%04x'%ord(c) for c in value)
        payload = ('"text":"'+escaped+'"') if case=='escaped-value' else ('"'+escaped+'":"hidden"')
        body = ('data: {"type":"response.completed",'+payload+'}\n\n').encode()
    elif case == 'duplicate': body=b'data: {"type":"response.completed","type":"response.created"}\n\n'
    elif case == 'partial': body=body[:-1]
    elif case == 'oversize': body=b'x'*(transport.OUTPUT_BYTES+64)
    return (500 if case=='status' else 302 if case=='redirect' else 200,
            'application/json' if case=='type' else 'text/event-stream',body)


def missing_task_answer_response():
    """Fixed successful Responses turn with no agent message, not empty text.

    Used only by the explicit synthetic task-loss fixture. Source HTTP/SSE can
    complete while original bounded task-answer projection must still refuse.
    """
    response = {'id':'resp_missing_task_answer','object':'response','created_at':1,
                'model':MODEL,'status':'completed','output':[],
                'usage':{'input_tokens':1,'output_tokens':0,'total_tokens':1,
                         'input_tokens_details':{'cached_tokens':0},
                         'output_tokens_details':{'reasoning_tokens':0}}}
    events = [
        {'type':'response.created','response':{**response,'status':'in_progress'}},
        {'type':'response.completed','response':response},
    ]
    return ''.join(f'event: {event["type"]}\ndata: {json.dumps({**event,"sequence_number":i})}\n\n'
                   for i,event in enumerate(events)).encode()


def redirect_location(case, port):
    if port is None:
        return 'https://forbidden.example.invalid/forbidden-follow' if case == 'redirect' else None
    if case != 'redirect' or type(port) is not int or not 1 <= port <= 65535:
        raise store.Refused('fixed redirect canary port required')
    return f'https://127.0.0.1:{port}/forbidden-follow'


@contextmanager
def server(work, request, value, case='positive', *, tls_version='1.3', tls_directory=None, arrival=None, release=None, action_mode=None, redirect_port=None, missing_task_answer=False, distinct_task_answers=False, mailbox_answer=None, held_mailbox_ceiling=False, held_mailbox_usage=None):
    if (type(held_mailbox_ceiling) is not bool or held_mailbox_ceiling and
            (case != 'positive' or tls_version != '1.3' or arrival is None or release is None
             or action_mode is not None or redirect_port is not None
             or missing_task_answer or distinct_task_answers or mailbox_answer is not None
             or held_mailbox_usage is not None)):
        raise store.Refused('fixed held full mailbox response fixture required')
    if held_mailbox_usage is not None and (
            type(held_mailbox_usage) is not str or held_mailbox_usage not in MAILBOX_USAGE_CASES
            or case != 'positive' or tls_version != '1.3' or arrival is None or release is None
            or action_mode is not None or redirect_port is not None or missing_task_answer
            or distinct_task_answers or mailbox_answer is not None or held_mailbox_ceiling):
        raise store.Refused('fixed held mailbox usage response fixture required')
    if mailbox_answer is not None:
        from harness_mailbox_request_inputs import MailboxValidatedRequest
        from harness_mailbox_fixture import full_response
        if (type(request) is not MailboxValidatedRequest or case != 'positive'
                or tls_version != '1.3' or action_mode is not None
                or arrival is not None or release is not None or redirect_port is not None
                or missing_task_answer or distinct_task_answers):
            raise store.Refused('fixed unheld mailbox answer fixture required')
        mailbox_response = full_response(mailbox_answer)
    else:
        mailbox_response = None
    if (type(distinct_task_answers) is not bool or distinct_task_answers and
            (case != 'positive' or tls_version != '1.3' or action_mode is not None
             or arrival is not None or release is not None or missing_task_answer
             or redirect_port is not None)):
        raise store.Refused('fixed unheld two-task response fixture required')
    if (type(missing_task_answer) is not bool or missing_task_answer and
            (case != 'positive' or action_mode is not None or arrival is not None)):
        raise store.Refused('fixed unheld missing-task-answer fixture required')
    status, content_type, response = response_case(case, value)
    if missing_task_answer:
        response = missing_task_answer_response()
    if mailbox_response is not None:
        response = mailbox_response
    if held_mailbox_ceiling:
        response = mailbox_ceiling_response()
    if held_mailbox_usage is not None:
        response = mailbox_usage_response(held_mailbox_usage)
    location = redirect_location(case, redirect_port)
    if action_mode is not None and (type(action_mode) is not str
            or action_mode not in ('filesystem', 'network', 'configuration', 'unsupported-mcp')
            or case != 'positive' or arrival is not None):
        raise store.Refused('fixed unheld positive action fixture required')
    action = None
    if action_mode is not None:
        from probe_harness_action_fixture import ActionFixture, NetworkActionFixture, ConfigurationActionFixture
        from probe_harness_mcp_fixture import UnsupportedMcpFixture
        action = {'filesystem': ActionFixture, 'network': NetworkActionFixture,
                  'configuration': ConfigurationActionFixture, 'unsupported-mcp': UnsupportedMcpFixture}[action_mode](work)
    if type(tls_version) is not str or tls_version not in ('1.3','1.2-only'):
        raise store.Refused('fixed TLS version fixture required')
    if (arrival is None) != (release is None) or (arrival is not None and
            (type(arrival) is not threading.Event or type(release) is not threading.Event or arrival.is_set() or release.is_set())):
        raise store.Refused('fresh paired fixture events required')
    material_work = work if tls_directory is None else tls_directory
    if type(material_work) is not store.Directory or not material_work.private:
        raise store.Refused('private TLS fixture material required')
    material_work.check()
    with store.Directory.root() as anchor:
        if not material_work.still_named_by(anchor): raise store.Refused('TLS fixture material changed')
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.minimum_version = context.maximum_version = (ssl.TLSVersion.TLSv1_2 if tls_version=='1.2-only' else ssl.TLSVersion.TLSv1_3)
    path = store.ROOT / material_work.relative
    context.load_cert_chain(path/'certificate.pem', path/'server-key.pem')
    state = {'requests':[], 'threads_consumed':False, 'handler_errors':0, 'pre_http_disconnects':0,
             'post_http_disconnects':0, 'response_hold_observed':False, 'response_hold_released':False, 'response_hold_timed_out':False,
             'response_status':status, 'responses_written':0, 'redirect_canary_selected':redirect_port is not None}
    task_responses = FixedTaskResponses() if distinct_task_answers else None
    if task_responses is not None:
        state['task_answers_refused'] = 0

    if action is not None:
        state['actions'] = action.state

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_): pass
        def setup(self):
            self.request.settimeout(1)
            super().setup()
        def handle(self): connection_boundary(super().handle, state)
        def do_POST(self):
            try: length = int(self.headers.get('Content-Length', '-1'))
            except ValueError: length = -1
            if not 0 < length <= 2*1024*1024: self.send_error(400); return
            body = self.rfile.read(length)
            auth = self.headers.get_all('Authorization', [])
            observed = {'method':'POST', 'path_matches':self.path=='/v1/responses',
                'host_matches':self.headers.get('Host')==transport.HOST, 'tls':self.connection.version(),
                'body_matches':body==request.encoded, 'content_type_matches':self.headers.get('Content-Type')=='application/json',
                'body_sha256':hashlib.sha256(body).hexdigest(),
                'authorization_matches':auth==['Bearer '+value], 'credential_in_body':value.encode() in body}
            state['requests'].append(observed)
            if arrival is not None:
                state['response_hold_observed']=True;arrival.set()
                state['response_hold_released']=release.wait(1)
                if not state['response_hold_released']:
                    state['response_hold_timed_out']=True;return
            try:
                current_response = response if action is None else action.response(body)
                if task_responses is not None:
                    try:
                        index, current_response = task_responses.next_response()
                    except store.Refused:
                        state['task_answers_refused'] += 1
                        self.send_error(503, 'fixed task answer sequence exhausted')
                        return
                    observed['task_answer_index'] = index
                    observed['response_body_sha256'] = hashlib.sha256(current_response).hexdigest()
                self.send_response(status)
                if location is not None: self.send_header('Location', location)
                self.send_header('Content-Type', content_type)
                self.send_header('Content-Length', str(len(current_response)))
                self.end_headers()
                self.wfile.write(current_response)
                self.wfile.flush()
                state['responses_written'] += 1
            except (BrokenPipeError,ConnectionResetError,ssl.SSLEOFError):
                state['post_http_disconnects']+=1
        def do_GET(self):
            state['requests'].append({'method':'GET'})
            self.send_error(500)

    class Fixture(ThreadingHTTPServer):
        def handle_error(self, request, client_address): state['handler_errors'] += 1

    fixture = Fixture(('127.0.0.1', 0), Handler)
    fixture.socket.settimeout(1)
    fixture.socket = context.wrap_socket(fixture.socket, server_side=True)
    thread = threading.Thread(target=fixture.serve_forever, kwargs={'poll_interval':0.01})
    thread.start()
    try: yield fixture.server_port, state
    finally:
        fixture.shutdown(); fixture.server_close(); thread.join(timeout=2)
        if thread.is_alive(): raise store.Refused('fixed TLS fixture cleanup pending')
        state['threads_consumed'] = True
        if action is not None:
            action.finish()


def run():
    with store.Directory.root() as root, root.walk('target/harness-gateway-probes/provider-fixture',create=True,private=True) as parent, \
            parent.walk(uuid.uuid4().hex,create=True,private=True) as work:
        for name in ('secrets','attempts'): os.mkdir(name,0o700,dir_fd=work.fd)
        settings={'version':1,'profile':PROFILE_ID,'endpoint':transport.ENDPOINT,'model':'operator-model-fixture',
            'credential':{'path':work.relative+'/secrets/api-key.json','version':'synthetic-key-v1'},
            'attempts':work.relative+'/attempts','tls':{'minimum':'1.3','trust':'system'}}
        work.create_file('provider.json',json.dumps(settings).encode(),maximum=4096)
        children=[]; real=monitor.subprocess.Popen; engine=monitor._run; value=None
        def observed(args, **kwargs):
            if value is not None and value in str(args)+str(kwargs['env']): raise store.Refused('fixture secret arguments refused')
            child=real(args,**kwargs); children.append(child); return child
        def consumed_engine(*args, **kwargs):
            try: return engine(*args, **kwargs)
            except monitor.CleanupPending as pending:
                # Includes generation/runtime queries before the key exists.
                consume_pending(pending)
                raise store.Refused('fixed TLS child cleanup was pending') from None
        with patch.object(monitor.subprocess,'Popen',side_effect=observed),patch.object(monitor,'_run',side_effect=consumed_engine), \
                QualifiedProviderProfile(work.relative+'/provider.json') as profile:
            request=ValidatedRequest(profile,json.dumps({'version':1,'method':'POST','path':'/v1/responses','body':{
                'model':settings['model'],'input':[{'role':'user','content':'synthetic credential TLS fixture'}],
                'tools':[],'stream':True,'store':False}}).encode())
            generated=material(work)
            certificate=work.read_file('certificate.pem',maximum=4096)
            with transport.FixtureRuntime(work) as curl:
                value='synthetic-'+uuid.uuid4().hex
                envelope=json.dumps({'kind':'api-key','version':'synthetic-key-v1','value':value}).encode()
                profile.credential_directory.create_file('api-key.json',envelope,maximum=1024)
                with CredentialLease(profile,request,deadline=time.monotonic()+10) as lease:
                    # No request bytes persist until known-key input reflection is refused.
                    work.create_file('request.json',request.encoded,maximum=2*1024*1024)
                    with transport.HeldBytes(work,'request.json',request.encoded,maximum=2*1024*1024) as body, \
                            transport.HeldBytes(work,'certificate.pem',certificate,maximum=4096) as ca, CredentialStdin(lease) as source:
                        held_fds=[lease.fd,body.fd,ca.fd,source.fd,curl.curl.fd]
                        with server(work,request,value) as (port,state):
                            accepted,process=transport.dispatch(lease,source,curl,body,ca,port,work)
                        if accepted.body!=response_stream() or len(accepted.events)!=6:
                            raise store.Refused('private fixture response mismatch')
                        held_pipe=source.receipt(); accepted_receipt=accepted.receipt()
                    lease.check()
                curl.check()
            fds_closed=True
            for fd in held_fds:
                try: os.fstat(fd)
                except OSError: pass
                else: fds_closed=False
            result={'scope':'actual-fixed-protected-provider-tls-fixture','work':work.relative,
                'profile_sha256':profile.sha256,'material':generated,'runtime_query':curl.query,'process':process,**state,
                'response':accepted_receipt,'response_matches':True,'held_pipe':held_pipe,'closed_pipe':source.receipt(),
                'closed_lease':lease.receipt(),'input_before_key_creation':True,'reflection_check_before_request_persistence':True,
                'source_key_bytes_unchanged':profile.credential_directory.read_file('api-key.json',maximum=1024)==envelope,
                'source_request_bytes_unchanged':work.read_file('request.json',maximum=2*1024*1024)==request.encoded,
                'source_certificate_bytes_unchanged':work.read_file('certificate.pem',maximum=4096)==certificate,
                'all_held_descriptors_closed':fds_closed,'all_children_reaped_pipes_closed':all(
                    c.returncode is not None and c.stdout.closed and c.stderr.closed for c in children),
                'public_children':len(children),'credential_http_children':1,'fixture_http_posts':len(state['requests']),
                'no_header_file_created':{p.name for p in (store.ROOT/work.relative).iterdir()}=={
                    'secrets','attempts','provider.json','openssl.cnf','certificate.pem','server-key.pem','request.json'},
                'provider_calls':0,'vm_starts':0,'production_transport_qualified':False,
                'authorization_qualified':False,'launch_qualified':False}
            if value in json.dumps(result)+repr(accepted)+repr(lease)+repr(source): raise store.Refused('fixture public result refused')
        result['fixture_qualified']=qualifies(result)
        work.create_file('native-receipt.json',json.dumps(result,indent=2).encode(),maximum=16384)
        return result


def qualifies(result):
    try:
        row=result['requests'][0]
        from harness_provider_response import child_complete
        child_complete(result['process'],result['process']['output_observed_bytes'])
        if not all(completed(result[key],success=True) for key in ('material','runtime_query','process')):
            return False
        if result['scope']!='actual-fixed-protected-provider-tls-fixture': return False
        for key,expected in (('public_children',3),('credential_http_children',1),('fixture_http_posts',1),('provider_calls',0),
                             ('vm_starts',0),('handler_errors',0),('pre_http_disconnects',0)):
            if type(result[key]) is not int or result[key]!=expected: return False
        if len(result['requests'])!=1 or row['method']!='POST' or row['tls']!='TLSv1.3': return False
        if any(row[key] is not True for key in ('path_matches','host_matches','body_matches','content_type_matches','authorization_matches')):
            return False
        if row['credential_in_body'] is not False: return False
        if any(result[key] is not True for key in ('threads_consumed','response_matches','input_before_key_creation',
            'reflection_check_before_request_persistence','source_key_bytes_unchanged','source_request_bytes_unchanged',
            'source_certificate_bytes_unchanged','all_held_descriptors_closed','all_children_reaped_pipes_closed','no_header_file_created')):
            return False
        if any(result[key] is not False for key in ('production_transport_qualified','authorization_qualified','launch_qualified')):
            return False
        response=result['response']
        if type(response['event_count']) is not int or response['event_count']!=6: return False
        if type(response['response_bytes']) is not int or response['response_bytes']!=len(response_stream()): return False
        if any(response[key] is not False for key in ('credential_emitted','provider_identifiers_qualified','usage_qualified',
                                                     'authorization_qualified','transport_qualified','launch_qualified')): return False
        return result['closed_pipe']['state']=='closed' and result['closed_lease']['state']=='closed'
    except (KeyError,TypeError,ValueError,IndexError): return False


def consume_pending(pending):
    """Keep the actual direct child owned; never return while it is unreaped."""
    if type(pending) is not monitor.CleanupPending: raise store.Refused('owned cleanup required')
    interruption = None
    while pending.child.returncode is None:
        try: monitor.owned.kill_and_reap(pending.child)
        except store.Refused:
            if pending.child.returncode is None: time.sleep(0.02)
        except BaseException as error:
            if interruption is None: interruption = error
    for pipe in (pending.child.stdout,pending.child.stderr): pipe.close()
    if interruption is not None: raise interruption


if __name__=='__main__':
    try:
        result=run(); print(json.dumps(result,indent=2))
        raise SystemExit(0 if result['fixture_qualified'] else 1)
    except (store.Refused,OSError,ValueError):
        print('fixed protected TLS diagnostic refused',file=sys.stderr)
        raise SystemExit(1)
