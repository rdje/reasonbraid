"""Full finite mailbox CLI projection DATA; no result/producer/usage authority."""
from harness_cli_answer import BEGIN, END, project_answer as _project_answer
from harness_mailbox_answer_wire import MAX_ANSWER_BYTES, classify_output

# Independent calibration against Rust's dedicated profile is a focused native
# control. These are fixed design capacities, not a runtime profile selector.
OTHER_OUTPUT_BYTES = 128 * 1024
MAX_CAPTURE_BYTES = 6 * MAX_ANSWER_BYTES + OTHER_OUTPUT_BYTES


def project_answer(stdout, stderr):
    """Return complete final text or named nonpublishable DATA, never a proof.

    Require one complete successful strict CLI turn within the combined capture
    cap. A real empty/overlimit/NUL final string has a named result. Missing,
    malformed, invalid UTF-8/surrogates, failed or partial CLI output is an error,
    never a successful empty/invalid_utf8 label. No trimming or normalization.
    The actual producer separately owns capture, original source and all joins.
    """
    return classify_output(_project_answer(stdout, stderr, maximum=MAX_CAPTURE_BYTES))
