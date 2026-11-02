"""Fixed trusted diagnostic VM policy over the shared owned-child engine.

Preparation policy remains unchanged. This is synthetic regression, not a node
launcher, hostile-descendant confinement, credential runner or hard OS limiter.
"""

from contextlib import ExitStack
import hashlib
import json
import os
import stat
import time

import harness_guest_composite as composite
import harness_guest_sources as sources
from harness_guest_task_input import TaskInput, FIRMWARE_NAME
import harness_monitored_worker as monitor
from harness_prepared_storage import PreparedFiles
import harness_private_store as store
from harness_runtime_dependencies import Executable, PublicCommandCleanupPending, QEMU_VERSION, admitted
from harness_runtime_profile import metadata_stamp
from harness_tar_to_newc import guard
import probe_harness_guest_composite as artifacts

CPU_SECONDS = 30
FOOTPRINT_BYTES = 3 * 1024 * 1024 * 1024
WALL_SECONDS = 45
LOG_BYTES = 65536
# Exact R1005-R1010 native-qualified synthetic action image; no claimed label
# or source-review record can substitute for the full held-FD verification.
ACTION_INITRAMFS_PIN = (165604828, 'c83566d487ad6b2843751bba30bfcd3f4a4004df52f1bd2a9e04c7ec88b72950')
# R1020 measured fixed task-input program, reused without rebuild/relabel.
# This exact image/data binding is separate from original Node permission.
TASK_INITRAMFS_PIN = (165605093, 'bfc61672767fd7b31f1956180ac010a7c3130b5a0cc51207112137ead53bbc59')
DISK_SHA256 = '49bc20df15e412a64472421e13fe86ff1c5165e18b2afccf160d4dc19fe68a14'


def verify_fd(directory, fd, expected, *, deadline, cancel):
    """Full held-FD pread pin; consumer cursor is explicitly not our authority."""
    if (not isinstance(directory, store.Directory) or not directory.private
            or type(fd) is not int or fd < 3 or not sources.pin(expected)):
        raise store.Refused('typed private held VM descriptor and bounded pin required')
    guard(deadline, cancel); directory.check()
    before = store.validate(fd, directory.device, directory=False, private=True)
    if before.st_size != expected[0]: raise store.Refused('held VM input extent differs')
    digest, count = hashlib.sha256(), 0
    while count < before.st_size:
        guard(deadline, cancel); directory.check()
        data = os.pread(fd, min(sources.CHUNK, before.st_size-count), count)
        if not data: raise store.Refused('held VM input readback truncated')
        digest.update(data); count += len(data)
        after = store.validate(fd, directory.device, directory=False, private=True)
        if metadata_stamp(after) != metadata_stamp(before): raise store.Refused('held VM input changed')
    if os.pread(fd, 1, count) or digest.hexdigest() != expected[1]: raise store.Refused('held VM input pin differs')
    return {'bytes': count, 'sha256': digest.hexdigest(), 'full_held_fd_pin_verified': True}


