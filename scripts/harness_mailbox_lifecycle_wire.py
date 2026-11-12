"""Closed lifecycle snapshot DATA; no original join, completion or usage proof."""
from dataclasses import dataclass
import json

from harness_inference_broker import strict_json
from harness_mailbox_input_wire import IDENTIFIER
import harness_private_store as store

MAX_FRAME_BYTES = 1024
MAX_STREAM_BYTES = MAX_FRAME_BYTES + 4
THREAD_STATES = frozenset(('not_created', 'not_attempted', 'joined'))
OUTCOMES = frozenset(('completed', 'child_failed', 'cancelled', 'deadline',
    'cpu_guard', 'footprint_guard', 'output_limit', 'output_io_unknown',
    'observation_unknown', 'interrupted', 'cleanup_unknown', 'input_or_output_identity_unknown'))
FLAGS = ('call_flow_completed', 'answer_published', 'failure_observed', 'work_stopped')
CAPTURE_FLAGS = ('direct_child_reaped', 'group_signals_confirmed', 'output_complete',
                 'final_cpu_observed', 'input_and_boot_reverified')
FIELDS = frozenset(('protocol', 'kind', 'scope_id', 'source_sequence', 'vm_thread', 'capture', *FLAGS))
CAPTURE_FIELDS = frozenset(('child_exit', 'outcome', *CAPTURE_FLAGS))
REFUSAL = 'bounded mailbox lifecycle data refused'


@dataclass(frozen=True, slots=True, repr=False)
class MailboxCaptureData:
    child_exit: int
    outcome: str
    direct_child_reaped: bool
    group_signals_confirmed: bool
    output_complete: bool
    final_cpu_observed: bool
    input_and_boot_reverified: bool

    def as_value(self):
        return {name: getattr(self, name) for name in ('child_exit', 'outcome', *CAPTURE_FLAGS)}

    def __repr__(self):
        return '<MailboxCaptureData historical observations; no original proof>'


@dataclass(frozen=True, slots=True, repr=False)
class MailboxLifecycleData:
    scope_id: str
    source_sequence: int | None
    vm_thread: str
    call_flow_completed: bool
    answer_published: bool
    failure_observed: bool
    work_stopped: bool
    capture: MailboxCaptureData | None

    def as_value(self):
        return {'protocol': 5, 'kind': 'guest_mailbox_lifecycle', 'scope_id': self.scope_id,
                'source_sequence': self.source_sequence, 'vm_thread': self.vm_thread,
                **{name: getattr(self, name) for name in FLAGS},
                'capture': self.capture.as_value() if self.capture is not None else None}

    def __repr__(self):
        return '<MailboxLifecycleData historical snapshot; no completion or usage proof>'


def _scope(scope):
    if type(scope) is not str or IDENTIFIER.fullmatch(scope) is None:
        raise ValueError()


def _value(row):
    if (type(row) is not dict or len(row) != len(FIELDS) or set(row) != FIELDS
            or type(row['protocol']) is not int or row['protocol'] != 5
            or type(row['kind']) is not str or row['kind'] != 'guest_mailbox_lifecycle'
            or type(row['vm_thread']) is not str or row['vm_thread'] not in THREAD_STATES
            or any(type(row[name]) is not bool for name in FLAGS)):
        raise ValueError()
    _scope(row['scope_id'])
    sequence, captured = row['source_sequence'], row['capture']
    if sequence is not None and (type(sequence) is not int or not 1 <= sequence <= 8):
        raise ValueError()
    capture = None
    if captured is not None:
        if (type(captured) is not dict or len(captured) != len(CAPTURE_FIELDS) or set(captured) != CAPTURE_FIELDS
                or type(captured['child_exit']) is not int or not -(2**31) <= captured['child_exit'] < 2**31
                or type(captured['outcome']) is not str or captured['outcome'] not in OUTCOMES
                or any(type(captured[name]) is not bool for name in CAPTURE_FLAGS)
                or not captured['direct_child_reaped'] or row['vm_thread'] != 'joined'):
            raise ValueError()
        capture = MailboxCaptureData(captured['child_exit'], captured['outcome'],
                                     *(captured[name] for name in CAPTURE_FLAGS))
    if row['call_flow_completed'] and (sequence is None or capture is None or row['vm_thread'] != 'joined'):
        raise ValueError()
    if row['answer_published'] and (not row['call_flow_completed'] or capture is None
            or capture.child_exit != 0 or capture.outcome != 'completed'
            or not all(getattr(capture, name) for name in CAPTURE_FLAGS)):
        raise ValueError()
    return MailboxLifecycleData(row['scope_id'], sequence, row['vm_thread'],
                                *(row[name] for name in FLAGS), capture)


def lifecycle_frame(value):
    """Encode validated caller DATA only. This neither observes nor publishes."""
    try:
        data = _value(value)
        payload = json.dumps(data.as_value(), separators=(',', ':'), allow_nan=False).encode('ascii')
        if not 1 <= len(payload) <= MAX_FRAME_BYTES:
            raise ValueError()
        return len(payload).to_bytes(4, 'big') + payload
    except (ValueError, TypeError, UnicodeError, OverflowError, RecursionError):
        raise store.Refused(REFUSAL) from None


def parse_lifecycle_frame(scope, stream):
    """Read one complete bounded frame DATA; no actual channel or owner proof."""
    try:
        _scope(scope)
        if type(stream) is not bytes or not 5 <= len(stream) <= MAX_STREAM_BYTES:
            raise ValueError()
        length = int.from_bytes(stream[:4], 'big')
        if not 1 <= length <= MAX_FRAME_BYTES or len(stream) != length + 4:
            raise ValueError()
        data = _value(strict_json(stream[4:]))
        if data.scope_id != scope:
            raise ValueError()
        return data
    except (ValueError, TypeError, UnicodeError, OverflowError, RecursionError):
        raise store.Refused(REFUSAL) from None
