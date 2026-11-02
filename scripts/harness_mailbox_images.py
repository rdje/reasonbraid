"""Original protected mailbox boot-file custody; no runtime/Node permission."""
from contextlib import ExitStack
import errno
import fcntl
import json
import os
import stat
import sys
import time
from types import MappingProxyType

import harness_guest_composite as composite
import harness_guest_program as program
from harness_guest_sources import PreparedSource
from harness_inference_broker import strict_json
import harness_private_store as store
from harness_provider_fixture import HeldBytes
from harness_runtime_profile import _preparation_guard, metadata_stamp, relative_path
import probe_harness_guest_composite as artifacts

# R1190 bounded firmware-v2 mailbox archive/readbacks, independently rederived full file.
# This pin is distinct from the task image; neither pin grants runtime use.
MAILBOX_INITRAMFS_PIN = (
    165605681, 'ad9cf07492dc92804298bfc24c1fa8d69c36a1b803f5b4e847438eb1f3b68396')
BOOT_PINS = MappingProxyType({
    'kernel': composite.PINS['kernel'],
    'initramfs.gz': MAILBOX_INITRAMFS_PIN,
    'drivers.squashfs': composite.PINS['drivers'],
})
QUALIFICATION_NAME = 'current-qualification.json'
MAX_QUALIFICATION_BYTES = 65536


