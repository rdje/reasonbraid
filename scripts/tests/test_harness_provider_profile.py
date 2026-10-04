import copy
import json
import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_provider_profile as provider
import harness_private_store as store
from test_harness_monitored_worker import fixture


def settings(work):
    return {'version':1,'profile':provider.PROFILE_ID,'endpoint':'https://provider.example.invalid/v1/responses',
            'model':'operator-model','credential':{'path':work.relative+'/secrets/api-key.json','version':'key-v1'},
            'attempts':work.relative+'/attempts','tls':{'minimum':'1.3','trust':'system'}}


def profile_file(work):
    for name in ('secrets','attempts'):os.mkdir(name,0o700,dir_fd=work.fd)
    value=settings(work);work.create_file('provider.json',json.dumps(value).encode())
    return work.relative+'/provider.json',value


class ProviderProfileControls(unittest.TestCase):
    def test_exact_intent_snapshot_never_reads_missing_credential_or_starts_transport(self):
        with fixture() as work:
            relative,value=profile_file(work)
            with provider.QualifiedProviderProfile(relative) as profile:
                receipt=profile.receipt();self.assertEqual(profile.settings.endpoint,value['endpoint'])
                self.assertEqual(profile.settings.credential_path,value['credential']['path'])
                self.assertEqual(receipt['credential_version'],'key-v1')
                self.assertEqual(receipt['credential_reads'],0);self.assertEqual(receipt['provider_calls'],0)
                self.assertFalse(receipt['transport_qualified']);self.assertFalse(receipt['production_profile_qualified'])
                self.assertFalse(receipt['launch_qualified'])
                self.assertFalse((store.ROOT/value['credential']['path']).exists())
                fd=profile.fd
            with self.assertRaises(OSError):os.fstat(fd)
            with self.assertRaises(store.Refused):profile.check()

    def test_canonical_https_dns_exact_route_and_port_only(self):
        for value in ('https://api.example.com/v1/responses','https://api.example.com:443/v1/responses'):
            self.assertEqual(provider.endpoint(value),value)
        for value in ('http://api.example.com/v1/responses','HTTPS://api.example.com/v1/responses',
                      'https://API.example.com/v1/responses','https://127.0.0.1/v1/responses',
                      'https://[::1]/v1/responses','https://localhost/v1/responses',
                      'https://127.1/v1/responses','https://0x7f.1/v1/responses','https://0x7f.0x1/v1/responses',
                      'https://user:password@api.example.com/v1/responses','https://api.example.com:444/v1/responses',
                      'https://api.example.com:0443/v1/responses','https://api.example.com/v1/responses?',
                      'https://api.example.com/v1/responses#','https://api.example.com/v1/responses?q=1',
                      'https://api.example.com/v1/files','https://api.example.com./v1/responses',
                      'https://-bad.example.com/v1/responses','https://api.exámple.com/v1/responses',
                      ' https://api.example.com/v1/responses','https://api.example.com/v1/responses\n'):
            with self.assertRaises(store.Refused,msg=value):provider.endpoint(value)

    def test_strict_profile_fields_versions_tls_and_model(self):
        with fixture() as work:
            value=settings(work)
            for key,bad in (('version',True),('profile','future'),('model',[]),('model',''),
                            ('model','bad model'),('tls',{'minimum':'1.2','trust':'system'}),
                            ('tls',{'minimum':'1.3','trust':'insecure'}),('credential',{'path':'key','version':'v'}),
                            ('credential',{'path':value['credential']['path'],'version':'v','value':'secret'})):
                altered=copy.deepcopy(value);altered[key]=bad
                with self.assertRaises(store.Refused,msg=key):provider.strict_settings(json.dumps(altered).encode())
            altered={**value,'authorization':'Bearer secret'}
            with self.assertRaises(store.Refused):provider.strict_settings(json.dumps(altered).encode())
            for raw in (b'',b'not JSON',b'{"version":1,"version":1}',b'{"version":NaN}',b'x'*4097):
                with self.assertRaises(store.Refused):provider.strict_settings(raw)

    def test_relative_reference_and_disjoint_attempt_paths(self):
        with fixture() as work:
            original=settings(work)
            for name in ('/off-volume/key','../escape/key','target//key','target/./key',original['attempts']+'/key'):
                value=copy.deepcopy(original);value['credential']['path']=name
                with self.assertRaises(store.Refused):provider.strict_settings(json.dumps(value).encode())
            relative,value=profile_file(work);value['attempts']=work.relative
            os.unlink('provider.json',dir_fd=work.fd);work.create_file('provider.json',json.dumps(value).encode())
            with self.assertRaises(store.Refused):provider.QualifiedProviderProfile(relative)

    def test_private_profile_mode_symlink_hardlink_and_missing_directory_refuse(self):
        with fixture() as work:
            relative,value=profile_file(work)
            os.chmod('provider.json',0o644,dir_fd=work.fd)
            with self.assertRaises(store.Refused):provider.QualifiedProviderProfile(relative)
            os.chmod('provider.json',0o600,dir_fd=work.fd)
            os.symlink('provider.json','alias',dir_fd=work.fd)
            with self.assertRaises(OSError):provider.QualifiedProviderProfile(work.relative+'/alias')
            os.link('provider.json','linked',src_dir_fd=work.fd,dst_dir_fd=work.fd)
            with self.assertRaises(store.Refused):provider.QualifiedProviderProfile(relative)
            os.unlink('linked',dir_fd=work.fd)
            os.rmdir('secrets',dir_fd=work.fd)
            with self.assertRaises(FileNotFoundError):provider.QualifiedProviderProfile(relative)

    def test_same_bytes_replaced_name_and_changed_content_refuse(self):
        with fixture() as work:
            relative,value=profile_file(work)
            with provider.QualifiedProviderProfile(relative) as profile:
                os.rename('provider.json','old-profile',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                work.create_file('provider.json',json.dumps(value).encode())
                with self.assertRaises(store.Refused):profile.check()
            with provider.QualifiedProviderProfile(relative) as profile:
                fd=os.open('provider.json',os.O_WRONLY,dir_fd=work.fd)
                try:os.pwrite(fd,b' ',0)
                finally:os.close(fd)
                with self.assertRaises(store.Refused):profile.receipt()

    def test_replaced_credential_parent_refuses_without_reading_either_key(self):
        with fixture() as work:
            relative,value=profile_file(work)
            with provider.QualifiedProviderProfile(relative) as profile:
                os.rename('secrets','original-secrets',src_dir_fd=work.fd,dst_dir_fd=work.fd)
                os.mkdir('secrets',0o700,dir_fd=work.fd)
                with self.assertRaises(store.Refused):profile.check()
                self.assertFalse((store.ROOT/value['credential']['path']).exists())

    def test_profile_failure_closes_all_held_descriptors(self):
        with fixture() as work:
            relative,value=profile_file(work);opened=[];original=provider.os.open
            def tracked(*args,**kwargs):
                fd=original(*args,**kwargs);opened.append(fd);return fd
            with patch.object(provider.os,'open',side_effect=tracked):
                os.chmod('attempts',0o755,dir_fd=work.fd)
                with self.assertRaises(store.Refused):provider.QualifiedProviderProfile(relative)
            for fd in set(opened):
                with self.assertRaises(OSError):os.fstat(fd)
