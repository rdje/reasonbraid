#!/usr/bin/env python3
"""Actual fixed loopback TLS contract census; no API key or production transport."""

from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import shutil
import ssl
import threading
import time
import uuid

import harness_monitored_worker as monitor
import harness_private_store as store
from harness_runtime_dependencies import CURL_VERSION as OS_CURL_VERSION, PROVIDER_CURL_VERSION as CURL_VERSION, Executable

TLS_BACKEND = 'openssl'
TLS_LIBRARY = 'OpenSSL/3.6.4'
HOST = 'provider.example.invalid'
ENDPOINT = 'https://' + HOST + '/v1/responses'
REQUEST = b'{"model":"synthetic-model","input":[{"role":"user","content":"synthetic TLS contract"}],"stream":true,"store":false}'
RESPONSE = b'data: {"type":"fixture.completed"}\n\n'
CASES = ('fixture-trust', 'system-trust', 'wrong-host', 'tls12-only', 'redirect')


def limits():
    return monitor.Limits(cpu_seconds=2, footprint_bytes=128 * 1024 * 1024,
                          deadline=time.monotonic()+6, output_bytes=8192)


def run_command(arguments, work):
    return monitor.monitored_command(arguments, work, limits(), strength='monitored',
                                     accounting_scope='trusted-direct-process')


def completed(receipt, *, success):
    return (type(receipt) is dict and receipt.get('outcome') == ('completed' if success else 'child_failed')
            and type(receipt.get('child_exit')) is int
            and (receipt['child_exit'] == 0 if success else receipt['child_exit'] != 0)
            and receipt.get('direct_child_reaped') is True and receipt.get('group_signals_confirmed') is True
            and receipt.get('output_complete') is True and receipt.get('final_cpu_observed') is True
            and receipt.get('strength') == 'monitored' and receipt.get('accounting_scope') == 'trusted-direct-process'
            and receipt.get('hard_caps') is False and receipt.get('peak_memory_bytes') is None
            and receipt.get('process_tree_cpu_seconds') is None and receipt.get('process_tree_memory_bytes') is None
            and receipt.get('launch_qualified') is False
            and type(receipt.get('sample_count')) is int and receipt['sample_count'] > 0
            and type(receipt.get('process_start_token')) is int and receipt['process_start_token'] > 0
            and type(receipt.get('cpu_guard_seconds')) in (int,float) and receipt['cpu_guard_seconds'] == 2
            and type(receipt.get('footprint_guard_bytes')) is int and receipt['footprint_guard_bytes'] == 128*1024*1024
            and receipt.get('interval_seconds') == 0.02
            and monitor.finite(receipt.get('cpu_observed_seconds'),0,2)
            and type(receipt.get('footprint_max_observed_bytes')) is int
            and 0 <= receipt['footprint_max_observed_bytes'] <= 128*1024*1024
            and monitor.finite(receipt.get('elapsed_seconds'),0,10)
            and type(receipt.get('output_observed_bytes')) is int
            and type(receipt.get('output_retained_bytes')) is int
            and 0 <= receipt['output_retained_bytes'] <= receipt['output_observed_bytes'] <= 8192)


def material(work):
    tool = shutil.which('openssl')
    if tool is None: raise store.Refused('public fixture TLS tool unavailable')
    # Only the installed public interface is used; no source/build inspection.
    work.create_file('openssl.cnf', b'[req]\ndistinguished_name=dn\n[dn]\n')
    for name in ('certificate.pem', 'server-key.pem'): work.create_file(name, b'')
    arguments = [str(Path(tool).resolve(strict=True)), 'req', '-x509', '-newkey', 'rsa:2048',
                 '-nodes', '-days', '1', '-subj', '/CN='+HOST, '-config', 'openssl.cnf',
                 '-addext', 'subjectAltName=DNS:'+HOST, '-keyout', 'server-key.pem', '-out', 'certificate.pem']
    _, _, receipt = run_command(arguments, work)
    if not completed(receipt, success=True): raise store.Refused('bounded fixture TLS generation refused')
    certificate = work.read_file('certificate.pem', maximum=4096)
    private_key = work.read_file('server-key.pem', maximum=4096)
    if not certificate.startswith(b'-----BEGIN CERTIFICATE-----') or b'PRIVATE KEY-----' not in private_key:
        raise store.Refused('synthetic TLS material refused')
    return receipt