class Images:
    """Three immutable held input FDs and one fresh writable private disk FD.

    Artifact source disk stays unchanged. Actual VM disk is reserved separately.
    Three driver/disk descriptors can be inherited: disk needs both access modes.
    Kernel/initrd use private bound regular names; Darwin /dev/fd aliases a shared
    cursor and does not supply independent opens for a filename-based loader.
    Source directories stay host-only; stdio remains the ordinary bounded pipes.
    """

    def __init__(self, artifact_work, work, *, deadline, cancel, require_serial_actions=False,
                 require_task_input=False):
        self.stack, self.closed = ExitStack(), False
        self.work, self.artifact_work = work, artifact_work
        self.disk_fd = self.disk_read_fd = -1
        try:
            if (not isinstance(artifact_work, store.Directory) or not artifact_work.private
                    or not isinstance(work, store.Directory) or not work.private
                    or artifact_work.relative == work.relative
                    or work.relative.startswith(artifact_work.relative + '/')):
                raise store.Refused('private artifact and diagnostic working directories required')
            if (type(require_serial_actions) is not bool or type(require_task_input) is not bool
                    or require_serial_actions and require_task_input):
                raise store.Refused('exclusive fixed action/task image selection required')
            self.task_input_required = require_task_input
            guard(deadline, cancel); work.check(); artifact_work.check()
            receipt_bytes = artifact_work.read_file('current-qualification.json', maximum=65536)
            receipt = json.loads(receipt_bytes)
            if not artifacts.qualifies(receipt) or receipt['work'] != artifact_work.relative:
                raise store.Refused('current qualified complete artifact receipt required')
            self.artifact_receipt = receipt
            self.artifact_sha256 = hashlib.sha256(receipt_bytes).hexdigest()
            encoded = receipt['encoding']['gzip']
            self.pins = {'kernel': composite.PINS['kernel'], 'drivers.squashfs': composite.PINS['drivers'],
                         'initramfs.gz': (encoded['encoded_bytes_known_written'], encoded['encoded_sha256_complete_chunks'])}
            if require_serial_actions and self.pins['initramfs.gz'] != ACTION_INITRAMFS_PIN:
                raise store.Refused('exact qualified serial-actions image required')
            if require_task_input and self.pins['initramfs.gz'] != TASK_INITRAMFS_PIN:
                raise store.Refused('exact fixed task-input image required')
            # PreparedSource fully hashes these original FDs before any disk or VM.
            # In action mode the digest is the reviewed constant, not a label.
            self.held = {name: self.stack.enter_context(sources.PreparedSource(artifact_work, name, expected,
                                 deadline=deadline, cancel=cancel)) for name, expected in self.pins.items()}
            files = PreparedFiles(work, maximum_logical_bytes=composite.DISK_BYTES, maximum_files=1)
            with files.file('vm-disk.raw', maximum=composite.DISK_BYTES) as output:
                output.truncate_sparse(composite.DISK_BYTES)
                guard(deadline, cancel)
            self.disk_reservation = files.receipt()
            self.disk_fd = os.open('vm-disk.raw', os.O_RDWR | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC, dir_fd=work.fd)
            verify_fd(work, self.disk_fd, (composite.DISK_BYTES, DISK_SHA256), deadline=deadline, cancel=cancel)
            self.disk_stamp = metadata_stamp(os.fstat(self.disk_fd))
            # Public fdsets select a descriptor by the requested access mode.
            # Bind both descriptors to the same just-created private disk inode.
            self.disk_read_fd = os.open('vm-disk.raw', os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC, dir_fd=work.fd)
            if metadata_stamp(store.validate(self.disk_read_fd, work.device, directory=False, private=True)) != self.disk_stamp:
                raise store.Refused('both disk access modes must bind the same inode')
            self.check()
        except BaseException:
            self.close()
            raise

    @property
    def pass_fds(self):
        return self.held['drivers.squashfs'].fd, self.disk_fd, self.disk_read_fd

    def _check_sources(self):
        if self.closed: raise store.Refused('closed diagnostic VM inputs')
        self.work.check(); self.artifact_work.check()
        with store.Directory.root() as root:
            if not self.artifact_work.still_named_by(root):
                raise store.Refused('private VM artifact directory name changed')
        for name, source in self.held.items():
            metadata = store.validate(source.fd, self.artifact_work.device, directory=False, private=True)
            named = os.stat(name, dir_fd=self.artifact_work.fd, follow_symlinks=False)
            if metadata_stamp(metadata) != source.stamp or metadata_stamp(named) != source.stamp or not stat.S_ISREG(named.st_mode):
                raise store.Refused('immutable VM input or bound regular pathname changed')

    def check(self, *, consumed=False):
        self._check_sources()
        metadata = store.validate(self.disk_fd, self.work.device, directory=False, private=True)
        if metadata.st_size != composite.DISK_BYTES or (not consumed and metadata_stamp(metadata) != self.disk_stamp):
            raise store.Refused('bounded private VM disk changed before launch or resized')
        if metadata_stamp(store.validate(self.disk_read_fd, self.work.device, directory=False, private=True)) != metadata_stamp(metadata):
            raise store.Refused('private VM disk descriptor identities differ')

    def check_live(self):
        """Original immutable inputs and bounded disk identity during writes.

        Live disk timestamps can differ between fstat calls. Both held handles
        must still name the same private regular file at the fixed size; this
        makes no claim about guest-written contents or spending permission.
        Initial and post-run check() retain their stronger snapshot predicates.
        """
        self._check_sources()
        held = store.validate(self.disk_fd, self.work.device, directory=False, private=True)
        read = store.validate(self.disk_read_fd, self.work.device, directory=False, private=True)
        if ((held.st_dev, held.st_ino) != (read.st_dev, read.st_ino)
                or held.st_size != composite.DISK_BYTES or read.st_size != composite.DISK_BYTES):
            raise store.Refused('original live private VM disk identity or bound changed')

    def reverify(self, *, deadline, cancel):
        self.check(consumed=True)
        outputs = {name: verify_fd(self.artifact_work, source.fd, self.pins[name], deadline=deadline, cancel=cancel)
                   for name, source in self.held.items()}
        metadata = store.validate(self.disk_fd, self.work.device, directory=False, private=True)
        return {'immutable_input_readbacks': outputs, 'child_input_read_bytes': None,
                'disk_logical_bytes': metadata.st_size, 'disk_allocated_file_blocks_bytes': metadata.st_blocks*512,
                'disk_child_written_bytes': None, 'disk_reservation': self.disk_reservation,
                'source_artifact_disk_modified': False, 'image_qualified': False, 'launch_qualified': False}

    def close(self):
        if self.closed:
            return
        self.closed = True
        descriptors = (self.disk_fd, self.disk_read_fd)
        self.disk_fd = self.disk_read_fd = -1
        errors = []
        for fd in descriptors:
            try:
                if fd >= 0:
                    os.close(fd)
            except BaseException as failure:
                errors.append(failure)
        try:
            self.stack.close()
        except BaseException as failure:
            errors.append(failure)
        if len(errors) == 1:
            raise errors[0]
        if errors:
            raise BaseExceptionGroup('VM input cleanup failures', errors)

    def __enter__(self): return self
    def __exit__(self, kind, error, traceback):
        try:
            # The original child may still use these image/work scopes. Consume
            # cleanup here, before an outer ExitStack can close any descriptor.
            # This never retries execution or turns uncertainty into success.
            if isinstance(error, monitor.CleanupPending):
                PublicCommandCleanupPending(error.child, self.work).finish_before_unwind()
                raise store.Refused('diagnostic VM execution had uncertain cleanup') from None
            if isinstance(error, PublicCommandCleanupPending):
                error.finish_before_unwind()
                raise store.Refused('diagnostic VM runtime query had uncertain cleanup') from None
        finally:
            self.close()


