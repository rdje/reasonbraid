"""Focused controls for prepared private provider completion facts."""

import copy
from dataclasses import FrozenInstanceError
import json
from pathlib import Path
import sys
import threading
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_private_store as store
import harness_provider_receipt as receipt
from harness_provider_credentials import ValidatedRequest
from probe_harness_startup import response_stream
from test_harness_provider_credentials import key_fixture, frame, KEY
from test_harness_provider_response import admit, event, lease, output


def decoded():
    return [json.loads(line[6:]) for line in response_stream().splitlines() if line.startswith(b'data: ')]


def stream(key, events):
    return admit(key, output(b''.join(event(value) for value in events)))


class ProviderReceiptControls(unittest.TestCase):
    def test_old_stream_cannot_rebind_completed_facts_to_valid_replacement_request(self):
        with key_fixture() as (_,profile,_),lease(profile) as key:
            original = key.request
            accepted = admit(key,output())
            facts = receipt.CompletedResponse(accepted,key)
            replacement = ValidatedRequest(profile,frame(profile,'distinct later request'))
            key.request = replacement
            with self.assertRaises(store.Refused): receipt.CompletedResponse(accepted,key)
            self.assertTrue(facts.belongs_to(original))
            self.assertFalse(facts.belongs_to(replacement))
            self.assertIs(facts.response_body_for(original),accepted.body)

    def test_completed_response_is_private_immutable_and_bound_to_original_request(self):
        with key_fixture() as (_, profile, _), lease(profile) as key:
            accepted = admit(key, output())
            facts = receipt.CompletedResponse(accepted, key)
            self.assertEqual(facts.provider_response_id, 'resp_probe')
            self.assertEqual(facts.usage, {'input_tokens': 1, 'output_tokens': 1})
            self.assertTrue(facts.belongs_to(key.request))
            self.assertFalse(facts.belongs_to(ValidatedRequest(profile, frame(profile))))
            self.assertIs(facts.response_body_for(key.request),accepted.body)
            facts.usage['input_tokens'] = 0
            self.assertEqual(facts.usage['input_tokens'], 1)
            with self.assertRaises(FrozenInstanceError):
                facts._input_tokens = 0
            with self.assertRaises(FrozenInstanceError):
                facts._response_body = b'replacement'
            text = repr(facts) + json.dumps(facts.receipt())
            for private in (KEY, 'resp_probe', 'provider_response_id'):
                self.assertNotIn(private, text)
            for flag in ('accounting_authority', 'transport_qualified', 'authorization_qualified',
                         'launch_qualified', 'agent_turn_completed'):
                self.assertFalse(facts.receipt()[flag])
            accepted.events[-1]['response']['usage']['input_tokens'] = 999
            self.assertEqual(facts.usage['input_tokens'], 1)

    def test_original_body_survives_key_cleanup_without_retaining_lease_or_stream(self):
        with key_fixture() as (_, profile, _), lease(profile) as key:
            accepted = admit(key,output())
            body,request = accepted.body,key.request
            facts = receipt.CompletedResponse(accepted,key)
            other = ValidatedRequest(profile,frame(profile))
            for foreign in (other,{'body':body},None):
                with self.assertRaisesRegex(store.Refused,'^original completed response request required$'):
                    facts.response_body_for(foreign)
            self.assertEqual(other.encoded,request.encoded)  # equality is not original identity
            accepted._body = b'changed host stream field'
            key.close()
            self.assertIs(facts.response_body_for(request),body)
            self.assertFalse(any(value is key or value is accepted for value in vars(facts).values()))
            text = repr(facts)+json.dumps(facts.receipt())
            for private in (KEY,body.decode(),'response.completed'):
                self.assertNotIn(private,text)
            self.assertFalse(facts.receipt()['accounting_authority'])
            self.assertFalse(facts.receipt()['agent_turn_completed'])

    def test_original_body_does_not_fill_unknown_token_counts(self):
        with key_fixture() as (_,profile,_),lease(profile) as key:
            values = decoded();values[-1]['response']['usage'] = None
            accepted = stream(key,values)
            facts = receipt.CompletedResponse(accepted,key)
            self.assertEqual(facts.response_body_for(key.request),accepted.body)
            self.assertEqual(facts.usage,{'input_tokens':None,'output_tokens':None})
            self.assertFalse(facts.receipt()['input_tokens_known'])
            self.assertFalse(facts.receipt()['output_tokens_known'])

    def test_guest_dictionary_and_swapped_identical_credential_lease_refuse(self):
        with key_fixture() as (_, profile, _), lease(profile) as key, lease(profile) as other:
            accepted = admit(key, output())
            for forged in (accepted.events, {'response': decoded()[-1]['response']},
                           {'provider_response_id': 'resp_probe', 'usage': {'input_tokens': 0}}):
                with self.assertRaises(store.Refused):
                    receipt.CompletedResponse(forged, key)
            with self.assertRaises(store.Refused):
                receipt.CompletedResponse(accepted, other)
            key.close()
            with self.assertRaises(store.Refused):
                receipt.CompletedResponse(accepted, key)

    def test_counts_are_independent_unknown_or_exact_zero_without_breakdown_addition(self):
        with key_fixture() as (_, profile, _), lease(profile) as key:
            cases = [None, {}, {'total_tokens': 8},
                     {'input_tokens': True, 'output_tokens': -1},
                     {'input_tokens': 1.5, 'output_tokens': '4'},
                     {'input_tokens': receipt.MAX_COUNT + 1, 'output_tokens': None}]
            for usage in cases:
                values = decoded(); values[-1]['response']['usage'] = usage
                self.assertEqual(receipt.CompletedResponse(stream(key, values), key).usage,
                                 {'input_tokens': None, 'output_tokens': None})
            values = decoded()
            values[-1]['response']['usage'] = {'input_tokens': 0, 'output_tokens': 12,
                'total_tokens': 12, 'input_tokens_details': {'cached_tokens': 7},
                'output_tokens_details': {'reasoning_tokens': 9}, 'cost': 0, 'confidence': 'exact'}
            facts = receipt.CompletedResponse(stream(key, values), key)
            self.assertEqual(facts.usage, {'input_tokens': 0, 'output_tokens': 12})
            values[-1]['response']['usage'] = {'input_tokens': receipt.MAX_COUNT, 'output_tokens': False}
            self.assertEqual(receipt.CompletedResponse(stream(key, values), key).usage,
                             {'input_tokens': receipt.MAX_COUNT, 'output_tokens': None})

    def test_missing_conflicting_duplicate_or_nonfinal_completion_refuses(self):
        with key_fixture() as (_, profile, _), lease(profile) as key:
            original = decoded()
            cases = [original[:-1], original + [copy.deepcopy(original[-1])],
                     original + [{'type': 'response.output_text.done', 'text': 'later'}],
                     [{'type': 'response.completed'}]]
            for change in ('id', 'status', 'error', 'incomplete_details'):
                values = decoded()
                values[-1]['response'][change] = {'id': 'resp_other', 'status': 'incomplete',
                    'error': {'message': 'failure'}, 'incomplete_details': {'reason': 'max_output_tokens'}}[change]
                cases.append(values)
            for terminal in ('response.failed', 'response.incomplete', 'response.cancelled', 'error'):
                cases.append([{'type': terminal}] + decoded())
            for values in cases:
                with self.assertRaises(store.Refused):
                    receipt.CompletedResponse(stream(key, values), key)

    def test_provider_identifier_bounds_and_no_fixed_prefix_assumption(self):
        with key_fixture() as (_, profile, _), lease(profile) as key:
            for identifier in ('', 'x' * 257, 'response id', 'é', 7, None):
                values = decoded()
                for value in (values[0], values[-1]):
                    value['response']['id'] = identifier
                with self.assertRaises(store.Refused):
                    receipt.CompletedResponse(stream(key, values), key)
            values = decoded()
            for value in (values[0], values[-1]):
                value['response']['id'] = 'opaque-provider:response-1'
            self.assertEqual(receipt.CompletedResponse(stream(key, values), key).provider_response_id,
                             'opaque-provider:response-1')

    def test_cancellation_during_semantic_admission_refuses_without_private_text(self):
        with key_fixture() as (_, profile, _):
            cancelled = threading.Event()
            with lease(profile, cancelled) as key:
                accepted = admit(key, output())
                original = receipt.measured_count
                def cancel(value):
                    cancelled.set()
                    return original(value)
                with patch.object(receipt, 'measured_count', side_effect=cancel):
                    with self.assertRaisesRegex(store.Refused, '^protected provider completion refused$'):
                        receipt.CompletedResponse(accepted, key)


if __name__ == '__main__':
    unittest.main()