def connection_boundary(call, state):
    try: call()
    except (ConnectionResetError, BrokenPipeError, ssl.SSLEOFError, TimeoutError):
        state['pre_http_disconnects'] += 1


@contextmanager
def server(work, case):
    if case not in CASES: raise store.Refused('fixed TLS fixture required')
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.minimum_version = context.maximum_version = (
        ssl.TLSVersion.TLSv1_2 if case == 'tls12-only' else ssl.TLSVersion.TLSv1_3)
    path = store.ROOT / work.relative
    context.load_cert_chain(path/'certificate.pem', path/'server-key.pem')
    requests = []
    state = {'requests':requests,'threads_consumed':False,'handler_errors':0,'pre_http_disconnects':0}

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *_): pass
        def setup(self):
            self.request.settimeout(1)
            super().setup()
        def handle(self):
            connection_boundary(super().handle,state)
        def do_POST(self):
            try: length = int(self.headers.get('Content-Length', '-1'))
            except ValueError: length = -1
            if not 0 < length <= 8192: self.send_error(400); return
            body = self.rfile.read(length)
            requests.append({'method':'POST','path_is_responses':self.path=='/v1/responses',
                             'request_matches':body==REQUEST, 'authorization_absent':self.headers.get('Authorization') is None,
                             'host_matches':self.headers.get('Host')==HOST, 'tls':self.connection.version()})
            redirected = case == 'redirect'
            self.send_response(302 if redirected else 200)
            if redirected: self.send_header('Location', 'https://forbidden.example.invalid/forbidden-follow')
            self.send_header('Content-Type', 'text/event-stream')
            self.send_header('Content-Length', str(len(RESPONSE)))
            self.end_headers()
            try: self.wfile.write(RESPONSE)
            except (BrokenPipeError, ConnectionResetError): pass
        def do_GET(self):
            requests.append({'method':'GET'})
            self.send_error(500)

    class FixtureServer(ThreadingHTTPServer):
        def handle_error(self, request, client_address):
            # Retain unknown handler failure without raw socketserver traceback.
            state['handler_errors'] += 1

    fixture = FixtureServer(('127.0.0.1', 0), Handler)
    fixture.socket.settimeout(1)
    fixture.socket = context.wrap_socket(fixture.socket, server_side=True)
    thread = threading.Thread(target=fixture.serve_forever, kwargs={'poll_interval':0.01})
    thread.start()
    try: yield fixture.server_port, state
    finally:
        fixture.shutdown()
        fixture.server_close()  # all bounded non-daemon handlers joined here
        thread.join(timeout=2)
        if thread.is_alive(): raise store.Refused('TLS fixture cleanup pending')
        state['threads_consumed'] = True


def arguments(curl, port, case):
    if case not in CASES or type(port) is not int or not 1 <= port <= 65535:
        raise store.Refused('fixed TLS fixture route required')
    host = 'wrong.example.invalid' if case == 'wrong-host' else HOST
    args = [str(curl.path), '-q', '--silent', '--show-error', '--globoff', '--noproxy', '*',
            '--proto', '=https', '--retry', '0', '--max-time', '3', '--connect-timeout', '2',
            '--tlsv1.3', '--tls-max', '1.3', '--http1.1',
            '--header', 'Content-Type: application/json',
            '--data-binary', '@request.json', '--write-out', '\nRB_TLS_META %{http_code} %{ssl_verify_result} %{num_redirects}\n',
            '--connect-to', host+':443:127.0.0.1:'+str(port)]
    if case != 'system-trust': args.extend(['--cacert', 'certificate.pem'])
    args.append('https://'+host+'/v1/responses')
    return args


def metadata(output):
    if type(output) is not bytes or len(output) > 8192: raise store.Refused('bounded TLS metadata required')
    match = re.search(rb'\nRB_TLS_META ([0-9]{3}) ([0-9]{1,8}) ([0-9]{1,8})\n\Z', output)
    if match is None: raise store.Refused('typed TLS metadata required')
    return {'status':int(match[1]),'verify_result':int(match[2]),'redirects':int(match[3]),
            'fixed_response_matches':output[:match.start()]==RESPONSE}


