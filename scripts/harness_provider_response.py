"""Bounded private Responses SSE admission; no dispatch, usage or spend authority.

Only a trusted host caller supplies actual child evidence. Passing dictionaries
here is data validation, never certification of a guest's accounting claims.
"""

from contextlib import contextmanager
import copy
import json
import re

import harness_inference_broker as broker
import harness_private_store as store
import harness_provider_input as structure
from harness_provider_credentials import CredentialLease, ValidatedRequest

MAX_RESPONSE_BYTES = 1024 * 1024
MAX_METADATA_BYTES = 1024
MAX_DIAGNOSTIC_BYTES = 8192
MAX_EVENTS = 256
MARKER = b'\nRB_PROVIDER_META\n'
EVENT_TYPE = re.compile(r'(?:response\.[a-z][a-z0-9_.]{0,127}|error)')
CONTENT_TYPE = re.compile(rb'text/event-stream(?:;[ \t]*charset=(?:utf-8|"utf-8"))?',re.IGNORECASE)


def child_complete(process, total):
    if (type(process) is not dict or process.get('outcome') != 'completed'
            or type(process.get('child_exit')) is not int or process['child_exit'] != 0
            or any(process.get(key) is not True for key in ('direct_child_reaped','group_signals_confirmed',
                                                           'output_complete','final_cpu_observed'))
            or process.get('strength') != 'monitored' or process.get('accounting_scope') != 'trusted-direct-process'
            or process.get('hard_caps') is not False or process.get('launch_qualified') is not False
            or process.get('peak_memory_bytes') is not None or process.get('process_tree_cpu_seconds') is not None
            or process.get('process_tree_memory_bytes') is not None
            or type(process.get('output_retained_bytes')) is not int or process['output_retained_bytes'] != total
            or type(process.get('output_observed_bytes')) is not int or process['output_observed_bytes'] != total):
        raise store.Refused('complete trusted child evidence required')


def _response_limit(request):
    """Closed physical family bound only; no current lease or dispatch permit."""
    if type(request) is ValidatedRequest:
        return MAX_RESPONSE_BYTES
    # Keep the existing MailboxInput/HeldBytes/response import cycle lazy.
    from harness_mailbox_request_inputs import MailboxValidatedRequest
    from harness_mailbox_provider import MAX_RESPONSE_BYTES as mailbox_maximum
    if type(request) is not MailboxValidatedRequest:
        raise store.Refused('validated provider response family required')
    return mailbox_maximum


def split_metadata(output):
    """Legacy bounded DATA parser; its original ceiling stays unchanged."""
    return _split_metadata(output, MAX_RESPONSE_BYTES)


def _split_metadata(output, maximum):
    if type(output) is not bytes or not 0 < len(output) <= maximum+MAX_METADATA_BYTES:
        raise store.Refused('bounded private provider output required')
    pieces=output.rsplit(MARKER,1)
    if len(pieces)!=2: raise store.Refused('terminal provider metadata required')
    body,metadata=pieces
    if not 0<len(body)<=maximum or not 0<len(metadata)<=MAX_METADATA_BYTES:
        raise store.Refused('provider output extent refused')
    fields=metadata.split(b'\n')
    if (len(fields)!=5 or fields[-1]!=b'' or fields[0]!=b'200' or fields[1]!=b'0' or fields[2]!=b'0'
            or not CONTENT_TYPE.fullmatch(fields[3])):
        raise store.Refused('provider status trust redirect or type refused')
    return body


