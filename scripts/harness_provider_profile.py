"""Protected host-only provider configuration snapshot, with no key read or I/O.

A valid profile is configuration intent, not TLS, credential, spend or launch
qualification. The host operator supplies it; guest requests cannot select it.
"""

from contextlib import ExitStack
from dataclasses import dataclass
import hashlib
import ipaddress
import json
import os
import re
import stat
from urllib.parse import urlsplit

from harness_guest_assets import PROFILE_ID
import harness_private_store as store
from harness_runtime_profile import metadata_stamp, relative_path

MAX_PROFILE_BYTES = 4096


@dataclass(frozen=True)
class ProviderSettings:
    endpoint: str
    model: str
    credential_path: str
    credential_version: str
    attempts: str


def endpoint(value):
    if type(value) is not str or not 1<=len(value)<=2048 or any(ord(c)<=32 or ord(c)>=127 for c in value):
        raise store.Refused('canonical provider HTTPS endpoint required')
    try:
        parts=urlsplit(value);host=parts.hostname;port=parts.port
    except ValueError:
        raise store.Refused('canonical provider HTTPS endpoint required') from None
    if (parts.scheme!='https' or parts.path!='/v1/responses' or parts.query or parts.fragment
            or parts.username is not None or parts.password is not None or port not in (None,443)
            or type(host) is not str or host!=host.lower() or len(host)>253
            or parts.netloc not in (host,host+':443') or value!='https://'+parts.netloc+'/v1/responses'):
        raise store.Refused('fixed provider HTTPS route required')
    labels=host.split('.')
    if (len(labels)<2 or not re.match(r'[a-z]',labels[-1])
            or any(not re.fullmatch(r'[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?',label) for label in labels)):
        raise store.Refused('canonical provider DNS name required')
    try:ipaddress.ip_address(host)
    except ValueError:pass
    else:raise store.Refused('provider DNS name required')
    return value


def strict_settings(data):
    if type(data) is not bytes or not 1<=len(data)<=MAX_PROFILE_BYTES:
        raise store.Refused('bounded provider profile required')
    def pairs(items):
        result={}
        for key,value in items:
            if key in result:raise store.Refused('duplicate provider profile field refused')
            result[key]=value
        return result
    def nonfinite(_):raise store.Refused('nonfinite provider profile refused')
    try:value=json.loads(data.decode('utf-8'),object_pairs_hook=pairs,parse_constant=nonfinite)
    except (ValueError,UnicodeError,RecursionError):
        raise store.Refused('invalid bounded provider profile') from None
    if (type(value) is not dict or set(value)!={'version','profile','endpoint','model','credential','attempts','tls'}
            or type(value['version']) is not int or value['version']!=1 or value['profile']!=PROFILE_ID
            or type(value['tls']) is not dict or value['tls']!={'minimum':'1.3','trust':'system'}):
        raise store.Refused('fixed provider profile/TLS intent required')
    target=endpoint(value['endpoint']);model=value['model'];credential=value['credential']
    if type(model) is not str or not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}',model):
        raise store.Refused('bounded operator-selected model required')
    if (type(credential) is not dict or set(credential)!={'path','version'}
            or type(credential['version']) is not str or not re.fullmatch(r'[A-Za-z0-9_.-]{1,128}',credential['version'])):
        raise store.Refused('versioned provider credential reference required')
    reference=relative_path(credential['path']);attempts=relative_path(value['attempts'])
    if '/' not in reference or reference==attempts or reference.startswith(attempts+'/') or attempts.startswith(reference+'/'):
        raise store.Refused('credential reference outside attempts required')
    return ProviderSettings(target,model,reference,credential['version'],attempts)


class QualifiedProviderProfile:
    """Held private configuration and directory identities; secrets stay unread."""

    def __init__(self,relative):
        self.stack=ExitStack();self.closed=False;self.fd=-1
        try:
            relative_path(relative);parent,_,name=relative.rpartition('/')
            if not parent:raise store.Refused('protected provider profile directory required')
            self.root=self.stack.enter_context(store.Directory.root())
            self.directory=self.stack.enter_context(self.root.walk(parent,private=True))
            self.name=name;self.relative=relative
            self.fd=os.open(name,os.O_RDONLY|os.O_NONBLOCK|os.O_NOFOLLOW|os.O_CLOEXEC,dir_fd=self.directory.fd)
            self.stack.callback(os.close,self.fd)
            before=store.validate(self.fd,self.directory.device,directory=False,private=True)
            if not 1<=before.st_size<=MAX_PROFILE_BYTES:raise store.Refused('bounded private provider profile required')
            data=os.pread(self.fd,MAX_PROFILE_BYTES+1,0)
            if len(data)!=before.st_size:raise store.Refused('provider profile extent changed')
            self.settings=strict_settings(data);self.stamp=metadata_stamp(before)
            self.sha256=hashlib.sha256(data).hexdigest()
            if (relative==self.settings.credential_path or relative==self.settings.attempts
                    or relative.startswith(self.settings.attempts+'/')):
                raise store.Refused('provider configuration outside attempts required')
            secret_parent,_,_=self.settings.credential_path.rpartition('/')
            self.credential_directory=self.stack.enter_context(self.root.walk(secret_parent,private=True))
            self.attempts=self.stack.enter_context(self.root.walk(self.settings.attempts,private=True))
            self.check()
        except BaseException:
            self.close();raise

    def check(self):
        if self.closed:raise store.Refused('closed provider profile')
        for directory in (self.directory,self.credential_directory,self.attempts):
            if not directory.still_named_by(self.root):raise store.Refused('provider directory name changed')
        held=store.validate(self.fd,self.directory.device,directory=False,private=True)
        named=os.stat(self.name,dir_fd=self.directory.fd,follow_symlinks=False)
        if metadata_stamp(held)!=self.stamp or metadata_stamp(named)!=self.stamp or not stat.S_ISREG(named.st_mode):
            raise store.Refused('held/named provider profile changed')

    def receipt(self):
        self.check()
        return {'scope':'protected-provider-configuration-intent','profile':PROFILE_ID,'profile_sha256':self.sha256,
                'tls_minimum_intent':'1.3','trust_intent':'system','credential_version':self.settings.credential_version,
                'credential_reads':0,'provider_calls':0,'vm_starts':0,'transport_qualified':False,
                'production_profile_qualified':False,'launch_qualified':False}

    def close(self):
        if not self.closed:self.stack.close();self.fd=-1;self.closed=True

    def __enter__(self):return self
    def __exit__(self,*args):self.close()


if __name__=='__main__':
    import sys
    if len(sys.argv)!=2:
        print('one protected provider profile reference required',file=sys.stderr)
        raise SystemExit(2)
    try:
        with QualifiedProviderProfile(sys.argv[1]) as profile:
            print(json.dumps(profile.receipt(),sort_keys=True))
    except (store.Refused,OSError):
        print('protected provider profile refused',file=sys.stderr)
        raise SystemExit(1)
