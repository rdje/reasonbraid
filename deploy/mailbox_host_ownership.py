"""Persist one host recovery owner for each verified mailbox binding."""

from contextlib import contextmanager
from dataclasses import dataclass
import fcntl
from hashlib import sha256
import json
import os
from pathlib import Path
import plistlib
import re
import subprocess
import sys
from uuid import UUID, uuid4

from harness_private_store import Directory, ROOT, validate
from mailbox_worktree import local_path, require_ignored_paths, require_named_worktree, worktree_directory


KEY = re.compile(r"[0-9a-f]{64}")
OWNER_FIELDS = {"scope", "worktree", "state_directory"}
TRANSFER_FIELDS = {"destination_worktree", "physical_store", "native_session"}
WAKE_OBSERVATION_MAX_AGE_SECONDS = 45


@dataclass(frozen=True)
class OwnershipStore:
    root: Directory
    directory: Directory
    volume: str | None


def volume_identity(worktree):
    if sys.platform != "darwin":
        return None
    path, root = worktree
    require_named_worktree(path, root)
    device = root.check().st_dev
    mount = path
    while mount.parent != mount and mount.parent.stat().st_dev == device:
        mount = mount.parent
    try:
        result = subprocess.run(["/usr/sbin/diskutil", "info", "-plist", str(mount)], check=True,
                                stdin=subprocess.DEVNULL, capture_output=True, timeout=5)
        info = plistlib.loads(result.stdout)
        if not isinstance(info, dict) or not all(isinstance(info.get(key), str) for key in ("MountPoint", "VolumeUUID")):
            raise ValueError("Missing mounted volume identity.")
        volume = UUID(info["VolumeUUID"])
        reported_mount = Path(info["MountPoint"])
        if not reported_mount.is_absolute() or reported_mount.stat().st_dev != device or not volume.int:
            raise ValueError("Invalid mounted volume identity.")
    except (OSError, ValueError, plistlib.InvalidFileException, subprocess.SubprocessError) as error:
        raise ValueError("The macOS mailbox ownership volume UUID could not be verified.") from error
    require_named_worktree(path, root)
    return str(volume)


def physical_fingerprint(identity):
    return sha256(json.dumps(identity).encode()).hexdigest()


def ownership_fingerprints(volume, *directories):
    legacy = physical_fingerprint([value for directory in directories for value in directory])
    stable = (physical_fingerprint(["volume-uuid-v1", volume, *(inode for _, inode in directories)])
              if volume is not None else legacy)
    return stable, legacy


def worktree_fingerprints(worktree, volume):
    path, root = worktree
    require_named_worktree(path, root)
    metadata = root.check()
    return ownership_fingerprints(volume, (metadata.st_dev, metadata.st_ino))


def store_owners(worktree, state_directory, volume, expected_identity=None):
    """Describe the selected physical store without retaining a host path."""
    workspace, root = worktree
    path = local_path(state_directory, worktree)
    with worktree_directory(path, worktree, private=True) as state:
        root_stat = root.check()
        state_stat = state.check()
        state_identity = (state_stat.st_dev, state_stat.st_ino)
        if (expected_identity is not None and state_identity != expected_identity) or not state.still_named_by(root):
            raise ValueError("The mailbox state directory changed during ownership inspection.")
        stable, legacy = ownership_fingerprints(volume, (root_stat.st_dev, root_stat.st_ino), state_identity)
        label = {"worktree": workspace.name, "state_directory": path.relative_to(workspace).as_posix()}
        return {**label, "scope": stable}, {**label, "scope": legacy}


def owner_bytes(owner):
    if (not isinstance(owner, dict) or not OWNER_FIELDS <= owner.keys() <= OWNER_FIELDS | {"transfer"}
            or any(not isinstance(owner[key], str) or not owner[key] or "\0" in owner[key] for key in OWNER_FIELDS)
            or not KEY.fullmatch(owner["scope"]) or len(owner["worktree"].encode()) > 255
            or "/" in owner["worktree"] or len(owner["state_directory"].encode()) > 4096):
        raise ValueError("Invalid mailbox host owner.")
    path = Path(owner["state_directory"])
    if path.is_absolute() or ".." in path.parts or path.as_posix() != owner["state_directory"]:
        raise ValueError("Invalid mailbox host owner state directory.")
    if "transfer" in owner:
        handoff = owner["transfer"]
        if (not isinstance(handoff, dict) or set(handoff) != TRANSFER_FIELDS
                or any(not isinstance(value, str) or not KEY.fullmatch(value) for value in handoff.values())):
            raise ValueError("Invalid mailbox host transfer authorization.")
    return (json.dumps(owner, sort_keys=True) + "\n").encode()


