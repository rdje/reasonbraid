#!/usr/bin/env python3
"""Actual held-POST source EOF/parent-read failure; no Node or VM grant."""
import hashlib
import json
import os
import signal
import sys

import harness_monitored_worker as monitor
import probe_harness_mailbox_source_transport as source
from harness_provider_response import child_complete
from probe_harness_provider_tls import completed

SCOPE = 'actual-isolated-source-mailbox-cancellation-diagnostic'
CASES = ('cancelled', 'parent-read-failure')
PARENT_FLAGS = tuple(name for name in source.PARENT_FLAGS if name != 'response_readback_matches')
SOURCE_FLAGS = tuple(name for name in source.SOURCE_FLAGS if name not in ('full_answer_matches', 'success'))


def _cancelled_process(process):
    """Cancellation retains partial observations; never rewrite them as complete."""
    return (type(process) is dict and process.get('outcome') == 'cancelled'
        and type(process.get('child_exit')) is int
        and process['child_exit'] in (-signal.SIGTERM, -signal.SIGKILL)
        and all(process.get(name) is True for name in ('direct_child_reaped', 'group_signals_confirmed'))
        and process.get('output_complete') is False and process.get('final_cpu_observed') is False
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
        and all(type(process.get(name)) is int and process[name] == 0 for name in
            ('output_observed_bytes', 'output_retained_bytes')))


def case_qualifies(case, row):
    """Grade DATA only; actual owner/Child observations require the native run."""
    try:
        if type(case) is not str or case not in CASES or type(row) is not dict:
            return False
        worker, process = row['source'], row['source']['process']
        original = source.sample_bytes()
        raw = source.request_bytes(original)
        request = row['http_requests'][0]
        child_complete(worker['runtime_query'], worker['runtime_query']['output_observed_bytes'])
        return (row['scope'] == source.SCOPE and row['case'] == case
            and monitor.supported_host_profile(row['host_profile'])
            and worker['host_profile'] == row['host_profile']
            and all(row[name] is True for name in PARENT_FLAGS)
            and all(worker[name] is True for name in SOURCE_FLAGS)
            and all(worker[name] is True for name in ('dispatch_refused', 'cancellation_observed',
                'native_active_at_cancel', 'source_inputs_held_at_cancel', 'root_finish_pending_at_cancel'))
            and worker['current_after_dispatch'] is False and worker['success'] is False
            and worker['diagnostic_error'] is False and worker['refusal_error_kind'] == 'Refused'
            and worker['parent_watch_reason'] == 'parent_closed'
            and worker['raw_credential_in_capture'] is False and worker['escaped_credential_in_capture'] is False
            and 'response_bytes' not in worker and row['response_not_created'] is True
            and row['response_hold_observed'] is True and row['response_hold_released'] is True
            and row['response_hold_timed_out'] is False
            and row['parent_read_interruption_consumed'] is (case == 'parent-read-failure')
            and row.get('parent_first_failure_preserved', False) is (case == 'parent-read-failure')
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
            and completed(row['material'], success=True)
            and _cancelled_process(process)
            and all(type(value) is int and value == expected for value, expected in (
                (row['source_exit'], 1), (row['parent_native_children'], 2), (worker['native_children'], 2),
                (row['native_children'], 4), (worker['key_file_opens'], 0), (worker['private_cause_count'], 1),
                (row['handler_errors'], 0), (row['live_provider_calls'], 0), (row['vm_starts'], 0),
                (process['output_observed_bytes'], 0), (process['output_retained_bytes'], 0)))
            and all(row[name] is False for name in ('original_node_qualified',
                'production_transport_qualified', 'launch_qualified', 'diagnostic_qualified')))
    except (KeyError, TypeError, ValueError, IndexError):
        return False


def qualifies(report):
    try:
        return (type(report) is dict and report['scope'] == SCOPE
            and type(report['cases']) is dict and set(report['cases']) == set(CASES)
            and all(case_qualifies(case, report['cases'][case]) for case in CASES)
            and all(type(report[name]) is int and report[name] == 0 for name in ('live_provider_calls', 'vm_starts'))
            and all(report[name] is False for name in ('original_node_qualified',
                'production_transport_qualified', 'launch_qualified')))
    except (KeyError, TypeError, ValueError):
        return False


def run():
    report = {'scope':SCOPE, 'cases':{case:source._run_case(case) for case in CASES},
        'live_provider_calls':0, 'vm_starts':0, 'original_node_qualified':False,
        'production_transport_qualified':False, 'launch_qualified':False}
    report['diagnostic_qualified'] = qualifies(report)
    return report


if __name__ == '__main__':
    if len(sys.argv) != 1:
        raise SystemExit('fixed isolated-source cancellation diagnostic accepts no selectors')
    os.umask(0o077)
    result = run()
    print(json.dumps(result, indent=2))
    raise SystemExit(0 if result['diagnostic_qualified'] else 1)
