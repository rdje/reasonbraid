#!/usr/bin/env python3
"""One actual full synthetic mailbox TLS exchange; no original Node or VM proof."""
import errno
import hashlib
import json
import os
import sys
import time
from unittest.mock import patch
import uuid

from harness_guest_assets import PROFILE_ID
from harness_mailbox_call_wire import call_frame, parse_call
from harness_mailbox_fixture import full_response
from harness_mailbox_provider import MODEL, MAX_REQUEST_BYTES
from harness_mailbox_request_inputs import MailboxValidatedRequest
from harness_mailbox_transport import MailboxPreparedFixtureCall
import harness_monitored_worker as monitor
import harness_private_store as store
from harness_provider_credentials import CredentialLease
import harness_provider_fixture as transport
from harness_provider_profile import QualifiedProviderProfile
from harness_provider_response import child_complete
from harness_provider_stdin import CredentialStdin
from harness_runtime_dependencies import PublicCommandCleanupPending
from probe_harness_mailbox_input import sample_bytes, ANSWER
from probe_harness_provider_fixture import server
from probe_harness_provider_tls import material

SCOPE = 'actual-fixed-private-full-mailbox-tls-diagnostic'
FOOTER = b'\nRB_PROVIDER_META\n200\n0\n0\ntext/event-stream\n'


def _closed(descriptors):
    for descriptor in descriptors:
        try:
            os.fstat(descriptor)
        except OSError as error:
            if error.errno != errno.EBADF:
                raise
        else:
            return False
    return True


def qualifies(report):
    """Judge this diagnostic's DATA only, never original Node/paid authority."""
    try:
        request = report['http_requests'][0]
        child_complete(report['process'], report['response_bytes']+len(FOOTER))
        return (report['scope'] == SCOPE and len(report['http_requests']) == 1
            and monitor.supported_host_profile(report.get('host_profile'))
            and report['input_bytes'] == len(sample_bytes())
            and report['input_sha256'] == hashlib.sha256(sample_bytes()).hexdigest()
            and report['response_bytes'] == len(full_response(ANSWER))
            and report['response_sha256'] == hashlib.sha256(full_response(ANSWER)).hexdigest()
            and request['body_sha256'] == report['request_sha256']
            and request['method'] == 'POST' and request['tls'] == 'TLSv1.3'
            and all(request[name] is True for name in ('path_matches', 'host_matches',
                'body_matches', 'content_type_matches', 'authorization_matches'))
            and request['credential_in_body'] is False
            and all(report[name] is True for name in ('validated_before_key_creation',
                'raw_request_unchanged', 'full_answer_matches', 'once_refusal',
                'fixture_threads_consumed', 'held_fd_numbers_closed_after_scopes',
                'all_created_children_reaped', 'all_created_child_pipes_closed',
                'key_file_unchanged'))
            and report['closed_key']['state'] == 'closed'
            and report['closed_stdin']['state'] == 'closed'
            and type(report['native_children']) is int and report['native_children'] == 3
            and type(report['private_cause_count']) is int and report['private_cause_count'] == 0
            and report['live_provider_calls'] == 0 and type(report['live_provider_calls']) is int
            and report['original_node_qualified'] is False
            and report['production_transport_qualified'] is False
            and report['launch_qualified'] is False)
    except (KeyError, TypeError, ValueError, IndexError):
        return False