@contextmanager
def open_ownership_store(state_dir, *, identify_volume=True, fingerprint=None):
    path = local_path(state_dir)
    with Directory.root() as root:
        require_ignored_paths((ROOT, root), path)
        with root.walk(path.relative_to(ROOT).as_posix(), private=True) as directory:
            volume = volume_identity((ROOT, root)) if identify_volume else None
            store = OwnershipStore(root, directory, volume)
            require_named_ownership(store)
            if fingerprint is not None and ownership_store_fingerprint(store) != fingerprint:
                raise ValueError("The mailbox ownership registry does not match the authorized fingerprint.")
            yield store


def require_named_ownership(store):
    require_named_worktree(ROOT, store.root)
    if not store.directory.still_named_by(store.root):
        raise ValueError("The mailbox ownership directory changed during inspection.")


def ownership_store_fingerprint(store):
    require_named_ownership(store)
    identities = tuple((info.st_dev, info.st_ino) for info in (store.root.check(), store.directory.check()))
    return ownership_fingerprints(store.volume, *identities)[0]


@contextmanager
def ownership_directory(store, binding):
    if not isinstance(binding, str) or not KEY.fullmatch(binding):
        raise ValueError("Invalid verified mailbox binding.")
    path = ROOT / store.directory.relative
    record, lock = f"owner-{binding}.json", f"owner-{binding}.lock"
    require_named_ownership(store)
    require_ignored_paths((ROOT, store.root), path / record, path / lock)
    yield store.directory, record, lock
    require_named_ownership(store)


def read_owner(directory, record):
    try:
        encoded = directory.read_file(record)
    except FileNotFoundError:
        return None
    owner = json.loads(encoded)
    if owner_bytes(owner) != encoded:
        raise ValueError("Invalid mailbox host owner record.")
    return owner


def mailbox_owner(store, binding):
    """Read the current decision without creating a reservation or lock."""
    with ownership_directory(store, binding) as (directory, record, _):
        return read_owner(directory, record)


def named_file_generation(directory, name):
    try:
        metadata = os.stat(name, dir_fd=directory.fd, follow_symlinks=False)
    except FileNotFoundError:
        return None
    return metadata.st_dev, metadata.st_ino, metadata.st_ctime_ns, metadata.st_mtime_ns


def owner_revision(directory, record, owner):
    generation = named_file_generation(directory, record)
    if (generation is None or "transfer" in owner or read_owner(directory, record) != owner
            or named_file_generation(directory, record) != generation):
        raise ValueError("The wake observation has no matching retained mailbox owner revision.")
    return physical_fingerprint(generation)


def wake_observation_name(origin, tenant_id, role_id):
    return f"wake-{physical_fingerprint([origin, tenant_id, role_id])}.json"


def publish_owned_wake(store, owner, observation):
    """Publish a verified observation while the caller holds its binding lock."""
    if observation["owner_scope"] != owner["scope"]:
        raise ValueError("The wake observation does not match the retained mailbox owner scope.")
    with ownership_directory(store, observation["binding"]) as (directory, record, _):
        revision = owner_revision(directory, record, owner)
        name = wake_observation_name(observation["origin"], observation["tenant_id"], observation["role_id"])
        pending = f"wake-{uuid4().hex}.pending"
        path = ROOT / directory.relative
        require_ignored_paths((ROOT, store.root), path / name, path / pending)
        previous = named_file_generation(directory, name)
        if previous is not None:
            directory.read_file(name, maximum=16384)
        data = (json.dumps({"owner_revision": revision, "observation": observation}, sort_keys=True) + "\n").encode()
        directory.create_file(pending, data, maximum=16384)
        try:
            require_named_ownership(store)
            if owner_revision(directory, record, owner) != revision or named_file_generation(directory, name) != previous:
                raise ValueError("The mailbox owner or its wake record changed during publication.")
            os.replace(pending, name, src_dir_fd=directory.fd, dst_dir_fd=directory.fd)
            os.fsync(directory.fd)
        finally:
            try:
                os.unlink(pending, dir_fd=directory.fd)
            except FileNotFoundError:
                pass


