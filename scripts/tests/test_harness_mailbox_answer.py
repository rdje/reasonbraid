"""Full finite mailbox CLI DATA projection; no actual CLI/VM completion proof."""
import hashlib
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import call, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_cli_answer as grammar
import harness_mailbox_answer as answer
import harness_mailbox_answer_wire as wire
import harness_mailbox_input as mailbox_input
import harness_private_store as store
from test_harness_guest_task_answer import console, events


def cross_cli_answer(scope, source, stdout, stderr, expected, capacities):
    """Native control calls this real independent reader and record producer."""
    if capacities != (mailbox_input.MAX_MAILBOX_BYTES, answer.MAX_ANSWER_BYTES,
                      answer.MAX_CAPTURE_BYTES, answer.OTHER_OUTPUT_BYTES):
        raise AssertionError('independent mailbox capacity contract changed')
    outcome = answer.project_answer(stdout, stderr)
    actual = (hashlib.sha256(outcome['body']).hexdigest()
              if outcome['kind'] == 'answer' else outcome['reason'])
    if actual != expected:
        raise AssertionError('independent mailbox final output changed')
    return b''.join(wire.answer_frames(scope, source, outcome))


class MailboxCliAnswerControls(unittest.TestCase):
    def test_full_escaped_and_unicode_answers_and_exact_combined_capture_limit(self):
        for text in ('\x01'*65536, 'a'+'🙂'*16383+'xxx'):
            raw = console(events(text))
            self.assertGreater(len(raw), 65536)
            outcome = answer.project_answer(raw, b'')
            self.assertEqual(outcome, {'kind':'answer', 'body':text.encode()})
            remaining = answer.MAX_CAPTURE_BYTES-len(raw)
            self.assertEqual(answer.project_answer(raw, b'x'*remaining), outcome)
            with patch.object(grammar, 'strict_json') as decoder, self.assertRaises(store.Refused):
                answer.project_answer(raw, b'x'*(remaining+1))
            decoder.assert_not_called()
            self.assertEqual(wire.decode_answer_frames('scope', 1,
                b''.join(wire.answer_frames('scope', 1, outcome))), outcome)
        self.assertEqual(answer.MAX_CAPTURE_BYTES, 524288)
        self.assertEqual(answer.OTHER_OUTPUT_BYTES, 131072)

    def test_exact_final_text_and_named_successful_nonpublishable_data(self):
        text = '  exact 雪\r\n"\\ $(literal)  \n'
        raw = console(events(text))
        expected = {'kind':'answer', 'body':text.encode()}
        self.assertEqual(answer.project_answer(raw, b'diagnostics'), expected)
        self.assertEqual(answer.project_answer(raw.replace(b'\n', b'\r\n'), b''), expected)
        for text, reason in [('', 'empty'), ('a\0b', 'contains_nul'),
                             ('\x01'*65537, 'too_large'), ('x'*65536+'\0', 'too_large')]:
            outcome = answer.project_answer(console(events(text)), b'')
            self.assertEqual(outcome, {'kind':'nonpublishable', 'reason':reason})
            frames = wire.answer_frames('scope', 1, outcome)
            self.assertEqual(len(frames), 1)
            self.assertNotIn('data_hex', json.loads(frames[0][4:]))
        # Bad capture bytes are an error, not an invented successful invalid_utf8.
        for stdout, stderr in [(raw+b'\xff', b''), (raw, b'\xff'), (b'', b''),
                               (bytearray(raw), b''), (raw, ''), (None, b'')]:
            with self.assertRaises(store.Refused):
                answer.project_answer(stdout, stderr)

    def test_partial_failed_ambiguous_or_malformed_cli_output_never_supplies_known_result(self):
        original = events('private-marker')
        for values in [original[:-1], original+[original[-1]], original[1:],
                       original[:3]+original[-1:],
                       original[:-1]+[{'type':'turn.failed', 'error':'private-marker'}]]:
            with self.assertRaises(store.Refused) as caught:
                answer.project_answer(console(values), b'')
            self.assertNotIn('private-marker', str(caught.exception))
        raw = console(original)
        for changed in [raw+raw, raw.replace(answer.END, b'missing'),
                        raw[:raw.index(answer.END)]+answer.END,
                        raw.replace(b'{"type": "turn.started"}',
                            b'{"type":"turn.started","ignored":{"x":1,"\\u0078":2}}'),
                        raw.replace(b'{"type": "turn.started"}',
                            b'{"type":"turn.started","ignored":"\\ud800"}'),
                        raw.replace(b'{"type": "turn.started"}',
                            b'{"type":"turn.started","ignored":1e9999}')]:
            with self.assertRaises(store.Refused):
                answer.project_answer(changed, b'')
        deep = b'{"type":"turn.started","ignored":'+b'['*100+b'0'+b']'*100+b'}'
        with patch.object(grammar, 'strict_json', wraps=grammar.strict_json) as decoder, self.assertRaises(store.Refused):
            answer.project_answer(raw.replace(b'{"type": "turn.started"}', deep), b'')
        # Earlier valid events are parsed; the over-depth event itself never is.
        self.assertTrue(decoder.called)
        self.assertNotIn(call(deep), decoder.call_args_list)


if __name__ == '__main__':
    unittest.main()
