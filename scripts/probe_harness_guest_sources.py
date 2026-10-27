#!/usr/bin/env python3
"""Actual large private source passes and unchanged base output qualification."""

import json
import sys
import time
import uuid

import harness_guest_sources as sources
import harness_monitored_worker as monitor
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_profile import relative_path
import probe_harness_codex_to_newc as codex
import probe_harness_initramfs_contract as base

CODEX_PREPARED = (401687156,'a31f709b627d494a2415dd58d95c5a2a729fcf99ec829ae4dd46d2a0892c341e')


def consume(source):
    while source.read(sources.CHUNK):pass
    source.verify()
    return source.receipt()


def worker(iso_work,codex_work,relative):
    for path in (iso_work,codex_work,relative):relative_path(path)
    with store.Directory.root() as root,root.walk(iso_work,private=True) as iso, \
         root.walk(codex_work,private=True) as codex_inputs,root.walk(relative,private=True) as work:
        deadline=time.monotonic()+25
        with sources.PreparedSource(codex_inputs,'converted.cpio',CODEX_PREPARED,deadline=deadline,cancel=lambda:False) as source:
            codex_receipt=consume(source)
        files=PreparedFiles(work,maximum_logical_bytes=sources.BASE_RAW[0],maximum_files=1)
        with sources.PreparedSource(iso,'base-initramfs.gz',sources.BASE_COMPRESSED,deadline=deadline,cancel=lambda:False) as source:
            preserved=sources.preserve_base(source,files,'base.cpio',deadline=deadline,cancel=lambda:False)
        with sources.PreparedSource(work,'base.cpio',sources.BASE_RAW,deadline=deadline,cancel=lambda:False) as source:
            raw_receipt=consume(source)
        result={'scope':'fixed-private-composition-inputs','codex':codex_receipt,'base':preserved,'raw_base_readback':raw_receipt,
                'image_qualified':False,'launch_qualified':False}
    print(json.dumps(result,sort_keys=True))


def source_ok(receipt,expected):
    return (receipt['scope']=='held-private-prepared-input'
            and all(type(receipt[k]) is int and receipt[k]==expected[0] for k in ('source_bytes','consumed_bytes'))
            and receipt['source_sha256']==expected[1] and receipt['consumed_sha256']==expected[1]
            and receipt['initial_pin_verified'] is True and receipt['consumed_pin_verified'] is True
            and sources.gzip.integer(receipt['maximum_read_bytes'],1,sources.CHUNK)
            and type(receipt['prepared_file_ceiling_bytes']) is int and receipt['prepared_file_ceiling_bytes']==sources.MAX_FILE
            and receipt['image_qualified'] is False and receipt['launch_qualified'] is False)


