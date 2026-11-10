#!/usr/bin/env python3
"""Exact current-host calibration; production admission remains unchanged."""
from contextlib import ExitStack
import json
import os
from pathlib import Path
import platform
import sys
from unittest.mock import patch
import uuid

import harness_monitored_worker as monitor
import harness_private_store as store
from harness_runtime_dependencies import PublicCommandCleanupPending
import probe_harness_process_metrics as metrics
import probe_harness_monitored_worker as monitored

WORKERS = frozenset(('probe_harness_process_metrics.py', 'probe_harness_monitored_worker.py'))


def actual_profile():
    if sys.platform != 'darwin' or platform.machine() != 'arm64':
        raise store.Refused('actual Darwin arm64 candidate required')
    return f'{sys.platform}-{platform.mac_ver()[0]}-{platform.machine()}'


def empty(cache, root):
    cache.check()
    if not cache.still_named_by(root):
        raise store.Refused('original candidate cache name changed')
    cursor = os.open('.', os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC,
                     dir_fd=cache.fd)
    try:
        if os.listdir(cursor):
            raise store.Refused('empty private candidate bytecode lookup required')
    finally:
        os.close(cursor)


def run():
    actual = actual_profile()
    if monitor.supported_host():
        raise store.Refused('candidate must precede production host support')
    original_profiles = monitor.SUPPORTED_HOST_PROFILES
    original_predicate = monitor.supported_host_profile
    created = []
    result = {'scope':'exact-current-host-candidate-only', 'actual_host':actual,
        'production_admitted_before':False, 'production_admitted_after':None,
        'metrics':None, 'monitored':None, 'children':[], 'candidate_qualified':False}
    with ExitStack() as stack:
        root = stack.enter_context(store.Directory.root())
        native_popen = monitor.subprocess.Popen
        def launch(arguments, **options):
            if (type(arguments) is not list or len(arguments) < 4
                    or arguments[0] != sys.executable or arguments[1] != '-B'
                    or Path(arguments[2]).parent != store.ROOT/'scripts'
                    or Path(arguments[2]).name not in WORKERS or arguments[3] != '--worker'):
                raise store.Refused('fixed original calibration worker required')
            relative = str(Path(options['cwd']).relative_to(store.ROOT))
            work = stack.enter_context(root.walk(relative, private=True))
            cache = stack.enter_context(work.walk('candidate-cache-'+uuid.uuid4().hex,
                                                  create=True, private=True))
            empty(cache, root)
            # The diagnostic clears its child env, so retain lookup explicitly
            # on this actual child argv. No workload/metric/cleanup seam changes.
            fixed = [arguments[0], '-X', 'pycache_prefix='+str(store.ROOT/cache.relative),
                     *arguments[1:]]
            child = native_popen(fixed, **options)
            created.append((child, work, cache))
            return child
        failure = None
        cleanup_errors = []
        try:
            with patch.object(monitor.subprocess, 'Popen', side_effect=launch):
                result['metrics'] = metrics.probe()
                if result['metrics']['metric_qualified']:
                    with patch.object(monitor, 'supported_host_profile',
                                      side_effect=lambda value: type(value) is str and value == actual):
                        result['monitored'] = monitored.probe()
        except BaseException as error:
            failure = error
        finally:
            for child, work, cache in created:
                try:
                    if child.returncode is None:
                        PublicCommandCleanupPending(child, work).finish_before_unwind()
                    for pipe in (child.stdout, child.stderr):
                        if pipe is not None and not pipe.closed:
                            pipe.close()
                    empty(cache, root)
                    result['children'].append({'work':work.relative, 'cache':cache.relative,
                        'child_exit':child.returncode, 'direct_reaped':child.returncode is not None,
                        'pipes_closed':all(pipe is None or pipe.closed for pipe in (child.stdout, child.stderr)),
                        'cache_still_empty':True})
                except BaseException as error:
                    cleanup_errors.append(error)
        result['production_admitted_after'] = monitor.supported_host()
        if (actual_profile() != actual or monitor.SUPPORTED_HOST_PROFILES != original_profiles
                or monitor.supported_host_profile is not original_predicate
                or result['production_admitted_after']):
            cleanup_errors.append(store.Refused('candidate changed actual host or production admission'))
        if failure is not None or cleanup_errors:
            errors = ([failure] if failure is not None else []) + cleanup_errors
            if len(errors) == 1:
                raise errors[0]
            raise BaseExceptionGroup('candidate calibration and cleanup failures', errors)
        result['candidate_qualified'] = (result['metrics']['metric_qualified'] is True
            and result['monitored'] is not None
            and result['monitored']['monitored_controls_qualified'] is True
            and len(result['children']) == 9
            and all(row['direct_reaped'] and row['pipes_closed'] and row['cache_still_empty']
                    for row in result['children']))
    return result


if __name__ == '__main__':
    os.umask(0o077)
    if len(sys.argv) != 1:
        raise SystemExit('exact current-host candidate accepts no selectors')
    report = run()
    print(json.dumps(report, indent=2))
    raise SystemExit(0 if report['candidate_qualified'] else 1)