def check_channel(work):
    work.check()
    for name in ('inference.in', 'inference.out'):
        fd = os.open(name, os.O_RDWR | os.O_NONBLOCK | os.O_NOFOLLOW | os.O_CLOEXEC, dir_fd=work.fd)
        try:
            metadata = os.fstat(fd)
            if (not stat.S_ISFIFO(metadata.st_mode) or metadata.st_dev != work.device
                    or metadata.st_uid != os.geteuid() or metadata.st_nlink != 1
                    or stat.S_IMODE(metadata.st_mode) != 0o600):
                raise store.Refused('owned private same-volume named-channel FIFO required')
            store.no_extended_acl(fd)
        finally:
            os.close(fd)


def arguments(qemu, images, work, port, *, start_paused=False, task_input=None):
    if (type(qemu) is not Executable or type(images) is not Images or not isinstance(work, store.Directory)
            or work is not images.work or type(port) is not int or not 1 <= port <= 65535
            or type(start_paused) is not bool):
        raise store.Refused('fixed diagnostic executable/inputs/host control port required')
    qemu.check(); images.check(); check_channel(work)
    if (images.task_input_required != (task_input is not None)
            or task_input is not None and (type(task_input) is not TaskInput or task_input.work is not work
                or images.pins['initramfs.gz'] != TASK_INITRAMFS_PIN)):
        raise store.Refused('original task input and exact selected image required')
    result = _fixed_arguments(qemu.path, images.artifact_work.relative, work.relative, images.pass_fds, port)
    if task_input is not None:
        path = str(task_input.checked_path()).replace(',', ',,')
        result.extend(['-fw_cfg', 'name='+FIRMWARE_NAME+',file='+path])
    if start_paused: result.append('-S')
    return result


