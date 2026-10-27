"""Private prepared inputs and unchanged fixed base bytes for guest composition.

Prepared files have a distinct 1GiB input ceiling; publisher admission is intact.
Serial trusted caller owns lifetimes and an outer monitored worker. Every byte is
provisional until full consumed pin verification. No host extraction or launch.
"""

import hashlib
import os
import time

import harness_gzip_stream as gzip
from harness_prepared_storage import PreparedFiles, MAX_FILE
import harness_private_store as store
from harness_runtime_profile import metadata_stamp
from harness_tar_to_newc import guard

CHUNK = 65536
BASE_COMPRESSED = (10161578, '5b9de8ff7b4f3055f6cf940e1ff869790415cf81b7ea1e399ee60448bc1a2c4d')
BASE_RAW = (28517208, 'b368ae53584c36a8f7a069c5a669d2699290c04652c76d85f02ac7cf32fce097')
MAX_BASE_EXPANDED = 32 * 1024 * 1024


def pin(value):
    return (type(value) is tuple and len(value) == 2 and gzip.integer(value[0], 1, MAX_FILE)
            and type(value[1]) is str and len(value[1]) == 64
            and all(c in '0123456789abcdef' for c in value[1]))


class PreparedSource:
    """Pinned private FD; full initial verification then one consumed pass.

    Reopen for another pass rather than silently resetting partial state. The
    source path is never followed after open; consumers use the held descriptor.
    Initial and consumed hashes use finite reads, with guarded private metadata
    and cursor checks. A refused pass stays refused until the descriptor closes.
    """

    def __init__(self, directory, name, expected, *, deadline, cancel):
        if (not isinstance(directory, store.Directory) or not directory.private or not pin(expected)
                or type(deadline) not in (int,float) or not 0 < deadline-time.monotonic() <= 60
                or not callable(cancel)):
            raise store.Refused('bounded private prepared source required')
        store.component(name); guard(deadline,cancel);directory.check()
        self.directory, self.name = directory,name
        self.size, self.digest = expected
        self.deadline,self.cancel,self.fd = deadline,cancel,-1
        self.count,self.max_read,self.failed,self.verified = 0,0,False,False
        self.hasher=hashlib.sha256()
        try:
            self.fd=os.open(name,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK|os.O_CLOEXEC,dir_fd=directory.fd)
            metadata=store.validate(self.fd,directory.device,directory=False,private=True)
            if metadata.st_size != self.size: raise store.Refused('prepared input size differs from pin')
            self.stamp=metadata_stamp(metadata)
            while self.count < self.size:
                self.read(min(CHUNK,self.size-self.count))
            self.verify()
            os.lseek(self.fd,0,os.SEEK_SET)
            self.initial_pin_verified=True
            self.count,self.verified,self.hasher=0,False,hashlib.sha256()
        except BaseException:
            self.close()
            raise

    def check(self):
        guard(self.deadline,self.cancel)
        if self.fd < 0 or self.failed: raise store.Refused('closed or refused prepared source')
        self.directory.check()
        metadata=store.validate(self.fd,self.directory.device,directory=False,private=True)
        if metadata_stamp(metadata) != self.stamp or os.lseek(self.fd,0,os.SEEK_CUR) != self.count:
            raise store.Refused('prepared input metadata or cursor changed')

    def read(self,size):
        try:
            if not gzip.integer(size,0,CHUNK): raise store.Refused('bounded prepared input read required')
            self.check()
            if self.verified: raise store.Refused('prepared source pass already verified')
            if not size or self.count == self.size: return b''
            requested=min(size,self.size-self.count)
            data=os.read(self.fd,requested)
            if not data or len(data)>requested: raise store.Refused('prepared input truncated or overreturned')
            self.count+=len(data);self.hasher.update(data);self.max_read=max(self.max_read,requested)
            self.check()
            return data
        except BaseException:
            self.failed=True
            raise

    def verify(self):
        try:
            self.check()
            if self.count != self.size or self.hasher.hexdigest() != self.digest:
                raise store.Refused('complete consumed prepared pin required')
            if os.read(self.fd,1): raise store.Refused('prepared input grew beyond pin')
            self.check();self.verified=True
        except BaseException:
            self.failed=True
            raise

    def receipt(self):
        return {'scope':'held-private-prepared-input','source_bytes':self.size,'source_sha256':self.digest,
                'initial_pin_verified':self.initial_pin_verified,'consumed_bytes':self.count,
                'consumed_sha256':self.hasher.hexdigest(),'consumed_pin_verified':self.verified and not self.failed,
                'maximum_read_bytes':self.max_read,'prepared_file_ceiling_bytes':MAX_FILE,
                'image_qualified':False,'launch_qualified':False}

    def close(self):
        fd,self.fd=self.fd,-1
        if fd >= 0:
            os.close(fd)

    def __enter__(self):return self

    def __exit__(self,*args):self.close()


def preserve_base(source,files,name,*,deadline,cancel):
    if (not isinstance(source,PreparedSource) or (source.size,source.digest)!=BASE_COMPRESSED
            or source.count or source.verified or not isinstance(files,PreparedFiles)):
        raise store.Refused('fixed fresh private base input and reservation required')
    guard(deadline,cancel);source.check();store.component(name)
    decoder=gzip.Reader(source,compressed_bytes=source.size,maximum_expanded_bytes=MAX_BASE_EXPANDED,
                        maximum_members=1,deadline=deadline,cancel=cancel)
    count,digest=0,hashlib.sha256()
    with files.file(name,maximum=BASE_RAW[0]) as output:
        while True:
            data=decoder.read(CHUNK)
            if not data:break
            guard(deadline,cancel);count+=len(data);digest.update(data);output.write(data)
        if decoder.receipt()['complete'] is not True or count!=BASE_RAW[0] or digest.hexdigest()!=BASE_RAW[1]:
            raise store.Refused('unchanged qualified decoded base required')
        source.verify();guard(deadline,cancel)
    return {'scope':'unchanged-fixed-base-private-output','decoded_bytes':count,'decoded_sha256':digest.hexdigest(),
            'source':source.receipt(),'gzip':decoder.receipt(),'storage':files.receipt(),
            'base_reencoded':False,'artifact_qualified':False,'image_qualified':False,'launch_qualified':False}