def run():
    original = sample_bytes()
    raw = json.dumps({'model': MODEL, 'stream': True, 'store': False,
        'max_output_tokens': 2048, 'input': [{'role':'user',
        'content':[{'type':'input_text', 'text':original.decode('utf-8')}]}]}, indent=1).encode()
    relative = 'target/harness-gateway-probes/mailbox-transport/' + uuid.uuid4().hex
    report = {'scope': SCOPE, 'work': relative, 'host_profile': monitor.host_profile(), 'input_bytes': len(original),
        'input_sha256': hashlib.sha256(original).hexdigest(), 'request_bytes': len(raw),
        'request_sha256': hashlib.sha256(raw).hexdigest(), 'live_provider_calls': 0,
        'original_node_qualified': False, 'production_transport_qualified': False,
        'launch_qualified': False}
    with store.Directory.root() as root, root.walk(relative, create=True, private=True) as work:
        for name in ('secrets', 'attempts'):
            os.mkdir(name, 0o700, dir_fd=work.fd)
        settings = {'version':1, 'profile':PROFILE_ID, 'endpoint':transport.ENDPOINT, 'model':MODEL,
            'credential':{'path':work.relative+'/secrets/api-key.json', 'version':'synthetic-mailbox-v1'},
            'attempts':work.relative+'/attempts', 'tls':{'minimum':'1.3', 'trust':'system'}}
        work.create_file('provider.json', json.dumps(settings).encode(), maximum=4096)
        work.create_file('original-input.json', original, maximum=len(original))
        children = []
        native_popen, native_engine = monitor.subprocess.Popen, monitor._run
        value = None
        def observed(arguments, **options):
            if value is not None and value in str(arguments)+str(options.get('env')):
                raise store.Refused('mailbox diagnostic credential in arguments or environment')
            child = native_popen(arguments, **options)
            children.append(child)
            return child
        def consumed_engine(*arguments, **options):
            try:
                return native_engine(*arguments, **options)
            except monitor.CleanupPending as pending:
                owner = PublicCommandCleanupPending(pending.child, arguments[1], errors=pending.errors)
                owner.finish_before_unwind()
                raise store.Refused('mailbox diagnostic native cleanup was pending') from None
        with patch.object(monitor.subprocess, 'Popen', side_effect=observed), \
                patch.object(monitor, '_run', side_effect=consumed_engine), \
                QualifiedProviderProfile(work.relative+'/provider.json') as profile, \
                profile.attempts.walk('call-1', create=True, private=True) as call_work:
            data = parse_call(call_frame({'protocol':5, 'kind':'guest_mailbox_call',
                'scope_id':'physical_mailbox_tls', 'sequence':1, 'work':call_work.relative,
                'request_bytes':len(raw), 'output_tokens':2048,
                'request_sha256':hashlib.sha256(raw).hexdigest(),
                'input_sha256':hashlib.sha256(original).hexdigest()})[4:])
            report['validated_before_key_creation'] = not (store.ROOT/settings['credential']['path']).exists()
            request = MailboxValidatedRequest(profile, raw, data)
            request.check(profile)
            report['material'] = material(call_work)
            certificate = call_work.read_file('certificate.pem', maximum=4096)
            with transport.FixtureRuntime(call_work) as runtime:
                report['runtime_query'] = runtime.query
                value = 'synthetic-' + uuid.uuid4().hex
                envelope = json.dumps({'kind':'api-key', 'version':'synthetic-mailbox-v1', 'value':value}).encode()
                profile.credential_directory.create_file('api-key.json', envelope, maximum=1024)
                with CredentialLease(profile, request, deadline=time.monotonic()+25) as key:
                    call_work.create_file('request.json', raw, maximum=MAX_REQUEST_BYTES)
                    with transport.HeldBytes(call_work, 'request.json', raw, maximum=MAX_REQUEST_BYTES) as body, \
                            transport.HeldBytes(call_work, 'certificate.pem', certificate, maximum=4096) as ca, \
                            CredentialStdin(key) as source:
                        held_fds = [key.fd, body.fd, ca.fd, source.fd, runtime.curl.fd]
                        # The actual fixed fixture supplies its bound port. No
                        # transport method accepts a caller result/Child proof.
                        with server(call_work, request, value, mailbox_answer=ANSWER) as (port, state):
                            prepared = MailboxPreparedFixtureCall(key, source, runtime, body, ca, port, call_work)
                            facts = prepared.dispatch_completed()
                        response = facts.response_body_for(request)
                        child_complete(prepared.process_data, len(response)+len(FOOTER))
                        call_work.create_file('response.raw', response, maximum=2*1024*1024)
                        report.update(response_bytes=len(response), response_sha256=hashlib.sha256(response).hexdigest(),
                            full_answer_matches=response==full_response(ANSWER), http_requests=state['requests'],
                            fixture_threads_consumed=state['threads_consumed'], process=prepared.process_data,
                            private_cause_count=len(prepared.private_causes))
                        try:
                            prepared.dispatch_completed()
                        except store.Refused:
                            report['once_refusal'] = True
                        else:
                            raise store.Refused('mailbox native transport repeated')
                    report['closed_stdin'] = source.receipt()
                    report['raw_request_unchanged'] = call_work.read_file('request.json', maximum=MAX_REQUEST_BYTES)==raw
                report['closed_key'] = key.receipt()
            report['held_fd_numbers_closed_after_scopes'] = _closed(held_fds)
            report['key_file_unchanged'] = profile.credential_directory.read_file('api-key.json', maximum=1024)==envelope
        report['native_children'] = len(children)
        report['all_created_children_reaped'] = all(child.returncode is not None for child in children)
        report['all_created_child_pipes_closed'] = all(child.stdout.closed and child.stderr.closed for child in children)
    report['diagnostic_qualified'] = qualifies(report)
    return report


if __name__ == '__main__':
    os.umask(0o077)
    if len(sys.argv) != 1:
        raise SystemExit('fixed mailbox TLS diagnostic accepts no selectors')
    result = run()
    print(json.dumps(result, indent=2))
    raise SystemExit(0 if result['diagnostic_qualified'] else 1)
