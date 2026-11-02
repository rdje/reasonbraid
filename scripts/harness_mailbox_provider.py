"""Exact full mailbox synthetic source carrier; no Node/provider-use authority."""
import re

import harness_inference_broker as broker
from harness_mailbox_input import MailboxInput, validate_mailbox
import harness_private_store as store
import harness_provider_input as provider

MAX_REQUEST_BYTES = 2 * 1024 * 1024
MAX_RESPONSE_BYTES = 2 * 1024 * 1024
MODEL = 'reasonbraid-probe-model'


def validate_mailbox_body(body, expected):
    """Validate DATA with exactly one wider, original final-user text value.

    The original text is compared unchanged. A shallow validation projection
    substitutes only that value; every other field retains existing typed limits.
    This projection is never sent to the provider or treated as original custody.
    """
    validate_mailbox(expected)
    if type(body) is not dict:
        raise store.Refused('exact mailbox provider body required')
    items = body.get('input')
    if type(items) is not list or not 1 <= len(items) <= provider.MAX_ITEMS:
        raise store.Refused('bounded mailbox source items required')
    final = None
    for index, item in enumerate(items):
        if (type(item) is dict and item.get('type','message') == 'message'
                and item.get('role') == 'user'):
            content = item.get('content')
            if (type(content) is not list or len(content) != 1 or type(content[0]) is not dict
                    or set(content[0]) != {'type','text'} or content[0]['type'] != 'input_text'
                    or type(content[0]['text']) is not str):
                raise store.Refused('single typed mailbox source user text required')
            final = index
    if final is None:
        raise store.Refused('final original mailbox user text required')
    item = items[final]
    content = item.get('content')
    if (type(content) is not list or len(content) != 1 or type(content[0]) is not dict
            or set(content[0]) != {'type','text'} or content[0]['type'] != 'input_text'
            or type(content[0]['text']) is not str or content[0]['text'] != expected.decode('utf-8')):
        raise store.Refused('exact final original mailbox input required')
    projected_items = items.copy()
    projected_items[final] = {**item, 'content':[{'type':'input_text','text':''}]}
    provider.validate_body({**body,'input':projected_items})


class MailboxDiagnosticBroker(broker.Broker):
    """Synthetic fixed-policy broker retaining the actual original input file.

    Input checks establish file/cut association only. Original Node admission,
    provider ownership, source/Call binding and usage accounting stay separate.
    """
    def __init__(self, policy, credential, original_input):
        if (type(original_input) is not MailboxInput or type(policy) is not broker.Policy
                or policy.model != MODEL or policy.deadline != original_input.deadline
                or policy.max_calls != 1 or policy.max_request_bytes != MAX_REQUEST_BYTES
                or policy.max_response_bytes != MAX_RESPONSE_BYTES or policy.max_output_tokens != 2048
                or type(credential) is not str or re.fullmatch(r'synthetic-[0-9a-f]{32}',credential) is None):
            raise store.Refused('fixed original synthetic mailbox carrier required')
        original_input.check_preparation()
        self._original_input = original_input
        self._input_errors = []
        super().__init__(policy, credential)
        original_input.check_preparation()

    @property
    def private_causes(self):
        return tuple(self._input_errors)

    def _check_input(self):
        try:
            self._original_input.check_preparation()
        except (store.Refused,OSError) as error:
            self._input_errors.append(error)
            raise broker.Refused('original mailbox input refused') from error

    def _request_body(self, frame):
        self._check_input()
        result = broker._safe_body(frame, self.policy,
            _validate=lambda body:validate_mailbox_body(body,self._original_input.data))
        self._check_input()
        return result
