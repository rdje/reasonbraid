from contextlib import contextmanager
import json
import os
from pathlib import Path
import sys
import threading
import time
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_provider_credentials as credentials
import harness_provider_profile as provider
import harness_private_store as store
from test_harness_provider_profile import profile_file
from test_harness_monitored_worker import fixture

KEY='synthetic-credential-control-value'


def frame(profile,text='synthetic request'):
    return json.dumps({'version':1,'method':'POST','path':'/v1/responses','body':{
        'model':profile.settings.model,'input':[{'role':'user','content':text}],
        'tools':[],'stream':True,'store':False}}).encode()


@contextmanager
def key_fixture(*,with_key=True):
    with fixture() as work:
        relative,value=profile_file(work)
        with provider.QualifiedProviderProfile(relative) as profile:
            data=json.dumps({'kind':'api-key','version':value['credential']['version'],'value':KEY}).encode()
            if with_key:profile.credential_directory.create_file('api-key.json',data,maximum=1024)
            yield work,profile,data


class ProviderCredentialControls(unittest.TestCase):
    def test_private_readonly_lease_hands_off_only_stdin_and_closes_without_zeroization_claim(self):
        with key_fixture() as (_,profile,data):
            request=credentials.ValidatedRequest(profile,frame(profile))
            with credentials.CredentialLease(profile,request,deadline=time.monotonic()+3) as lease:
                self.assertEqual(lease.curl_stdin(),b'header = "Authorization: Bearer '+KEY.encode()+b'"\n')
                self.assertNotIn(KEY,repr(lease)+repr(request)+json.dumps(lease.receipt()))
                receipt=lease.receipt();self.assertEqual(receipt['credential_reads'],1)
                self.assertFalse(receipt['authorization_qualified']);self.assertFalse(receipt['transport_qualified'])
                self.assertFalse(receipt['memory_zeroization']);fd=lease.fd
                with self.assertRaises(OSError):os.write(fd,b'changed')
            self.assertIsNone(lease._value);self.assertEqual(lease.receipt()['state'],'closed')
            with self.assertRaises(OSError):os.fstat(fd)
            with self.assertRaises(store.Refused):lease.curl_stdin()
            self.assertEqual(profile.credential_directory.read_file('api-key.json'),data)

    def test_invalid_input_wrong_model_or_raw_request_refuses_before_key_access(self):
        with key_fixture(with_key=False) as (_,profile,_):
            original=credentials.os.open;key_opens=[]
            def opened(name,*args,**kwargs):
                if name=='api-key.json':key_opens.append(name)
                return original(name,*args,**kwargs)
            with patch.object(credentials.os,'open',side_effect=opened):
                for raw in (b'not JSON',frame(profile).replace(b'operator-model',b'other-model')):
                    with self.assertRaises(store.Refused):credentials.ValidatedRequest(profile,raw)
                bad=json.loads(frame(profile));bad['body']['input']=[{'role':'user','content':[{'type':'input_file','file_url':'https://example.invalid/'}]}]
                with self.assertRaises(store.Refused):credentials.ValidatedRequest(profile,json.dumps(bad).encode())
                with self.assertRaises(store.Refused):credentials.CredentialLease(profile,frame(profile),deadline=time.monotonic()+3)
            self.assertEqual(key_opens,[])

    def test_pre_cancelled_invalid_deadline_and_signal_refuse_before_key_access(self):
        with key_fixture(with_key=False) as (_,profile,_):
            request=credentials.ValidatedRequest(profile,frame(profile));cancel=threading.Event();cancel.set()
            original=credentials.os.open;key_opens=[]
            def opened(name,*args,**kwargs):
                if name=='api-key.json':key_opens.append(name)
                return original(name,*args,**kwargs)
            with patch.object(credentials.os,'open',side_effect=opened):
                for deadline in (True,float('nan'),time.monotonic()-1,time.monotonic()+46):
                    with self.assertRaises(store.Refused):credentials.CredentialLease(profile,request,deadline=deadline)
                for signal in (cancel,object()):
                    with self.assertRaises(store.Refused):credentials.CredentialLease(profile,request,deadline=time.monotonic()+3,cancel=signal)
            self.assertEqual(key_opens,[])

    def test_envelope_requires_api_kind_version_bounded_safe_bytes_and_strict_fields(self):
        original={'kind':'api-key','version':'v1','value':KEY}
        for key,value in (('kind','subscription-login'),('version','v2'),('value','short'),
                          ('value','invalid\nkey'),('value','quote"key'),('value','x'*513),('value',{})):
            bad={**original,key:value}
            with self.assertRaises(store.Refused):credentials.credential(json.dumps(bad).encode(),'v1')
        for raw in (b'not JSON',b'{"value":"a","value":"b"}',b'{"value":NaN}',b'x'*1025,
                    json.dumps({**original,'refresh_token':KEY}).encode(),json.dumps({'tokens':{'access_token':KEY}}).encode()):
            with self.assertRaises(store.Refused):credentials.credential(raw,'v1')
        self.assertEqual(credentials.credential(json.dumps(original).encode(),'v1'),KEY.encode())

    def test_same_byte_key_name_replacement_and_content_change_refuse(self):
        with key_fixture() as (_,profile,data):
            request=credentials.ValidatedRequest(profile,frame(profile));directory=profile.credential_directory
            with credentials.CredentialLease(profile,request,deadline=time.monotonic()+3) as lease:
                os.rename('api-key.json','old-key',src_dir_fd=directory.fd,dst_dir_fd=directory.fd)
                directory.create_file('api-key.json',data,maximum=1024)
                with self.assertRaises(store.Refused):lease.curl_stdin()
            with credentials.CredentialLease(profile,request,deadline=time.monotonic()+3) as lease:
                fd=os.open('api-key.json',os.O_WRONLY,dir_fd=directory.fd)
                try:os.pwrite(fd,b' ',0)
                finally:os.close(fd)
                with self.assertRaises(store.Refused):lease.check()

    def test_profile_and_credential_parent_changes_refuse_before_handoff(self):
        with key_fixture() as (work,profile,_):
            request=credentials.ValidatedRequest(profile,frame(profile))
            with credentials.CredentialLease(profile,request,deadline=time.monotonic()+3) as lease:
                os.rename('secrets','original-secrets',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                os.mkdir('secrets',0o700,dir_fd=work.fd)
                with self.assertRaises(store.Refused):lease.curl_stdin()
        with key_fixture() as (work,profile,_):
            request=credentials.ValidatedRequest(profile,frame(profile))
            with credentials.CredentialLease(profile,request,deadline=time.monotonic()+3) as lease:
                os.rename('provider.json','old-profile',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                with self.assertRaises(store.Refused):lease.curl_stdin()

    def test_admitted_request_is_readonly_and_replaced_bytes_or_profile_refuse(self):
        with key_fixture() as (work,profile,_):
            request=credentials.ValidatedRequest(profile,frame(profile))
            with self.assertRaises(AttributeError):request.encoded=b'other'
            with provider.QualifiedProviderProfile(profile.relative) as other:
                with self.assertRaises(store.Refused):credentials.CredentialLease(other,request,deadline=time.monotonic()+3)
            request._encoded=request.encoded+b' '
            with self.assertRaises(store.Refused):credentials.CredentialLease(profile,request,deadline=time.monotonic()+3)

    def test_cancelled_expired_and_reflected_credentials_refuse_and_errors_are_redacted(self):
        with key_fixture() as (_,profile,_):
            request=credentials.ValidatedRequest(profile,frame(profile));cancel=threading.Event()
            with credentials.CredentialLease(profile,request,deadline=time.monotonic()+3,cancel=cancel) as lease:
                cancel.set()
                with self.assertRaises(store.Refused):lease.curl_stdin()
            with credentials.CredentialLease(profile,request,deadline=time.monotonic()+3) as lease:
                with patch.object(credentials.time,'monotonic',return_value=lease.deadline+1):
                    with self.assertRaises(store.Refused):lease.curl_stdin()
            reflected=credentials.ValidatedRequest(profile,frame(profile,KEY))
            with self.assertRaises(store.Refused) as error:credentials.CredentialLease(profile,reflected,deadline=time.monotonic()+3)
            self.assertEqual(str(error.exception),'protected credential lease refused');self.assertNotIn(KEY,str(error.exception))

    def test_unsafe_mode_missing_key_and_failed_decode_close_held_descriptors(self):
        with key_fixture() as (_,profile,_):
            request=credentials.ValidatedRequest(profile,frame(profile));directory=profile.credential_directory
            for raw in (None,b'not JSON',b'x'*1025):
                os.unlink('api-key.json',dir_fd=directory.fd)
                if raw is not None:directory.create_file('api-key.json',raw,maximum=2048)
                opened=[];original=credentials.os.open
                def tracked(name,*args,**kwargs):
                    fd=original(name,*args,**kwargs)
                    if name=='api-key.json':opened.append(fd)
                    return fd
                with patch.object(credentials.os,'open',side_effect=tracked):
                    with self.assertRaises(store.Refused) as error:credentials.CredentialLease(profile,request,deadline=time.monotonic()+3)
                self.assertEqual(str(error.exception),'protected credential lease refused')
                for fd in opened:
                    with self.assertRaises(OSError):os.fstat(fd)
                if raw is None:directory.create_file('api-key.json',b'placeholder')
            os.chmod('api-key.json',0o644,dir_fd=directory.fd)
            with self.assertRaises(store.Refused):credentials.CredentialLease(profile,request,deadline=time.monotonic()+3)
