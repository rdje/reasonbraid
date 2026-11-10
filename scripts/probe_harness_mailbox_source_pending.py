#!/usr/bin/env python3
"""Actual pending native cleanup recovery; original uncertain row stays uncertain."""
import hashlib
import json
import os
import sys

import harness_monitored_worker as monitor
import probe_harness_mailbox_source_transport as source
from harness_provider_response import child_complete
from probe_harness_provider_tls import completed

SCOPE = 'actual-isolated-source-mailbox-pending-cleanup-diagnostic'
PARENT_FLAGS = tuple(name for name in source.PARENT_FLAGS if name != 'response_readback_matches')
SOURCE_FLAGS = tuple(name for name in source.SOURCE_FLAGS if name not in ('full_answer_matches', 'success'))
PROBE_FLAGS = ('actual_pending_child', 'first_failure_is_pending', 'native_scope_retained',
    'child_unreaped_before_recovery', 'first_cause_retained', 'material_and_inputs_held',
    'finish_retains_actual_pending', 'child_reaped_after_recovery', 'child_pipes_closed_after_recovery')


def _uncertain_process(process):
    total = len(source.full_response(source.ANSWER))+len(source.FOOTER)
    return (type(process) is dict and process.get('outcome') == 'cleanup_unknown'
        and process.get('child_exit') is None and process.get('direct_child_reaped') is False
        and process.get('group_signals_confirmed') is False
        and process.get('output_complete') is True and process.get('final_cpu_observed') is True
        and process.get('strength') == 'monitored' and process.get('accounting_scope') == 'trusted-direct-process'
        and process.get('hard_caps') is False and process.get('launch_qualified') is False
        and process.get('peak_memory_bytes') is None and process.get('process_tree_cpu_seconds') is None
        and process.get('process_tree_memory_bytes') is None
        and type(process.get('sample_count')) is int and process['sample_count'] > 0
        and type(process.get('process_start_token')) is int and process['process_start_token'] > 0
        and type(process.get('cpu_guard_seconds')) in (int,float) and process['cpu_guard_seconds'] == 2
        and type(process.get('footprint_guard_bytes')) is int and process['footprint_guard_bytes'] == 128*1024*1024
        and process.get('interval_seconds') == .02
        and monitor.finite(process.get('cpu_observed_seconds'), 0, 2)
        and type(process.get('footprint_max_observed_bytes')) is int
        and 0 <= process['footprint_max_observed_bytes'] <= 128*1024*1024
        and monitor.finite(process.get('elapsed_seconds'), 0, 10)
        and all(type(process.get(name)) is int and process[name] == total for name in
            ('output_observed_bytes', 'output_retained_bytes')))


def qualifies(row):
    """Grade diagnostic DATA, never certify a supplied Child/result as recovery."""
    try:
        if type(row) is not dict:
            return False
        worker, probe = row['source'], row['source']['cleanup_probe']
        original = source.sample_bytes()
        raw = source.request_bytes(original)
        request = row['http_requests'][0]
        child_complete(worker['runtime_query'], worker['runtime_query']['output_observed_bytes'])
        return (row['scope'] == source.SCOPE and row['case'] == 'cleanup-pending'
            and monitor.supported_host_profile(row['host_profile']) and worker['host_profile'] == row['host_profile']
            and all(row[name] is True for name in PARENT_FLAGS)
            and all(worker[name] is True for name in SOURCE_FLAGS)
            and all(probe[name] is True for name in PROBE_FLAGS)
            and worker['pending_child_retained'] is True and worker['retained_pending_child_reaped'] is True
            and worker['dispatch_refused'] is True and worker['success'] is False
            and worker['current_after_dispatch'] is False and worker['cancellation_observed'] is True
            and worker['diagnostic_error'] is False and worker['refusal_error_kind'] == 'ExceptionGroup'
            and worker['parent_watch_reason'] is None
            and worker['raw_credential_in_capture'] is False and worker['escaped_credential_in_capture'] is False
            and 'response_bytes' not in worker and row['response_not_created'] is True
            and row['parent_read_interruption_consumed'] is False
            and row['closed_key']['state'] == row['closed_stdin']['state'] == 'closed'
            and type(row['input_bytes']) is int and row['input_bytes'] == len(original)
            and row['input_sha256'] == hashlib.sha256(original).hexdigest()
            and type(row['request_bytes']) is int and type(worker['request_bytes']) is int
            and row['request_bytes'] == worker['request_bytes'] == len(raw)
            and row['request_sha256'] == worker['request_sha256'] == hashlib.sha256(raw).hexdigest()
            and len(row['http_requests']) == 1 and request['method'] == 'POST' and request['tls'] == 'TLSv1.3'
            and request['body_sha256'] == row['request_sha256'] and request['credential_in_body'] is False
            and all(request[name] is True for name in ('path_matches', 'host_matches',
                'body_matches', 'content_type_matches', 'authorization_matches'))
            and completed(row['material'], success=True) and _uncertain_process(worker['process'])
            and json.dumps(probe['original_pending_process'], sort_keys=True, allow_nan=False)
                == json.dumps(worker['process'], sort_keys=True, allow_nan=False)
            and all(type(value) is int and value == expected for value, expected in (
                (row['source_exit'],1), (row['parent_native_children'],2), (worker['native_children'],2),
                (row['native_children'],4), (worker['key_file_opens'],0), (worker['private_cause_count'],2),
                (row['handler_errors'],0), (row['live_provider_calls'],0), (row['vm_starts'],0),
                (probe['injected_refusals'],1), (probe['native_recoveries'],1), (probe['recovered_child_exit'],0)))
            and all(row[name] is False for name in ('original_node_qualified',
                'production_transport_qualified', 'launch_qualified', 'diagnostic_qualified')))
    except (KeyError, TypeError, ValueError, IndexError):
        return False


def run():
    report = source._run_case('cleanup-pending')
    return {'scope':SCOPE, 'case':report, 'diagnostic_qualified':qualifies(report),
        'live_provider_calls':0, 'vm_starts':0, 'original_node_qualified':False,
        'production_transport_qualified':False, 'launch_qualified':False}


if __name__ == '__main__':
    if len(sys.argv) != 1:
        raise SystemExit('fixed isolated-source pending-cleanup diagnostic accepts no selectors')
    os.umask(0o077)
    result = run()
    print(json.dumps(result, indent=2))
    raise SystemExit(0 if result['diagnostic_qualified'] else 1)
