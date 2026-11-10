"""Private mailbox boot/work/file composition; no command or runtime start."""
import hashlib
import json
import os
import uuid

from harness_mailbox_images import MailboxBootSources
from harness_mailbox_vm import MailboxVmPreparation
from harness_provider_fixture import HeldBytes
import harness_private_store as store
from harness_runtime_profile import relative_path


def _fresh_work(state):
    for _ in range(8):
        state.guard()
        state.runtime.check()
        name = 'mailbox-' + uuid.uuid4().hex
        relative_path(state.runtime.attempts.relative + '/' + name)
        try:
            os.mkdir(name, 0o700, dir_fd=state.runtime.attempts.fd)
        except FileExistsError:
            continue  # Never adopt, repair, chmod or delete a collided object.
        return state.runtime.attempts.walk(name, private=True)
    raise store.Refused('fresh exclusive private mailbox work unavailable')


def _prepare_work(state):
    from harness_mailbox_sources import _ProfileSources
    if type(state) is not _ProfileSources:
        raise store.Refused('original retained mailbox source state required')
    startup = state.startup()
    if startup is None or startup._sources is not state:
        raise store.Refused('original retained mailbox source state required')
    state.guard()
    attempts, artifact = state.runtime.attempts.relative, state.offer.artifacts
    if (attempts == artifact or attempts.startswith(artifact + '/')
            or artifact.startswith(attempts + '/')):
        raise store.Refused('separate immutable mailbox artifacts and work parent required')
    state.artifacts = state.stack.enter_context(state.runtime.root.walk(artifact, private=True))
    state.boot = state.stack.enter_context(MailboxBootSources(
        state.artifacts, deadline=state.deadline, cancel=state.signal.is_set))
    state.guard()
    state.check_profiles()
    state.work = state.stack.enter_context(_fresh_work(state))
    state.guard()
    marker = json.dumps({'version': 1, 'kind': 'private_mailbox_preparation',
                         'scope_id': state.offer.scope_id, 'work': state.work.relative,
                         'input_sha256': hashlib.sha256(startup.input).hexdigest()},
                        sort_keys=True, separators=(',', ':')).encode('ascii')
    state.work.create_file('owner.json', marker, maximum=8192)
    state.marker = state.stack.enter_context(HeldBytes(state.work, 'owner.json', marker, maximum=8192))
    state.guard()
    # Deliberately outside the outer ExitStack: if an actual consumer refuses
    # close, its borrowed boot/work/profile scopes must remain open.
    state.vm = MailboxVmPreparation(state.boot, state.work, startup.input)
    state.guard()


def _check_work(state):
    if (not state.work_prepared or state.vm is None or state.marker is None
            or state.boot is None or state.artifacts is None or state.work is None):
        raise store.Refused('complete original mailbox work required')
    state.marker.check()
    state.boot.check()
    state.vm.check()
    if (state.vm.boot_sources is not state.boot or state.vm.work is not state.work
            or state.vm.deadline != state.deadline
            or state.vm.input.data != state.startup().input):
        raise store.Refused('original mailbox input/boot/work binding changed')
