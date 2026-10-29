"""Bounded original VM observations; console data is never accounting authority."""
import re
from types import MappingProxyType

import harness_guest_vm as vm
import harness_private_store as store


class GuestExecutionResult:
    """Immutable data from the original producer, with no public constructor.

    A child exit is not an agent/task outcome, and console text is untrusted.
    This result contains no provider usage or Node/local settlement permission.
    """
    __slots__ = ('_stdout', '_stderr', '_data')

    def __init__(self, *args, **kwargs):
        raise TypeError('guest result requires the original session producer')

    @classmethod
    def _observed(cls, session, stdout, stderr, report):
        if (type(stdout) is not bytes or type(stderr) is not bytes
                or len(stdout)+len(stderr) > vm.LOG_BYTES or type(report) is not dict
                or report.get('scope') != 'fixed-trusted-diagnostic-vm'
                or report.get('artifact_qualification_sha256') != session._images.artifact_sha256
                or report.get('original_deadline_applied') is not True
                or type(report.get('input_reverified')) is not bool
                or type(report.get('child')) is not dict):
            raise store.Refused('bounded original guest observations required')
        child = report['child']
        outcome = child.get('outcome')
        if (type(outcome) is not str or re.fullmatch(r'[a-z_]{1,64}', outcome) is None
                or type(child.get('child_exit')) is not int
                or child.get('direct_child_reaped') is not True
                or type(child.get('group_signals_confirmed')) is not bool
                or type(child.get('output_complete')) is not bool):
            raise store.Refused('consumed original guest child observations required')
        result = object.__new__(cls)
        object.__setattr__(result, '_stdout', stdout)
        object.__setattr__(result, '_stderr', stderr)
        object.__setattr__(result, '_data', MappingProxyType({
            'scope': 'original-guest-execution-observed',
            'attempt': session._owner['attempt'],
            'child_outcome': outcome, 'child_exit': child['child_exit'],
            'direct_child_reaped': True,
            'group_signals_confirmed': child['group_signals_confirmed'],
            'output_complete': child['output_complete'],
            'input_reverified': report['input_reverified'],
            'original_deadline_applied': True,
            'stdout_bytes': len(stdout), 'stderr_bytes': len(stderr),
            'provider_usage': None, 'outer_outcome': None,
            'launch_qualified': False,
        }))
        return result

    @property
    def stdout(self):
        return self._stdout

    @property
    def stderr(self):
        return self._stderr

    def data(self):
        return dict(self._data)

    def task_answer(self):
        """Bounded opaque answer data only, never a host completion proof.

        Local broker/source/session cleanup and original task association remain
        the actual publisher's responsibility. Repeated projection creates no
        execution, acknowledgement, publication or accounting permission.
        """
        from harness_guest_task_answer import project_answer
        if (self._data['child_outcome'] != 'completed' or self._data['child_exit'] != 0
                or not all(self._data[key] is True for key in (
                    'direct_child_reaped', 'group_signals_confirmed',
                    'output_complete', 'input_reverified', 'original_deadline_applied'))):
            raise store.Refused('complete original task capture required')
        return project_answer(self._stdout, self._stderr)

    def __setattr__(self, name, value):
        raise AttributeError('guest observations are immutable')

    def __repr__(self):
        return '<GuestExecutionResult bounded untrusted console and host observations>'