class MailboxBootSources:
    """Own four original read-only FDs, borrowing the exact private directory.

    The caller retains this owner and its directory through any actual consumer
    cleanup. Construction starts no child, disk, VM or provider and opens no
    runtime/provider profile or key. Actual Node/source admission stays separate.
    """
    __slots__ = ('_artifact', '_deadline', '_cancel', '_stack', '_closed',
                 '_qualification', '_sources', '_pins')

    def __init__(self, artifact_directory, *, deadline, cancel):
        if hasattr(self, '_stack'):
            raise TypeError('mailbox boot sources cannot be reinitialized')
        for name, value in (('_artifact', artifact_directory), ('_deadline', deadline),
                            ('_cancel', cancel), ('_stack', ExitStack()), ('_closed', False),
                            ('_qualification', None), ('_sources', MappingProxyType({})),
                            ('_pins', BOOT_PINS)):
            object.__setattr__(self, name, value)
        try:
            if (type(artifact_directory) is not store.Directory or not artifact_directory.private
                    or deadline is None or not callable(cancel)):
                raise store.Refused('original private mailbox boot preparation required')
            self._guard()
            # PreparedSource's original bounded verification phase accepts at
            # most sixty seconds. Refuse before opening, never derive a new cut.
            if deadline-time.monotonic() > 60:
                raise store.Refused('bounded original mailbox boot cut required')
            data = artifact_directory.read_file(QUALIFICATION_NAME, maximum=MAX_QUALIFICATION_BYTES)
            qualification = self._stack.enter_context(HeldBytes(
                artifact_directory, QUALIFICATION_NAME, data, maximum=MAX_QUALIFICATION_BYTES))
            object.__setattr__(self, '_qualification', qualification)
            try:
                receipt = strict_json(data)
            except (ValueError, UnicodeError, RecursionError):
                raise store.Refused('complete mailbox archive data required') from None
            if (type(receipt) is not dict or not artifacts.qualifies(receipt)
                    or receipt.get('program_variant') != program.MAILBOX_INPUT_DIAGNOSTIC
                    or receipt.get('work') != artifact_directory.relative):
                raise store.Refused('exact complete mailbox archive data required')
            encoded = receipt['encoding']['gzip']
            if (encoded['encoded_bytes_known_written'], encoded['encoded_sha256_complete_chunks']) != self._pins['initramfs.gz']:
                raise store.Refused('fixed measured mailbox archive pin required')
            sources = {}
            for name, pin in self._pins.items():
                self._guard()
                sources[name] = self._stack.enter_context(PreparedSource(
                    artifact_directory, name, pin, deadline=deadline, cancel=cancel))
            object.__setattr__(self, '_sources', MappingProxyType(sources))
            self.check_preparation()
        except BaseException:
            self.close()
            raise

    @property
    def artifact_directory(self):
        return self._artifact

    @property
    def deadline(self):
        return self._deadline

    @property
    def pins(self):
        return self._pins

    def _guard(self):
        if self._closed:
            raise store.Refused('closed mailbox boot sources')
        _preparation_guard(self._deadline, self._cancel)
        if self._closed:
            raise store.Refused('mailbox boot sources closed during cancellation check')

    def is_set(self):
        """Original cancellation observation only, never a new-use permit."""
        if self._closed:
            return True
        return bool(self._cancel()) or self._closed

    def check(self):
        """Original metadata/names/receipt inspection, including after expiry.

        Image pins were fully checked when these FDs opened. This observes held
        identity, not physical consumer reads, current authority or new work.
        Cursor position is irrelevant; no read pass or first cut is reset.
        """
        if self._closed or self._qualification is None or len(self._sources) != len(self._pins):
            raise store.Refused('closed or incomplete mailbox boot sources')
        with store.Directory.root() as root:
            if not self._artifact.still_named_by(root):
                raise store.Refused('mailbox artifact directory name changed')
        self._qualification.check()
        descriptors = [self._qualification.fd, *(source.fd for source in self._sources.values())]
        for fd in descriptors:
            if (fd < 0 or os.get_inheritable(fd)
                    or fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE != os.O_RDONLY):
                raise store.Refused('original read-only noninherited mailbox descriptor required')
        for name, source in self._sources.items():
            if source.failed:
                raise store.Refused('original private mailbox boot descriptor required')
            held = store.validate(source.fd, self._artifact.device, directory=False, private=True)
            named = os.stat(name, dir_fd=self._artifact.fd, follow_symlinks=False)
            if (metadata_stamp(held) != source.stamp or metadata_stamp(named) != source.stamp
                    or held.st_size != self._pins[name][0] or not stat.S_ISREG(named.st_mode)):
                raise store.Refused('original held/named mailbox boot source changed')

    def check_preparation(self):
        self._guard()
        self.check()
        self._guard()

    def receipt(self):
        """Read-only DATA; no continuing source or runtime attestation."""
        self.check()
        return {'scope': 'original-protected-mailbox-boot-source-data',
                'program_variant': program.MAILBOX_INPUT_DIAGNOSTIC,
                'boot_pins': dict(self._pins), 'held_boot_files': len(self._sources),
                'held_qualification_file': True, 'vm_starts': 0, 'provider_calls': 0,
                'image_qualified': False, 'launch_qualified': False}

    def close(self):
        if self._closed:
            return
        object.__setattr__(self, '_closed', True)
        self._stack.close()

    def __enter__(self):
        try:
            self.check_preparation()
            return self
        except BaseException:
            self.close()
            raise

    def __exit__(self, *_):
        self.close()

    def __setattr__(self, *_): raise AttributeError('mailbox boot sources are read-only')
    def __delattr__(self, *_): raise AttributeError('mailbox boot sources are read-only')
    def __copy__(self): raise TypeError('mailbox boot sources cannot be copied')
    def __deepcopy__(self, _): raise TypeError('mailbox boot sources cannot be copied')
    def __reduce_ex__(self, _): raise TypeError('mailbox boot sources cannot be serialized')
    def __init_subclass__(cls, **_): raise TypeError('mailbox boot sources cannot be extended')
    def __repr__(self): return '<MailboxBootSources original protected read-only files>'


def probe(relative):
    """Read-only actual preparation and consumed FD cleanup; no child/runtime."""
    relative_path(relative)
    with store.Directory.root() as root, root.walk(relative, private=True) as directory:
        with MailboxBootSources(directory, deadline=time.monotonic()+30, cancel=lambda: False) as owner:
            result = owner.receipt()
            descriptors = [owner._qualification.fd, *(source.fd for source in owner._sources.values())]
        for fd in descriptors:
            try:
                os.fstat(fd)
            except OSError as error:
                if error.errno != errno.EBADF:
                    raise
            else:
                raise store.Refused('mailbox boot descriptor cleanup incomplete')
    return {**result, 'owned_descriptors_closed': len(descriptors)}


if __name__ == '__main__':
    if len(sys.argv) != 2:
        raise SystemExit('one repository-relative mailbox artifact directory required')
    try:
        print(json.dumps(probe(sys.argv[1]), sort_keys=True))
    except (store.Refused, OSError):
        raise SystemExit('protected mailbox boot sources refused') from None
