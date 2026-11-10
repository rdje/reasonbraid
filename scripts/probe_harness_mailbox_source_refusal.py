#!/usr/bin/env python3
"""Actual fixed isolated-source TLS/reflection refusals; no live provider grant."""
import hashlib
import json
import os
import sys

import harness_monitored_worker as monitor
import harness_private_store as store
from harness_provider_response import child_complete
import probe_harness_mailbox_source_transport as positive
from probe_harness_provider_tls import completed

SCOPE = 'actual-isolated-source-mailbox-tls-refusal-diagnostic'
CASES = ('wrong-trust', 'tls12-only', 'raw-key', 'escaped-value', 'escaped-key')
PARENT_FLAGS = tuple(name for name in positive.PARENT_FLAGS if name != 'response_readback_matches')
SOURCE_FLAGS = tuple(name for name in positive.SOURCE_FLAGS if name not in ('full_answer_matches', 'success'))


def case_qualifies(case, report):
    """Strict DATA grade; successful rows cannot substitute for executed controls."""
    try:
        if type(case) is not str or case not in CASES or type(report) is not dict:
            return False
        source, process = report['source'], report['source']['process']
        raw = positive.request_bytes(positive.sample_bytes())
        child_complete(source['runtime_query'], source['runtime_query']['output_observed_bytes'])
        if not (report['case'] == case and report['scope'] == positive.SCOPE
                and type(report['http_requests']) is list
                and monitor.supported_host_profile(report['host_profile'])
                and source['host_profile'] == report['host_profile']
                and all(report[name] is True for name in PARENT_FLAGS)
                and all(source[name] is True for name in SOURCE_FLAGS)
                and report['response_not_created'] is True and source['success'] is False
                and source['dispatch_refused'] is True and source['current_after_dispatch'] is True
                and source['diagnostic_error'] is False and source['refusal_error_kind'] == 'Refused'
                and source['cancellation_observed'] is False and source['parent_watch_reason'] is None
                and source['raw_credential_in_capture'] is (case == 'raw-key')
                and source['escaped_credential_in_capture'] is (case in ('escaped-value', 'escaped-key'))
                and 'response_bytes' not in source and 'response_sha256' not in source
                and report['closed_key']['state'] == report['closed_stdin']['state'] == 'closed'
                and type(report['input_bytes']) is int and report['input_bytes'] == len(positive.sample_bytes())
                and report['input_sha256'] == hashlib.sha256(positive.sample_bytes()).hexdigest()
                and type(report['request_bytes']) is int and type(source['request_bytes']) is int
                and report['request_bytes'] == source['request_bytes'] == len(raw)
                and report['request_sha256'] == source['request_sha256'] == hashlib.sha256(raw).hexdigest()
                and completed(report['material'], success=True)
                and all(type(value) is int and value == expected for value, expected in (
                    (report['parent_native_children'], 3 if case == 'wrong-trust' else 2),
                    (source['native_children'], 2), (report['native_children'], 5 if case == 'wrong-trust' else 4),
                    (report['source_exit'], 1), (source['private_cause_count'], 1),
                    (source['key_file_opens'], 0), (report['live_provider_calls'], 0),
                    (report['vm_starts'], 0), (report['handler_errors'], 0)))
                and all(report[name] is False for name in ('original_node_qualified',
                    'production_transport_qualified', 'launch_qualified', 'diagnostic_qualified'))):
            return False
        if case in ('wrong-trust', 'tls12-only'):
            # Failed handshake must not send an HTTP request. Native stderr is
            # retained privately; no raw TLS/credential output reaches reports.
            exit_code = 60 if case == 'wrong-trust' else 35
            return (not report['http_requests'] and completed(process, success=False)
                and process['child_exit'] == exit_code
                and (case != 'wrong-trust' or completed(report['alternative_tls_material'], success=True)))
        expected = len(positive.response_case(case, 'synthetic-'+'0'*32)[2])+len(positive.FOOTER)
        if type(report['expected_native_output_bytes']) is not int or report['expected_native_output_bytes'] != expected:
            return False
        child_complete(process, expected)
        request = report['http_requests'][0]
        return (len(report['http_requests']) == 1 and request['method'] == 'POST'
            and request['tls'] == 'TLSv1.3' and request['credential_in_body'] is False
            and request['body_sha256'] == report['request_sha256']
            and all(request[name] is True for name in ('path_matches', 'host_matches',
                'body_matches', 'content_type_matches', 'authorization_matches')))
    except (KeyError, TypeError, ValueError, IndexError):
        return False


def qualifies(report):
    try:
        return (type(report) is dict and report['scope'] == SCOPE
            and type(report['cases']) is dict and set(report['cases']) == set(CASES)
            and positive.qualifies(report['positive'])
            and all(case_qualifies(case, report['cases'][case]) for case in CASES)
            and all(type(report[name]) is int and report[name] == 0 for name in ('live_provider_calls', 'vm_starts'))
            and all(report[name] is False for name in ('original_node_qualified',
                'production_transport_qualified', 'launch_qualified')))
    except (KeyError, TypeError, ValueError):
        return False


def run():
    report = {'scope':SCOPE, 'positive':positive.run(),
        'cases':{case:positive._run_case(case) for case in CASES},
        'live_provider_calls':0, 'vm_starts':0, 'original_node_qualified':False,
        'production_transport_qualified':False, 'launch_qualified':False}
    report['diagnostic_qualified'] = qualifies(report)
    return report


if __name__ == '__main__':
    if len(sys.argv) != 1:
        raise SystemExit('fixed isolated-source refusal diagnostic accepts no selectors')
    os.umask(0o077)
    result = run()
    print(json.dumps(result, indent=2))
    raise SystemExit(0 if result['diagnostic_qualified'] else 1)
