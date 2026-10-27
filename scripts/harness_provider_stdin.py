"""Checked anonymous credential stdin for trusted host children; no dispatch API.

The caller keeps the lease and pipe until owned child cleanup is consumed.
This is a data handoff, not spend authority or memory-zeroization evidence.
"""

import fcntl
import os
import stat

from harness_provider_credentials import CredentialLease, guard
import harness_private_store as store

MAX_STDIN_BYTES = 1024


class CredentialStdin:
    def __init__(self, lease):
        self.fd = -1
        self.closed = False
        self.count = 0
        writer = -1
        try:
            if type(lease) is not CredentialLease:
                raise store.Refused('held credential lease required')
            self.lease = lease
            data = lease.curl_stdin()
            if not 0 < len(data) <= MAX_STDIN_BYTES:
                raise store.Refused('bounded credential stdin required')
            self.fd, writer = os.pipe()
            # Darwin PIPE_BUF is512, while a maximum-key header is longer.
            # A sole nonblocking writer can refuse a short/full pipe without
            # waiting for a child that has not been created. No atomicity claim.
            flags = fcntl.fcntl(writer, fcntl.F_GETFL)
            fcntl.fcntl(writer, fcntl.F_SETFL, flags | os.O_NONBLOCK)
            while self.count < len(data):
                guard(lease.deadline, lease.cancel)
                written = os.write(writer, data[self.count:])
                if written <= 0:
                    raise store.Refused('credential pipe write refused')
                self.count += written
            closing, writer = writer, -1
            os.close(closing)
            metadata = os.fstat(self.fd)
            self.identity = (metadata.st_dev, metadata.st_ino)
            self.check()
        except (store.Refused, OSError):
            self.close()
            raise store.Refused('protected credential stdin refused') from None
        except BaseException:
            self.close()
            raise
        finally:
            if writer >= 0:
                os.close(writer)

    def check(self):
        try:
            if self.closed:
                raise store.Refused('closed credential stdin')
            self.lease.check()
            metadata = os.fstat(self.fd)
            if (not stat.S_ISFIFO(metadata.st_mode)
                    or (metadata.st_dev, metadata.st_ino) != self.identity
                    or fcntl.fcntl(self.fd, fcntl.F_GETFL) & os.O_ACCMODE != os.O_RDONLY
                    or not fcntl.fcntl(self.fd, fcntl.F_GETFD) & fcntl.FD_CLOEXEC):
                raise store.Refused('held credential pipe changed')
        except (store.Refused, OSError):
            raise store.Refused('protected credential stdin refused') from None

    def receipt(self):
        return {'scope':'protected-anonymous-credential-stdin',
                'state':'closed' if self.closed else 'held', 'input_bytes':self.count,
                'credential_file_created':False, 'credential_emitted':False,
                'memory_zeroization':False, 'authorization_qualified':False,
                'transport_qualified':False, 'launch_qualified':False}

    def close(self):
        self.closed = True
        fd, self.fd = self.fd, -1
        if fd >= 0:
            os.close(fd)

    def __repr__(self):
        return '<CredentialStdin closed redacted>' if self.closed else '<CredentialStdin held redacted>'

    def __enter__(self): return self
    def __exit__(self, *args): self.close()
