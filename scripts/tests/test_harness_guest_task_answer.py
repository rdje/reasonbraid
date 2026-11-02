"""Bounded original-result answer data and strict CLI turn projection controls."""
import copy
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_task_answer as answer
import harness_cli_answer as grammar
from harness_guest_result import GuestExecutionResult
import harness_private_store as store


def events(text='opaque 雪\n\0\u2028 "text" '):
    return [
        {'type':'thread.started', 'thread_id':'original-thread'},
        {'type':'item.completed', 'item':{'id':'warning', 'type':'error', 'message':'native metadata diagnostic'}},
        {'type':'turn.started'},
        {'type':'item.completed', 'item':{'id':'progress', 'type':'agent_message', 'text':'earlier progress'}},
        {'type':'item.completed', 'item':{'id':'final', 'type':'agent_message', 'text':text}},
        {'type':'turn.completed', 'usage':{'input_tokens':999, 'output_tokens':1}},
    ]


def console(values=None):
    values = events() if values is None else values
    return (b'boot observations\n'+answer.BEGIN+b'\n'
            +b'\n'.join(json.dumps(value, ensure_ascii=False).encode() for value in values)
            +b'\n'+answer.END+b'\nother observations\n')


def result(stdout, changes=None):
    session = SimpleNamespace(_images=SimpleNamespace(artifact_sha256='a'*64),
                              _owner={'attempt':'controlled-original-producer'})
    report = {'scope':'fixed-trusted-diagnostic-vm',
              'artifact_qualification_sha256':session._images.artifact_sha256,
              'input_reverified':True, 'original_deadline_applied':True,
              'child':{'outcome':'completed', 'child_exit':0, 'direct_child_reaped':True,
                       'group_signals_confirmed':True, 'output_complete':True},
              'provider_usage':{'calls':999}, 'outer_outcome':'untrusted'}
    for key, value in (changes or {}).items():
        if key in report['child']:
            report['child'][key] = value
        else:
            report[key] = value
    return GuestExecutionResult._observed(session, stdout, b'', report)