def _fixed_arguments(qemu_path, artifact_relative, work_relative, pass_fds, port):
    """Pure fixed argv DATA; original typed callers must validate their custody.

    This helper opens nothing and grants no runtime/source/Node permission.
    Generic/task and dedicated mailbox preparation retain their own guards.
    """
    drivers, disk, disk_read = pass_fds
    boot = store.ROOT / artifact_relative
    pipe = store.ROOT / work_relative / 'inference'
    return [str(qemu_path), '-machine', 'virt', '-accel', 'hvf', '-cpu', 'host', '-m', '2048', '-smp', '1',
            '-nodefaults', '-no-user-config', '-nic', 'none', '-display', 'none', '-monitor', 'none',
            '-semihosting-config', 'enable=off', '-no-reboot', '-run-with', 'exit-with-parent=on', '-serial', 'stdio',
            '-kernel', str(boot / 'kernel'), '-initrd', str(boot / 'initramfs.gz'), '-append',
            'console=ttyAMA0 quiet loglevel=3 panic=-1 rb_root_hex=' + str(store.ROOT).encode().hex() + ' rb_host_port=' + str(port),
            '-add-fd', f'fd={disk},set=1', '-add-fd', f'fd={disk_read},set=1',
            '-drive', 'if=none,id=state,format=raw,file=/dev/fdset/1',
            '-device', 'virtio-blk-pci,drive=state', '-add-fd', f'fd={drivers},set=2',
            '-drive', 'if=none,id=drivers,format=raw,readonly=on,file=/dev/fdset/2',
            '-device', 'virtio-blk-pci,drive=drivers', '-device', 'virtio-serial-pci',
            '-chardev', 'pipe,id=inference,path=' + str(pipe).replace(',', ',,'),
            '-device', 'virtserialport,chardev=inference,name=reasonbraid.inference']


def admission(arguments, limits, strength, accounting_scope, cancel):
    if strength != 'monitored' or accounting_scope != 'trusted-direct-process':
        raise store.Refused('diagnostic VM supports only monitored direct-process guards')
    if (type(limits) is not monitor.Limits or limits.cpu_seconds != CPU_SECONDS
            or type(limits.cpu_seconds) not in (int, float) or type(limits.footprint_bytes) is not int
            or limits.footprint_bytes != FOOTPRINT_BYTES or type(limits.output_bytes) is not int
            or limits.output_bytes != LOG_BYTES or limits.interval != 0.02
            or not monitor.finite(limits.deadline, 0, float('inf'))
            or not 0 < limits.deadline-time.monotonic() <= WALL_SECONDS
            or type(arguments) is not list or not 1 <= len(arguments) <= 64
            or any(type(arg) is not str or not arg or '\0' in arg or len(arg) > 2048 for arg in arguments)
            or sum(len(arg) for arg in arguments) > 16384):
        raise store.Refused('fixed finite diagnostic VM guards required')
    if cancel is not None and (not callable(getattr(cancel, 'is_set', None)) or cancel.is_set()):
        raise store.Refused('valid uncancelled diagnostic VM signal required')
    if not monitor.supported_host(): raise store.Refused('diagnostic VM metric host unqualified')
    monitor.owned.available()


