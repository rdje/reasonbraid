"""Dedicated original mailbox VM preparation; no child or execution permission."""
from contextlib import ExitStack
import fcntl
import os
import stat

import harness_guest_vm as vm
from harness_mailbox_images import MailboxBootSources
from harness_mailbox_input import MailboxInput, FIRMWARE_NAME, validate_mailbox
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_dependencies import Executable
from harness_runtime_profile import metadata_stamp


class MailboxVmPreparation:
    """Own input/disk/channel/runtime handles; borrow actual boot sources/work.

    Starts no process or runtime query. The caller retains all borrowed and owned
    scopes through any actual consumer cleanup. No Node/root/spending authority,
    VM result or permission follows from this file preparation or returned argv.
    """
    __slots__ = ('_boot', '_work', '_stack', '_closed', '_input', '_fifos',
                 '_disk_fd', '_disk_read_fd', '_disk_stamp', '_qemu')

    def __init__(self, boot, work, data):
        if hasattr(self, '_stack'):
            raise TypeError('mailbox VM preparation cannot be reinitialized')
        for name, value in (('_boot', boot), ('_work', work), ('_stack', ExitStack()),
                            ('_closed', False), ('_input', None), ('_fifos', ()),
                            ('_disk_fd', -1), ('_disk_read_fd', -1),
                            ('_disk_stamp', None), ('_qemu', None)):
            object.__setattr__(self, name, value)
        try:
            if type(boot) is not MailboxBootSources or type(work) is not store.Directory or not work.private:
                raise store.Refused('original mailbox boot sources and private work required')
            validate_mailbox(data)
            self._check_work()
            boot.check_preparation()
            original = self._stack.enter_context(MailboxInput(
                work, data, deadline=boot.deadline, cancel=boot.is_set))
            object.__setattr__(self, '_input', original)
            fifos = []
            for name in ('inference.in', 'inference.out'):
                original.check_preparation()
                os.mkfifo(name, 0o600, dir_fd=work.fd)
                fd = os.open(name, os.O_RDWR | os.O_NONBLOCK | os.O_NOFOLLOW | os.O_CLOEXEC, dir_fd=work.fd)
                self._stack.callback(os.close, fd)
                metadata = os.fstat(fd)
                fifos.append((name, fd, (metadata.st_dev, metadata.st_ino)))
            object.__setattr__(self, '_fifos', tuple(fifos))
            original.check_preparation()
            files = PreparedFiles(work, maximum_logical_bytes=vm.composite.DISK_BYTES, maximum_files=1)
            with files.file('vm-disk.raw', maximum=vm.composite.DISK_BYTES) as output:
                output.truncate_sparse(vm.composite.DISK_BYTES)
                original.check_preparation()
            disk = os.open('vm-disk.raw', os.O_RDWR | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC, dir_fd=work.fd)
            self._stack.callback(os.close, disk)
            object.__setattr__(self, '_disk_fd', disk)
            vm.verify_fd(work, disk, (vm.composite.DISK_BYTES, vm.DISK_SHA256),
                         deadline=boot.deadline, cancel=boot.is_set)
            object.__setattr__(self, '_disk_stamp', metadata_stamp(os.fstat(disk)))
            read = os.open('vm-disk.raw', os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC, dir_fd=work.fd)
            self._stack.callback(os.close, read)
            object.__setattr__(self, '_disk_read_fd', read)
            object.__setattr__(self, '_qemu', self._stack.enter_context(Executable('qemu-system-aarch64')))
            self.check_preparation()
        except BaseException:
            self.close()
            raise

    @property
    def boot_sources(self): return self._boot
    @property
    def work(self): return self._work
    @property
    def input(self): return self._input
    @property
    def deadline(self): return self._boot.deadline

    def _check_work(self):
        self._work.check()
        artifact, work = self._boot.artifact_directory.relative, self._work.relative
        if artifact == work or artifact.startswith(work+'/') or work.startswith(artifact+'/'):
            raise store.Refused('separate mailbox boot artifacts and private work required')
        with store.Directory.root() as root:
            if not self._work.still_named_by(root):
                raise store.Refused('original mailbox VM work directory name changed')

    def check(self):
        """Original preparation metadata, usable after cut for inspection only."""
        if self._closed or self._input is None or self._qemu is None or len(self._fifos) != 2:
            raise store.Refused('closed or incomplete mailbox VM preparation')
        self._check_work()
        self._boot.check()
        self._input.check()
        self._qemu.check()
        flags = [(self._input._held.fd, os.O_RDONLY), (self._qemu.fd, os.O_RDONLY),
                 (self._disk_fd, os.O_RDWR), (self._disk_read_fd, os.O_RDONLY)]
        for name, fd, identity in self._fifos:
            held, named = os.fstat(fd), os.stat(name, dir_fd=self._work.fd, follow_symlinks=False)
            if any((row.st_dev, row.st_ino) != identity or not stat.S_ISFIFO(row.st_mode)
                   or row.st_uid != os.geteuid() or row.st_nlink != 1
                   or stat.S_IMODE(row.st_mode) != 0o600 for row in (held, named)):
                raise store.Refused('original private mailbox FIFO changed')
            store.no_extended_acl(fd)
            flags.append((fd, os.O_RDWR))
        for fd, mode in flags:
            if (fd < 0 or os.get_inheritable(fd)
                    or fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE != mode):
                raise store.Refused('original mailbox preparation descriptor flags changed')
        named = os.stat('vm-disk.raw', dir_fd=self._work.fd, follow_symlinks=False)
        if not stat.S_ISREG(named.st_mode) or metadata_stamp(named) != self._disk_stamp:
            raise store.Refused('original prepared mailbox disk name changed')
        for fd in (self._disk_fd, self._disk_read_fd):
            held = store.validate(fd, self._work.device, directory=False, private=True)
            if metadata_stamp(held) != self._disk_stamp or held.st_size != vm.composite.DISK_BYTES:
                raise store.Refused('original prepared mailbox disk changed')

    def check_preparation(self):
        if self._closed:
            raise store.Refused('closed mailbox VM preparation')
        self._boot.check_preparation()
        self.check()
        self._input.check_preparation()
        self._boot.check_preparation()

    def arguments(self, port, *, start_paused=False):
        """Fixed argv DATA bound to actual held inputs; never a launch permit."""
        if type(port) is not int or not 1 <= port <= 65535 or type(start_paused) is not bool:
            raise store.Refused('bounded fixed mailbox VM arguments required')
        self.check_preparation()
        result = vm._fixed_arguments(self._qemu.path, self._boot.artifact_directory.relative,
                                     self._work.relative, self.pass_fds, port)
        path = str(self._input.checked_path()).replace(',', ',,')
        result.extend(['-fw_cfg', 'name='+FIRMWARE_NAME+',file='+path])
        if start_paused:
            result.append('-S')
        self.check_preparation()
        return result

    @property
    def pass_fds(self):
        """Borrowed FD numbers only; caller must retain the actual owners."""
        self.check()
        return self._boot._sources['drivers.squashfs'].fd, self._disk_fd, self._disk_read_fd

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

    def __exit__(self, *_): self.close()
    def __setattr__(self, *_): raise AttributeError('mailbox VM preparation is read-only')
    def __delattr__(self, *_): raise AttributeError('mailbox VM preparation is read-only')
    def __copy__(self): raise TypeError('mailbox VM preparation cannot be copied')
    def __deepcopy__(self, _): raise TypeError('mailbox VM preparation cannot be copied')
    def __reduce_ex__(self, _): raise TypeError('mailbox VM preparation cannot be serialized')
    def __init_subclass__(cls, **_): raise TypeError('mailbox VM preparation cannot be extended')
    def __repr__(self): return '<MailboxVmPreparation original files; no VM/launch permit>'
