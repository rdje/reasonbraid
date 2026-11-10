"""Protected API-key lease for trusted host dispatch; no provider I/O.

Typed input precedes key access. This primitive grants no spend or dispatch
permission: the trusted caller must enforce reservation/revocation at the actual
boundary. Secrets are handed to host curl stdin only, never a public receipt.
"""

from dataclasses import dataclass
import json
import hashlib
import math
import os
import re
import stat
import threading
import time

import harness_inference_broker as broker
import harness_private_store as store
from harness_provider_profile import QualifiedProviderProfile
from harness_runtime_profile import metadata_stamp

MAX_CREDENTIAL_BYTES = 1024
MAX_LEASE_SECONDS = 45


@dataclass(frozen=True)
class InputLimits:
    model: str
    max_request_bytes: int = 2 * 1024 * 1024
    max_output_tokens: int = 2048


class ValidatedRequest:
    """Exact bounded request data bound to the protected configuration identity."""

    def __init__(self,profile,frame):
        if type(profile) is not QualifiedProviderProfile:
            raise store.Refused('protected provider configuration required')
        profile.check()
        try:self._encoded=broker.safe_body(frame,InputLimits(profile.settings.model))
        except broker.Refused:
            raise store.Refused('typed provider request refused') from None
        self._body_sha256=hashlib.sha256(self._encoded).digest()
        self.profile=profile
        self.profile_sha256=profile.sha256

    @property
    def encoded(self):return self._encoded

    def check(self,profile):
        if type(profile) is not QualifiedProviderProfile or profile is not self.profile or profile.sha256!=self.profile_sha256:
            raise store.Refused('provider request profile binding refused')
        profile.check()
        if type(self._encoded) is not bytes or hashlib.sha256(self._encoded).digest()!=self._body_sha256:
            raise store.Refused('admitted provider request bytes changed')
        # Trusted Python callers still cannot accidentally replace admitted bytes.
        try:
            frame=json.dumps({'version':1,'method':'POST','path':'/v1/responses','body':broker.strict_json(self.encoded)}).encode()
            current=broker.safe_body(frame,InputLimits(profile.settings.model))
        except (broker.Refused,ValueError,TypeError):
            raise store.Refused('typed provider request changed') from None
        if current!=self.encoded:raise store.Refused('typed provider request changed')

    def __repr__(self):return '<ValidatedRequest redacted>'


def guard(deadline,cancel):
    if type(deadline) not in (int,float) or not math.isfinite(deadline) or not 0<deadline-time.monotonic()<=MAX_LEASE_SECONDS:
        raise store.Refused('finite credential lease deadline required')
    if cancel is not None and (type(cancel) is not threading.Event or cancel.is_set()):
        raise store.Refused('credential lease cancelled or unqualified')


def credential(data,version):
    def pairs(items):
        value={}
        for key,item in items:
            if key in value:raise store.Refused('duplicate credential field refused')
            value[key]=item
        return value
    def nonfinite(_):raise store.Refused('nonfinite credential refused')
    if type(data) is not bytes or not 1<=len(data)<=MAX_CREDENTIAL_BYTES:
        raise store.Refused('bounded credential envelope required')
    try:value=json.loads(data.decode('utf-8'),object_pairs_hook=pairs,parse_constant=nonfinite)
    except (ValueError,UnicodeError,RecursionError):
        raise store.Refused('protected credential envelope refused') from None
    if (type(value) is not dict or set(value)!={'version','kind','value'}
            or type(value['version']) is not str or value['version']!=version or value['kind']!='api-key'
            or type(value['value']) is not str or not re.fullmatch(r'[A-Za-z0-9_.+=/-]{8,512}',value['value'])):
        raise store.Refused('versioned API credential required')
    return value['value'].encode('ascii')


def _checked_request_shadow(request, profile):
    if type(request) is ValidatedRequest:
        request.check(profile)
        return request.encoded
    # Local import avoids the existing MailboxInput -> HeldBytes -> credential
    # module cycle. This closed physical request family opens no key or worker.
    from harness_mailbox_request_inputs import MailboxValidatedRequest
    if type(request) is not MailboxValidatedRequest:
        raise store.Refused('validated provider request required')
    request.check(profile)
    return request._reflection_shadow


class CredentialLease:
    """Held private key identity; caller owns authorization and transport cleanup."""

    def __init__(self,profile,request,*,deadline,cancel=None):
        self.fd=-1;self.closed=False;self._value=None;self.reads=0;self.checks=0
        self.version=None
        try:
            guard(deadline,cancel)
            shadow = _checked_request_shadow(request, profile)
            self.profile=profile;self.request=request;self.deadline=deadline;self.cancel=cancel
            self._origin_request=request
            self.version=profile.settings.credential_version
            self.name=profile.settings.credential_path.rsplit('/',1)[1]
            directory=profile.credential_directory;directory.check()
            self.fd=os.open(self.name,os.O_RDONLY|os.O_NONBLOCK|os.O_NOFOLLOW|os.O_CLOEXEC,dir_fd=directory.fd)
            before=store.validate(self.fd,directory.device,directory=False,private=True)
            if not 1<=before.st_size<=MAX_CREDENTIAL_BYTES:raise store.Refused('bounded private credential required')
            data=os.pread(self.fd,MAX_CREDENTIAL_BYTES+1,0);self.reads=1
            if len(data)!=before.st_size:raise store.Refused('credential extent changed')
            self._value=credential(data,self.version);self.stamp=metadata_stamp(before)
            if self._value in shadow:raise store.Refused('credential in provider input refused')
            self.check()
        except (store.Refused,OSError):
            self.close()
            raise store.Refused('protected credential lease refused') from None
        except BaseException:
            self.close()
            raise

    def check(self):
        try:self._check()
        except (store.Refused,OSError):
            raise store.Refused('protected credential lease refused') from None

    def _check(self):
        if self.closed:raise store.Refused('closed credential lease')
        if self.request is not self._origin_request:
            raise store.Refused('original credential request required')
        guard(self.deadline,self.cancel);_checked_request_shadow(self.request,self.profile)
        directory=self.profile.credential_directory
        held=store.validate(self.fd,directory.device,directory=False,private=True)
        named=os.stat(self.name,dir_fd=directory.fd,follow_symlinks=False)
        if metadata_stamp(held)!=self.stamp or metadata_stamp(named)!=self.stamp or not stat.S_ISREG(named.st_mode):
            raise store.Refused('held/named credential changed')
        self.checks+=1

    def curl_stdin(self):
        self.check()
        return b'header = "Authorization: Bearer '+self._value+b'"\n'

    def receipt(self):
        # Lifecycle observation, not a current-validity or authorization claim.
        return {'scope':'protected-host-credential-lease','state':'closed' if self.closed else 'held',
                'credential_version':self.version,'credential_reads':self.reads,'identity_checks_completed':self.checks,
                'credential_emitted_in_receipt':False,'memory_zeroization':False,'provider_calls':0,
                'authorization_qualified':False,'transport_qualified':False,'launch_qualified':False}

    def close(self):
        self._value=None
        self.closed=True
        fd,self.fd=self.fd,-1
        if fd>=0:os.close(fd)

    def __repr__(self):return '<CredentialLease closed redacted>' if self.closed else '<CredentialLease held redacted>'
    def __enter__(self):return self
    def __exit__(self,*args):self.close()