def qualifies(result):
    try:
        value=result['sources'];preserved=value['base'];framing=preserved['gzip'];storage=preserved['storage']
        if (result['scope']!='native-private-prepared-composition-sources' or not monitor.supported_host_profile(result["host_profile"])
                or result['codex_producer_qualified'] is not True or result['parent_raw_reverified'] is not True
                or result['stderr_empty'] is not True or not base.child_ok(result['child'])
                or not sources.gzip.integer(result['child']['footprint_max_observed_bytes'],1,128*1024*1024-1)
                or any(type(result[k]) is not int or result[k]!=0 for k in ('vm_children','provider_calls','public_commands_consumed'))
                or any(result[k] is not False for k in ('image_qualified','launch_qualified'))
                or value['scope']!='fixed-private-composition-inputs'
                or not source_ok(value['codex'],CODEX_PREPARED)
                or not source_ok(preserved['source'],sources.BASE_COMPRESSED)
                or not source_ok(value['raw_base_readback'],sources.BASE_RAW)
                or not source_ok(result['parent_raw_source'],sources.BASE_RAW)
                or any(value[k] is not False for k in ('image_qualified','launch_qualified'))
                or preserved['scope']!='unchanged-fixed-base-private-output' or preserved['base_reencoded'] is not False
                or type(preserved['decoded_bytes']) is not int or preserved['decoded_bytes']!=sources.BASE_RAW[0]
                or preserved['decoded_sha256']!=sources.BASE_RAW[1]
                or any(preserved[k] is not False for k in ('artifact_qualified','image_qualified','launch_qualified'))):return False
        if (framing['scope']!='bounded-gzip-exact-extent' or framing['complete'] is not True or framing['refused'] is not False
                or any(type(framing[k]) is not int or framing[k]!=sources.BASE_COMPRESSED[0]
                       for k in ('compressed_bytes','compressed_read_bytes','compressed_consumed_bytes'))
                or type(framing['expanded_bytes']) is not int or framing['expanded_bytes']!=sources.BASE_RAW[0]
                or type(framing['maximum_expanded_bytes']) is not int or framing['maximum_expanded_bytes']!=sources.MAX_BASE_EXPANDED
                or type(framing['maximum_members']) is not int or framing['maximum_members']!=1
                or len(framing['members'])!=1 or framing['members'][0]['compressed_sha256']!=sources.BASE_COMPRESSED[1]
                or framing['members'][0]['expanded_sha256']!=sources.BASE_RAW[1]
                or framing['launch_qualified'] is not False):return False
        files=storage['files'];item=files[0]
        return (storage['scope']=='serial-trusted-prepared-file-output' and len(files)==1
                and type(storage['reserved_logical_bytes']) is int and storage['reserved_logical_bytes']==sources.BASE_RAW[0]
                and type(storage['maximum_logical_bytes']) is int and storage['maximum_logical_bytes']==sources.BASE_RAW[0]
                and type(storage['maximum_files']) is int and storage['maximum_files']==1
                and storage['physical_volume_limit'] is None and storage['filesystem_metadata_bytes'] is None
                and storage['launch_qualified'] is False and item['name']=='base.cpio' and item['state']=='complete'
                and all(type(item[k]) is int and item[k]==sources.BASE_RAW[0]
                        for k in ('maximum_logical_bytes','logical_bytes','known_written_bytes')))
    except (KeyError,TypeError,ValueError,IndexError,OverflowError):return False


def probe(iso_work,codex_work):
    if not monitor.supported_host():raise store.Refused('qualified native monitored host required')
    for path in (iso_work,codex_work):relative_path(path)
    relative='target/harness-gateway-probes/guest-sources/'+uuid.uuid4().hex
    result={'scope':'native-private-prepared-composition-sources',"host_profile": monitor.host_profile(),'work':relative,
            'iso_work':iso_work,'codex_work':codex_work,'vm_children':0,'provider_calls':0,'public_commands_consumed':0,
            'parent_raw_reverified':False,'image_qualified':False,'launch_qualified':False}
    with store.Directory.root() as root,root.walk(codex_work,private=True) as prior:
        producer=json.loads(prior.read_file('receipt.json',maximum=65536))
        if not codex.qualifies(producer) or producer['work']!=codex_work:
            raise store.Refused('current qualified private Codex prefix producer required')
        result['codex_producer_qualified']=True
        with root.walk(relative,create=True,private=True) as work:
            stdout,stderr,child=monitor.monitored_command(
                [sys.executable,'-B',str(store.ROOT/'scripts/probe_harness_guest_sources.py'),'--worker',iso_work,codex_work,relative],
                work,monitor.Limits(10,128*1024*1024,time.monotonic()+30),strength='monitored',accounting_scope='trusted-direct-process')
            work.create_file('stdout',stdout,maximum=16384);work.create_file('stderr',stderr,maximum=16384)
            try:value=json.loads(stdout) if child['outcome']=='completed' and not stderr else None
            except (ValueError,UnicodeError,RecursionError):value=None
            result.update(sources=value,child=child,stderr_empty=not stderr)
            work.create_file('producer-receipt.json',json.dumps(result,indent=2).encode(),maximum=65536)
            if value is not None:
                try:
                    with sources.PreparedSource(work,'base.cpio',sources.BASE_RAW,deadline=time.monotonic()+10,cancel=lambda:False) as source:
                        result['parent_raw_source']=consume(source)
                    result['parent_raw_reverified']=True
                except (store.Refused,OSError) as error:result['readback_refused']=type(error).__name__
            result['sources_qualified']=qualifies(result)
            work.create_file('receipt.json',json.dumps(result,indent=2).encode(),maximum=65536)
    return result


if __name__=='__main__':
    if len(sys.argv)==5 and sys.argv[1]=='--worker':worker(*sys.argv[2:])
    elif len(sys.argv)==3:
        result=probe(*sys.argv[1:]);print(json.dumps(result,indent=2))
        raise SystemExit(0 if result['sources_qualified'] else 1)
    else:raise store.Refused('private ISO members and qualified prefixed Codex directories required')