def read_published_wake(store, origin, tenant_id, role_id, boot_session, observed_at, *, include_session=False):
    unavailable = {"state": "unavailable"}
    name = wake_observation_name(origin, tenant_id, role_id)
    require_named_ownership(store)
    require_ignored_paths((ROOT, store.root), ROOT / store.directory.relative / name)
    try:
        encoded = store.directory.read_file(name, maximum=16384)
    except FileNotFoundError:
        return {**unavailable, "reason": "not_published"}
    envelope = json.loads(encoded)
    if (not isinstance(envelope, dict) or set(envelope) != {"owner_revision", "observation"}
            or encoded != (json.dumps(envelope, sort_keys=True) + "\n").encode()):
        raise ValueError("Invalid published wake record.")
    observation = envelope["observation"]
    # Match the saved CLI listener binding, which hashes the compact origin/role pair.
    binding = sha256(json.dumps([origin, role_id], separators=(",", ":"), ensure_ascii=False).encode()).hexdigest()
    if (not isinstance(observation, dict) or observation.get("type") != "reasonbraid.mailbox.wake-observation.v1"
            or (observation.get("origin"), observation.get("tenant_id"), observation.get("role_id"),
                observation.get("binding")) != (origin, tenant_id, role_id, binding)
            or type(observation.get("observed_tick")) is not int or observation["observed_tick"] < 0):
        raise ValueError("The published wake record does not match the exact mailbox.")
    if boot_session is None:
        return {**unavailable, "reason": "boot_unavailable"}
    if observation.get("boot_session") != boot_session:
        return {**unavailable, "reason": "boot_changed"}
    if not 0 <= observed_at - observation["observed_tick"] <= WAKE_OBSERVATION_MAX_AGE_SECONDS * 10**9:
        return {**unavailable, "reason": "stale"}
    with ownership_directory(store, binding) as (directory, record, _):
        owner = read_owner(directory, record)
        if owner is None or "transfer" in owner or owner["scope"] != observation.get("owner_scope"):
            return {**unavailable, "reason": "owner_changed"}
        try:
            if owner_revision(directory, record, owner) != envelope["owner_revision"]:
                return {**unavailable, "reason": "owner_changed"}
        except ValueError:
            return {**unavailable, "reason": "owner_changed"}
    if include_session:
        lifecycle = observation.get("session_lifecycle")
        fields = {"attached": {"worker", "supervisor"}, "departed": {"registration"}}
        state = lifecycle.get("state") if isinstance(lifecycle, dict) else None
        if not isinstance(state, str) or state not in fields:
            return {**unavailable, "reason": "session_unverified"}
        digests = {"session_digest"} | fields[state]
        if (set(lifecycle) != digests | {"state"}
                or any(not isinstance(lifecycle[key], str) or not KEY.fullmatch(lifecycle[key]) for key in digests)):
            return {**unavailable, "reason": "session_unverified"}
        return {"state": "observed", "session_lifecycle": lifecycle,
                "owner_revision": envelope["owner_revision"], "boot_session": boot_session}
    return {"state": "observed", "wake": observation.get("wake")}


def claim_mailbox_owner(store, binding, requested):
    """Return the durable owner, keeping an existing decision on conflict."""
    with hold_mailbox_claim(store, binding, requested) as owner:
        return owner


@contextmanager
def hold_mailbox_claim(store, binding, requested, legacy=None):
    """Keep the binding lock held while the admitted operation runs."""
    owner_bytes(requested)
    if "transfer" in requested:
        raise ValueError("A recovery claim cannot authorize an ownership transfer.")
    with locked_owner_record(store, binding) as (current, publish):
        if current is None or (legacy is not None and "transfer" not in current
                               and current["scope"] == legacy["scope"] != requested["scope"]):
            publish(requested)
            current = requested
        yield current


@contextmanager
def locked_owner_record(store, binding):
    """Read and publish the exact registry decision under the binding lock."""
    with ownership_directory(store, binding) as (directory, record, lock):
        descriptor = os.open(lock, os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC,
                             0o600, dir_fd=directory.fd)
        try:
            metadata = validate(descriptor, directory.device, directory=False, private=True)
            fcntl.flock(descriptor, fcntl.LOCK_EX | fcntl.LOCK_NB)

            def require_current_lock():
                current = os.stat(lock, dir_fd=directory.fd, follow_symlinks=False)
                if not os.path.samestat(metadata, current):
                    raise ValueError("The mailbox ownership lock changed during admission.")

            require_current_lock()
            current = read_owner(directory, record)

            def publish(owner):
                encoded = owner_bytes(owner)
                temporary = f"owner-{uuid4().hex}.pending"
                require_ignored_paths((ROOT, store.root), ROOT / directory.relative / temporary)
                directory.create_file(temporary, encoded)
                try:
                    require_named_ownership(store)
                    require_current_lock()
                    if read_owner(directory, record) != current:
                        raise ValueError("The mailbox owner changed during admission.")
                    os.replace(temporary, record, src_dir_fd=directory.fd, dst_dir_fd=directory.fd)
                    os.fsync(directory.fd)
                finally:
                    try:
                        os.unlink(temporary, dir_fd=directory.fd)
                    except FileNotFoundError:
                        pass
            yield current, publish
            require_current_lock()
        finally:
            os.close(descriptor)
