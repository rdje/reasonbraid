"""Private provider completion facts; no dispatch, guest or spending authority.

Read only a host-held AcceptedStream bound to its exact originating lease.
Actual producer wiring and durable admitted-attempt accounting are separate.
"""

from dataclasses import dataclass
import re

import harness_private_store as store
from harness_provider_response import AcceptedStream, MAX_RESPONSE_BYTES, _response_limit

MAX_COUNT = 2**63 - 1
PROVIDER_ID = re.compile(r"[A-Za-z0-9][A-Za-z0-9._:-]{0,255}")


def measured_count(value):
    """Preserve a representable nonnegative whole dimension, otherwise unknown."""
    return value if type(value) is int and 0 <= value <= MAX_COUNT else None


@dataclass(frozen=True, repr=False, init=False)
class CompletedResponse:
    """Immutable private facts, not provider billing or an agent-turn verdict."""

    _request: object
    _provider_response_id: str
    _input_tokens: int | None
    _output_tokens: int | None
    _response_body: bytes

    def __init__(self, stream, lease):
        try:
            if type(stream) is not AcceptedStream:
                raise store.Refused('host accepted stream required')
            stream.check_origin(lease)
            body = stream.body
            if type(body) is not bytes or not 0 < len(body) <= _response_limit(lease.request):
                raise store.Refused('bounded original admitted response body required')
            events = stream.events
            terminal = [event for event in events if event['type'] == 'response.completed']
            if (len(terminal) != 1 or events[-1] is not terminal[0]
                    or any(event['type'] in ('response.failed', 'response.incomplete',
                                              'response.cancelled', 'error') for event in events)):
                raise store.Refused('one final provider completion required')
            response = terminal[0].get('response')
            if (type(response) is not dict or response.get('status') != 'completed'
                    or response.get('error') is not None or response.get('incomplete_details') is not None):
                raise store.Refused('completed provider state required')
            identifier = response.get('id')
            if type(identifier) is not str or not PROVIDER_ID.fullmatch(identifier):
                raise store.Refused('bounded provider response identity required')
            for event in events:
                if event['type'] in ('response.created', 'response.in_progress'):
                    earlier = event.get('response')
                    if type(earlier) is not dict or earlier.get('id') != identifier:
                        raise store.Refused('provider response identities disagree')
            usage = response.get('usage')
            if type(usage) is not dict:
                usage = {}
            # Responses output_tokens already includes reasoning/format tokens.
            # Neither breakdowns nor total_tokens fill in missing dimensions.
            input_tokens = measured_count(usage.get('input_tokens'))
            output_tokens = measured_count(usage.get('output_tokens'))
            stream.check_origin(lease)
            object.__setattr__(self, '_request', lease.request)
            object.__setattr__(self, '_provider_response_id', identifier)
            object.__setattr__(self, '_input_tokens', input_tokens)
            object.__setattr__(self, '_output_tokens', output_tokens)
            object.__setattr__(self, '_response_body', body)
        except (store.Refused, ValueError, TypeError, AttributeError, KeyError, OSError):
            raise store.Refused('protected provider completion refused') from None

    @property
    def provider_response_id(self):
        return self._provider_response_id

    @property
    def usage(self):
        return {'input_tokens': self._input_tokens, 'output_tokens': self._output_tokens}

    def belongs_to(self, request):
        return self._request is request

    def response_body_for(self, request):
        """Return original admitted bytes for the exact original request only.

        These are bounded immutable response data, available after protected
        input cleanup; no lease/key/stream owner is retained here. This grants
        no live transport permission, usage fact or completed outer outcome.
        """
        if request is not self._request:
            raise store.Refused('original completed response request required')
        _response_limit(request)  # Recognize only the same closed physical families.
        return self._response_body

    def receipt(self):
        return {'scope': 'private-provider-completion-semantics',
                'completion_semantics_validated': True,
                'input_tokens_known': self._input_tokens is not None,
                'output_tokens_known': self._output_tokens is not None,
                'credential_emitted': False, 'accounting_authority': False,
                'transport_qualified': False, 'authorization_qualified': False,
                'launch_qualified': False, 'agent_turn_completed': False}

    def __repr__(self):
        return '<CompletedResponse private redacted>'