def run(qemu, images, work, port, *, cancel=None, start_paused=False, deadline=None, task_input=None):
    if deadline is not None:
        admitted(deadline, cancel)
    if task_input is not None:
        if (type(task_input) is not TaskInput or cancel is not task_input
                or deadline is None or deadline > task_input.deadline):
            raise store.Refused('original task input cut required')
        args = arguments(qemu, images, work, port, start_paused=start_paused, task_input=task_input)
    else:
        args = arguments(qemu, images, work, port, start_paused=start_paused)
    # Query the public installed version from local private cwd/HOME/TMP. No
    # implementation inspection; master docs do not qualify this installed tool.
    query_deadline = time.monotonic()+5
    if deadline is not None:
        query_deadline = min(query_deadline, deadline)
    version = qemu.query(['-no-user-config', '--version'], work, deadline=query_deadline, cancel=cancel)
    if version.split(b'\n', 1)[0] != b'QEMU emulator version ' + QEMU_VERSION.encode():
        raise store.Refused('fixed qualified QEMU version required')
    images.check(); qemu.check(); check_channel(work)
    if task_input is not None:
        task_input.check_preparation()
    work_deadline = time.monotonic()+WALL_SECONDS
    if deadline is not None:
        admitted(deadline, cancel)
        work_deadline = min(work_deadline, deadline)
    stdout, stderr, child = monitor._run(args, work,
        monitor.Limits(CPU_SECONDS, FOOTPRINT_BYTES, work_deadline, output_bytes=LOG_BYTES),
        strength='monitored', accounting_scope='trusted-direct-process', cancel=cancel,
        _admission=admission, _pass_fds=images.pass_fds)
    work.create_file('vm.stdout', stdout, maximum=LOG_BYTES); work.create_file('vm.stderr', stderr, maximum=LOG_BYTES)
    result = {'scope': 'fixed-trusted-diagnostic-vm', 'profile': composite.program.PROFILE_ID,
              'artifact_qualification_sha256': images.artifact_sha256,
              'immutable_input_pins': {name: list(expected) for name, expected in images.pins.items()},
              'qemu_version': QEMU_VERSION, 'accelerator': 'hvf', 'guest_memory_bytes': 2*1024*1024*1024,
              'start_paused': start_paused,
              'guest_cpu_count': 1, 'inherited_file_descriptors': 3, 'inherited_directory_descriptors': 0,
              'boot_input_transport': 'private-bound-regular-files',
              'guest_nic_configured': False, 'host_share_configured': False,
              'monitor_configured': False, 'guest_agent_configured': False, 'semihosting_configured': False,
              'console_limit_bytes': LOG_BYTES, 'child': child, 'stdout_bytes': len(stdout), 'stderr_bytes': len(stderr),
              'wall_guard_seconds': WALL_SECONDS, 'original_deadline_applied': deadline is not None,
              'input_reverified': False, 'image_qualified': False, 'launch_qualified': False}
    if task_input is not None:
        result['task_input'] = {'transport':'qemu-fw-cfg-file','name':FIRMWARE_NAME,
            'bytes':len(task_input.data),'sha256':hashlib.sha256(task_input.data).hexdigest(),
            'original_file_reverified':False,'node_authority':False}
    # Save lifecycle before readback; an independent source refusal cannot strand
    # knowledge of a consumed VM. Unknown cleanup propagates the actual handle.
    work.create_file('vm-producer-receipt.json', json.dumps(result, indent=2).encode(), maximum=65536)
    try:
        result['inputs'] = images.reverify(deadline=time.monotonic()+15, cancel=lambda: False)
        if task_input is not None:
            task_input.check()
            result['task_input']['original_file_reverified'] = True
        qemu.check(); result['input_reverified'] = True
    except (store.Refused, OSError) as error: result['readback_refused'] = type(error).__name__
    work.create_file('vm-receipt.json', json.dumps(result, indent=2).encode(), maximum=65536)
    return stdout, stderr, result