def events(body, secret):
    # Preserve accepted bytes; normalize only serializable CRLF for the visitor.
    normalized=body.replace(b'\r\n',b'\n')
    if b'\r' in normalized or not normalized.endswith(b'\n\n'):
        raise store.Refused('complete provider SSE framing required')
    normalized.decode('utf-8')  # strict, no replacement of invalid upstream bytes
    current=[]; label=None; data=None
    for line in normalized.split(b'\n'):
        if not line:
            if data is None:
                if label is not None: raise store.Refused('provider event without data')
                continue
            value=broker.strict_json(data)
            structure.bounded_tree(value)
            if (type(value) is not dict or type(value.get('type')) is not str or not EVENT_TYPE.fullmatch(value['type'])
                    or label is not None and label!=value['type']):
                raise store.Refused('typed provider event refused')
            if 'sequence_number' in value and (type(value['sequence_number']) is not int or not 0<=value['sequence_number']<=2**31-1):
                raise store.Refused('provider sequence type refused')
            # JSON escapes in either values or keys must not conceal this key.
            decoded=json.dumps(value,ensure_ascii=False,separators=(',',':')).encode('utf-8')
            if secret in decoded: raise store.Refused('decoded provider credential reflection refused')
            current.append(value)
            if len(current)>MAX_EVENTS: raise store.Refused('provider event count refused')
            label=None;data=None
        elif line.startswith(b':'):
            if len(line)>4096: raise store.Refused('provider comment bound exceeded')
        elif line.startswith(b'event: '):
            if label is not None or data is not None: raise store.Refused('provider event label order refused')
            label=line[7:].decode('ascii')
            if not EVENT_TYPE.fullmatch(label): raise store.Refused('provider event label refused')
        elif line.startswith(b'data: '):
            if data is not None: raise store.Refused('multiline provider data refused')
            data=line[6:]
        else: raise store.Refused('provider SSE field refused')
    if data is not None or label is not None or not current:
        raise store.Refused('complete nonempty provider events required')
    return tuple(current)


@contextmanager
def _credential_material(lease):
    """Borrow one closed actual credential family; never accept a data adapter."""
    if type(lease) is CredentialLease:
        lease.check()
        yield lease.request, lease._value
        lease.check()
        return
    from harness_mailbox_source_credential import MailboxSourceCredential
    if type(lease) is not MailboxSourceCredential:
        raise store.Refused('actual protected response credential required')
    with lease._state._lock:
        lease.check()
        yield lease._state._inputs[-1], lease._state._value
        lease.check()


class AcceptedStream:
    """Private accepted bytes/events, with redacted observations only."""
    def __init__(self,lease,stdout,stderr,process):
        try:
            with _credential_material(lease) as (request, secret):
                maximum = _response_limit(request)
                if type(stderr) is not bytes or len(stderr)>MAX_DIAGNOSTIC_BYTES or stderr:
                    raise store.Refused('clean bounded provider diagnostic required')
                if type(stdout) is not bytes or not 0<len(stdout)<=maximum+MAX_METADATA_BYTES:
                    raise store.Refused('bounded private provider bytes required')
                child_complete(process,len(stdout)+len(stderr))
                if secret in stdout or secret in stderr:
                    raise store.Refused('raw provider credential reflection refused')
                body=_split_metadata(stdout, maximum)
                parsed=events(body,secret)
            self._body=body
            self._events=parsed
            self._origin_lease=lease
            self._origin_request=request
        except (ValueError,OSError,UnicodeError,RecursionError,TypeError,AttributeError):
            raise store.Refused('protected provider response refused') from None

    @property
    def body(self): return self._body
    @property
    def events(self): return copy.deepcopy(self._events)

    def check_origin(self,lease):
        """Check exact trusted-host origin, not equivalence of credential bytes.

        This is an in-process association, never a guest or spend attestation.
        """
        if self._origin_lease is not lease:
            raise store.Refused('provider response origin refused')
        with _credential_material(lease) as (request, _secret):
            if request is not self._origin_request:
                raise store.Refused('provider response request origin refused')

    def _request_for(self, lease):
        self.check_origin(lease)
        return self._origin_request

    def receipt(self):
        return {'scope':'bounded-private-provider-response','response_bytes':len(self._body),
                'event_count':len(self._events),'credential_emitted':False,'provider_identifiers_qualified':False,
                'usage_qualified':False,'authorization_qualified':False,'transport_qualified':False,'launch_qualified':False}

    def __repr__(self): return '<AcceptedStream private redacted>'