class TaskAnswerControls(unittest.TestCase):
    def test_exact_final_text_progress_native_prelude_and_transport_newlines(self):
        text = '  opaque 雪\n\0\u2028 "text" $(literal)  \n'
        raw = console(events(text))
        self.assertEqual(answer.project_answer(raw, b'diagnostic stderr'), text.encode())
        self.assertEqual(answer.project_answer(raw.replace(b'\n', b'\r\n'), b''), text.encode())
        self.assertEqual(answer.project_answer(console(events('')), b''), b'')
        braces = ('{[\\"'+']}'*100)*4
        self.assertEqual(answer.project_answer(console(events(braces)),b''),braces.encode())

    def test_utf8_answer_and_combined_capture_exact_bounds_without_truncation(self):
        text = 'é'*(answer.MAX_ANSWER_BYTES//2)
        raw = console(events(text))
        self.assertEqual(len(answer.project_answer(raw, b'')), answer.MAX_ANSWER_BYTES)
        with self.assertRaises(store.Refused):
            answer.project_answer(console(events(text+'x')), b'')
        remaining = answer.MAX_CAPTURE_BYTES-len(raw)
        padded = b'x'*(remaining-1)+b'\n'+raw
        self.assertEqual(len(padded), answer.MAX_CAPTURE_BYTES)
        self.assertEqual(answer.project_answer(padded, b''), text.encode())
        with self.assertRaises(store.Refused):
            answer.project_answer(padded, b'x')

    def test_missing_duplicate_reversed_partial_or_invalid_sections_refuse(self):
        raw = console()
        cases = [b'', raw+raw, raw.replace(answer.BEGIN, b'missing'),
                 raw.replace(answer.END, b'missing'), answer.END+b'\n'+raw,
                 raw[:raw.index(answer.END)]+answer.END,
                 raw.replace(b'\n', b'\r'), raw+b'\xff',
                 raw.replace(b'{"type": "turn.started"}', b'not JSON'),
                 raw.replace(b'{"type": "turn.started"}', b'[]'),
                 raw.replace(b'{"type": "turn.started"}', b'\n')]
        for changed in cases:
            with self.subTest(changed=changed[:30]), self.assertRaises(store.Refused):
                answer.project_answer(changed, b'')
        for stdout, stderr in [(raw,b'\xff'), (bytearray(raw),b''), (raw,''), ('',b'')]:
            with self.assertRaises(store.Refused):
                answer.project_answer(stdout,stderr)

    def test_missing_failed_duplicate_or_unordered_turn_and_message_refuse(self):
        original = events()
        cases = [original[1:], original[:2]+original[3:], original[:-1],
                 original+[original[-1]], original+[original[0]],
                 original[:-1]+[{'type':'turn.failed'}],
                 original[:-1]+[{'type':'error','message':'failure'}],
                 original[:3]+original[-1:],
                 original[:3]+[original[4],original[4],original[-1]],
                 original[:2]+[original[4]]+original[2:],
                 original[:3]+[{'type':'turn.started'}]+original[3:]]
        for key, value in [('text',None), ('text',True), ('id',None), ('type',False)]:
            changed = copy.deepcopy(original)
            changed[4]['item'][key] = value
            cases.append(changed)
        changed = copy.deepcopy(original)
        changed[4]['type'] = 'item.updated'
        changed.pop(3)  # No completed agent message remains.
        cases.append(changed)
        for values in cases:
            with self.subTest(values=values), self.assertRaises(store.Refused):
                answer.project_answer(console(values),b'')

    def test_strict_duplicate_keys_surrogates_nonfinite_and_deep_json_refuse(self):
        raw = console()
        replacements = [b'{"type":"turn.started","type":"turn.started"}',
                        b'{"type":"turn.started","ignored":{"x":1,"\\u0078":2}}',
                        b'{"type":"turn.started","ignored":"\\ud800"}',
                        b'{"type":"turn.started","ignored":NaN}',
                        b'{"type":"turn.started","ignored":1e9999}',
                        b'{"type":"turn.started","ignored":'+b'['*1100+b'0'+b']'*1100+b'}']
        for replacement in replacements:
            with self.subTest(replacement=replacement[:60]), self.assertRaises(store.Refused):
                answer.project_answer(raw.replace(b'{"type": "turn.started"}',replacement),b'')
        values = events('\ud800')
        malformed = (answer.BEGIN+b'\n'+b'\n'.join(json.dumps(value).encode() for value in values)
                     +b'\n'+answer.END+b'\n')
        with self.assertRaises(store.Refused):
            answer.project_answer(malformed,b'')

        # Root object is depth0, ignored list depth1, its scalar depth32.
        at_limit = (b'{"type":"turn.started","ignored":'
                    +b'['*(answer.MAX_JSON_DEPTH-1)+b'0'
                    +b']'*(answer.MAX_JSON_DEPTH-1)+b'}')
        self.assertEqual(answer.project_answer(raw.replace(b'{"type": "turn.started"}',at_limit),b''),
                         events()[4]['item']['text'].encode())
        over_limit = at_limit.replace(b'0',b'[0]')
        with self.assertRaises(store.Refused):
            answer.project_answer(raw.replace(b'{"type": "turn.started"}',over_limit),b'')
        with patch.object(grammar,'strict_json') as decoder, self.assertRaises(store.Refused):
            grammar._event(replacements[-1])
        decoder.assert_not_called()

    def test_actual_result_projection_requires_complete_capture_but_grants_no_proof(self):
        observed = result(console(events('final data')))
        self.assertEqual(observed.task_answer(),b'final data')
        self.assertEqual(observed.task_answer(),b'final data')
        self.assertIsNone(observed.data()['provider_usage'])
        self.assertIsNone(observed.data()['outer_outcome'])
        self.assertFalse(observed.data()['launch_qualified'])
        for key, value in [('outcome','cleanup_unknown'), ('child_exit',1),
                           ('group_signals_confirmed',False), ('output_complete',False),
                           ('input_reverified',False)]:
            with self.subTest(key=key), self.assertRaises(store.Refused):
                result(console(),{key:value}).task_answer()


if __name__ == '__main__':
    unittest.main()
