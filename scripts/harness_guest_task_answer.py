"""Bounded opaque task answer projection; no execution or settlement authority."""
from harness_cli_answer import BEGIN, END, MAX_JSON_DEPTH, project_answer as _project_answer
import harness_private_store as store

MAX_ANSWER_BYTES = 32768
MAX_CAPTURE_BYTES = 65536


def _refused():
    return store.Refused('bounded original task answer refused')


def project_answer(stdout, stderr):
    """Exact final successful-turn text DATA under unchanged task limits.

    Original capture, cleanup, source association and private completion proof
    remain the original publisher's responsibility. No truncation or usage credit.
    """
    try:
        encoded = _project_answer(stdout, stderr, maximum=MAX_CAPTURE_BYTES)
    except store.Refused:
        raise _refused() from None
    if len(encoded) > MAX_ANSWER_BYTES:
        raise _refused()
    return encoded