def qualifies(report):
    if type(report) is not dict: return False
    try:
        if (report['scope']!='native-public-curl-tls-contract' or report['curl_version']!=CURL_VERSION
                or report['provider_calls']!=0 or type(report['provider_calls']) is not int
                or report['vm_starts']!=0 or type(report['vm_starts']) is not int
                or report['credential_reads']!=0 or type(report['credential_reads']) is not int
                or report['tls_backend']!=TLS_BACKEND or report['tls_library']!=TLS_LIBRARY
                or not completed(report['backend_query'],success=True)
                or report['selected_backend_observed'] is not True
                or report['os_curl_version_observed'] is not True
                or report['system_trust_positive_qualified'] is not False
                or report['production_transport_qualified'] is not False or report['launch_qualified'] is not False
                or not completed(report['material'],success=True) or set(report['cases'])!=set(CASES)):
            return False
        default=report['os_curl_minimum_refusal']
        if (not completed(default['process'],success=False) or default['process']['child_exit']!=4
                or type(default['handler_errors']) is not int or default['handler_errors']!=0
                or default['threads_consumed'] is not True or default['requests']
                or default['metadata']['status']!=0): return False
        for case, row in report['cases'].items():
            positive = case in ('fixture-trust','redirect')
            if (not completed(row['process'],success=positive) or row['threads_consumed'] is not True
                    or type(row['handler_errors']) is not int or row['handler_errors']!=0
                    or type(row['pre_http_disconnects']) is not int or not 0<=row['pre_http_disconnects']<=1): return False
            data = row['metadata']
            if type(data['status']) is not int or type(data['verify_result']) is not int or type(data['redirects']) is not int: return False
            if data['redirects']!=0: return False
            if positive:
                if (data['status']!=(302 if case=='redirect' else 200) or data['verify_result']!=0
                        or data['fixed_response_matches'] is not True or len(row['requests'])!=1): return False
                request = row['requests'][0]
                if (request['method']!='POST' or request['tls']!='TLSv1.3'
                        or any(request[key] is not True for key in ('path_is_responses','request_matches','authorization_absent','host_matches'))): return False
            elif (row['requests'] or data['status']!=0 or data['fixed_response_matches'] is not False
                  or row['process']['child_exit']!=(35 if case=='tls12-only' else 60)): return False
        return True
    except (KeyError,TypeError,ValueError): return False


def run():
    with store.Directory.root() as root, root.walk('target/harness-gateway-probes/provider-tls',create=True,private=True) as parent, \
            parent.walk(uuid.uuid4().hex,create=True,private=True) as work, Executable('provider-curl') as curl, Executable('curl') as os_curl:
        version=os_curl.query(['-q','--version'],work,deadline=time.monotonic()+3)
        selected,_,backend_query=run_command([str(curl.path),'-q','--version'],work)
        if not completed(backend_query,success=True): raise store.Refused('provider TLS runtime query refused')
        if not selected.startswith(b'curl '+CURL_VERSION.encode()+b' '): raise store.Refused('provider curl version refused')
        report={'scope':'native-public-curl-tls-contract','work':work.relative,'curl_version':CURL_VERSION,
                'tls_backend':TLS_BACKEND,'tls_library':TLS_LIBRARY,'backend_query':backend_query,
                'selected_backend_observed':b'libcurl/'+CURL_VERSION.encode()+b' '+TLS_LIBRARY.encode()+b' ' in selected.splitlines()[0],
                'os_curl_version_observed':version.startswith(b'curl '+OS_CURL_VERSION.encode()+b' '),
                'material':material(work),'cases':{},'credential_reads':0,'provider_calls':0,'vm_starts':0,
                'system_trust_positive_qualified':False,'production_transport_qualified':False,'launch_qualified':False}
        work.create_file('request.json',REQUEST,maximum=8192)
        with server(work,'fixture-trust') as (port,state):
            stdout,_,receipt=run_command(arguments(os_curl,port,'fixture-trust'),work)
        os_curl.check()
        report['os_curl_minimum_refusal']={'process':receipt,'metadata':metadata(stdout),**state}
        for case in CASES:
            curl.check(); work.check()
            with server(work,case) as (port,state):
                stdout,_,receipt=run_command(arguments(curl,port,case),work)
            curl.check()
            report['cases'][case]={'process':receipt,'metadata':metadata(stdout),**state}
        report['contract_qualified']=qualifies(report)
        work.create_file('native-receipt.json',json.dumps(report,indent=2).encode(),maximum=16384)
        return report


if __name__=='__main__':
    try:
        result=run()
        print(json.dumps(result,indent=2))
        raise SystemExit(0 if result['contract_qualified'] else 1)
    except (store.Refused,OSError):
        print('fixed public TLS contract refused',file=os.sys.stderr)
        raise SystemExit(1)
