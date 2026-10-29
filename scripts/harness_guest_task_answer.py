"""Bounded opaque task answer projection; no execution or settlement authority."""
import math

from harness_inference_broker import strict_json
import harness_private_store as store

MAX_ANSWER_BYTES = 32768
MAX_CAPTURE_BYTES = 65536
MAX_JSON_DEPTH = 32
BEGIN = b'RB_CODEX_JSON_BEGIN'
END = b'RB_CODEX_JSON_END'


def _refused():
    return store.Refused('bounded original task answer refused')


def _event(line):
    # Bound container nesting before invoking the JSON decoder. Quotes and
    # escapes are syntax here; braces inside opaque answer strings are data.
    depth = 0
    quoted = escaped = False
    for byte in line:
        if quoted:
            if escaped:
                escaped = False
            elif byte == 92:
                escaped = True
            elif byte == 34:
                quoted = False
        elif byte == 34:
            quoted = True
        elif byte in (123, 91):
            depth += 1
            if depth > MAX_JSON_DEPTH+1:
                raise _refused()
        elif byte in (125, 93):
            depth -= 1
    value = strict_json(line)
    if type(value) is not dict:
        raise _refused()
    # Python JSON permits escaped lone surrogates and overflowed floats. Check
    # all fields, including ignored diagnostics/usage, without interpreting them.
    pending = [(value, 0)]
    while pending:
        item, depth = pending.pop()
        if depth > MAX_JSON_DEPTH:
            raise _refused()
        if type(item) is dict:
            pending.extend((child, depth+1) for child in item.keys())
            pending.extend((child, depth+1) for child in item.values())
        elif type(item) is list:
            pending.extend((child, depth+1) for child in item)
        elif type(item) is str:
            item.encode('utf-8')
        elif type(item) is float and not math.isfinite(item):
            raise _refused()
    return value


def project_answer(stdout, stderr):
    """Project one successful CLI turn's final completed agent message as bytes.

    These arguments and the return value are untrusted data. The original
    publisher must separately retain task/source ownership and actual cleanup.
    Never trim, truncate, treat usage as accounting or infer semantic truth.
    """
    if (type(stdout) is not bytes or type(stderr) is not bytes
            or len(stdout) + len(stderr) > MAX_CAPTURE_BYTES):
        raise _refused()
    try:
        stdout.decode('utf-8')
        stderr.decode('utf-8')
        lines = stdout.replace(b'\r\n', b'\n').split(b'\n')
        if lines.count(BEGIN) != 1 or lines.count(END) != 1:
            raise _refused()
        start, end = lines.index(BEGIN), lines.index(END)
        if start >= end or end == len(lines) - 1:
            raise _refused()
        thread = active = completed = False
        answer = None
        completed_items = set()
        for line in lines[start+1:end]:
            if not line or b'\r' in line:
                raise _refused()
            event = _event(line)
            kind = event.get('type')
            if completed:
                raise _refused()
            if kind == 'thread.started':
                if thread or type(event.get('thread_id')) is not str or not event['thread_id']:
                    raise _refused()
                thread = True
            elif kind == 'turn.started':
                if not thread or active:
                    raise _refused()
                active = True
            elif kind in ('item.started', 'item.updated', 'item.completed'):
                item = event.get('item')
                if (not thread or type(item) is not dict
                        or type(item.get('id')) is not str or not item['id']
                        or type(item.get('type')) is not str or not item['type']
                        or item['id'] in completed_items):
                    raise _refused()
                # The pinned native CLI emits a model-metadata diagnostic before
                # turn.started. It cannot supply an answer or a failed turn.
                if not active and not (kind == 'item.completed' and item['type'] == 'error'):
                    raise _refused()
                if kind == 'item.completed':
                    completed_items.add(item['id'])
                    if item['type'] == 'agent_message':
                        if type(item.get('text')) is not str:
                            raise _refused()
                        answer = item['text']
            elif kind == 'turn.completed':
                if not active or answer is None:
                    raise _refused()
                active, completed = False, True
            else:
                raise _refused()
        if not completed:
            raise _refused()
        encoded = answer.encode('utf-8')
        if len(encoded) > MAX_ANSWER_BYTES:
            raise _refused()
        return encoded
    except (ValueError, UnicodeError, RecursionError, TypeError):
        raise _refused() from None
