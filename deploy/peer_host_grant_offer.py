"""Provision one private managed broker for an exact issued host grant."""

import fcntl
import hashlib
import hmac
import json
import os
from pathlib import Path
import secrets
import select
import stat
import subprocess
import sys
from uuid import UUID

from harness_private_store import Directory, ROOT
from mailbox_worktree import local_path, require_ignored_paths
from run_peer_host_grant import ENDPOINT_PREFIX, managed_socket


SEED = "peer-launch-seed"
PENDING_SEED = "peer-launch-seed.pending"


def endpoint_grants(directory):
    for name in os.listdir(directory.fd):
        if not name.startswith(ENDPOINT_PREFIX):
            continue
        candidate = name.removeprefix(ENDPOINT_PREFIX)
        try:
            grant = str(UUID(candidate))
        except ValueError:
            continue
        if grant == candidate:
            yield grant


def offer_seed(directory, require_writer, *, create):
    require_writer()
    try:
        seed = directory.read_file(SEED, maximum=32)
    except FileNotFoundError:
        if not create or next(endpoint_grants(directory), None) is not None:
            raise ValueError("The existing managed offer seed is missing.") from None
        try:
            directory.read_file(PENDING_SEED, maximum=32)
        except FileNotFoundError:
            pass
        else:
            os.unlink(PENDING_SEED, dir_fd=directory.fd)
        seed = secrets.token_bytes(32)
        directory.create_file(PENDING_SEED, seed, maximum=32)
        require_writer()
        os.replace(PENDING_SEED, SEED, src_dir_fd=directory.fd, dst_dir_fd=directory.fd)
        os.fsync(directory.fd)
    if len(seed) != 32:
        raise ValueError("The managed broker seed has an invalid size.")
    return seed


def private_socket(directory, name):
    try:
        metadata = os.stat(name, dir_fd=directory.fd, follow_symlinks=False)
    except FileNotFoundError:
        return False
    if (not stat.S_ISSOCK(metadata.st_mode) or metadata.st_uid != os.geteuid()
            or metadata.st_dev != directory.device or metadata.st_mode & 0o077):
        raise ValueError("The managed launch endpoint is not a private owned socket.")
    return True


class PeerLaunchOffers:
    def __init__(self, directory, require_writer):
        self.directory = directory
        self.require_writer = require_writer
        self.children = {}
        self.pending_retirement = set()

    def reap(self):
        for grant_id, child in list(self.children.items()):
            if child.poll() is not None:
                child.stdout.close()
                del self.children[grant_id]

    def restore_retirement(self, released):
        self.require_writer()
        self.pending_retirement.update(grant for grant in endpoint_grants(self.directory) if released(grant))

    def retire_ready(self):
        for grant in tuple(self.pending_retirement):
            self.retire(grant)

    def prepare(self, request, store, *, create):
        self.require_writer()
        grant_id, role = request["grant_id"], request["role"]
        relative = managed_socket(self.directory.relative, grant_id)
        path = local_path(relative)
        with Directory.root() as root:
            require_ignored_paths((ROOT, root), path, path.parent.parent / SEED, path.parent.parent / PENDING_SEED)
            if not create and not self.contains(grant_id):
                return None  # The existing notice predates automatic offers.
            seed = offer_seed(self.directory, self.require_writer, create=create)
            try:
                endpoint = self.directory.walk(path.parent.name, private=True, create=create)
            except FileNotFoundError:
                return None
            with endpoint:
                key = hmac.new(seed, f"reasonbraid-peer-offer-v1/{grant_id}/{role}/{store}".encode("ascii"),
                               hashlib.sha256).hexdigest()
                # The peer may have started on a delivered notice whose
                # receipt did not reach the dispatcher. Replay its offer
                # without trying to open a second broker.
                if request["started_at"] is None:
                    try:
                        fcntl.flock(endpoint.fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    except BlockingIOError:
                        if not private_socket(endpoint, path.name):
                            raise ValueError("The managed broker has not opened its endpoint yet.") from None
                    else:
                        fcntl.flock(endpoint.fd, fcntl.LOCK_UN)
                        self.start(request, relative, key, store)
        self.require_writer()
        return {"socket": relative, "key": key}

    def contains(self, grant_id):
        path = Path(managed_socket(self.directory.relative, grant_id))
        try:
            with self.directory.walk(path.parent.name, private=True):
                return True
        except FileNotFoundError:
            return False

    def start(self, request, relative, key, store):
        grant_id = request["grant_id"]
        self.reap()
        if grant_id in self.children:
            raise ValueError("The managed broker has not confirmed readiness yet.")
        command = [sys.executable, "-B", str(Path(__file__).with_name("run_peer_host_grant.py")),
                   "serve-managed", "--state-dir", self.directory.relative, "--if-store", store,
                   grant_id, request["role"]]
        self.require_writer()
        child = subprocess.Popen(command, cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                 stderr=subprocess.DEVNULL, start_new_session=True)
        self.children[grant_id] = child
        with child.stdin as pipe:
            pipe.write(key.encode("ascii") + b"\n")
        if not select.select([child.stdout], [], [], 4)[0]:
            raise ValueError("The managed broker did not confirm readiness in time.")
        line = child.stdout.readline(1024)
        if not line or json.loads(line) != {"state": "ready", "grant_id": grant_id, "socket": relative}:
            raise ValueError("The managed broker did not confirm the exact grant endpoint.")

    def retire(self, grant_id):
        self.require_writer()
        self.pending_retirement.add(grant_id)
        path = Path(managed_socket(self.directory.relative, grant_id))
        try:
            endpoint = self.directory.walk(path.parent.name, private=True)
        except FileNotFoundError:
            self.pending_retirement.discard(grant_id)
            return
        with endpoint:
            try:
                fcntl.flock(endpoint.fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                return
            self.require_writer()
            named = os.stat(path.parent.name, dir_fd=self.directory.fd, follow_symlinks=False)
            if not os.path.samestat(endpoint.check(), named):
                raise ValueError("The released grant's endpoint directory changed.")
            if private_socket(endpoint, path.name):
                os.unlink(path.name, dir_fd=endpoint.fd)
            os.rmdir(path.parent.name, dir_fd=self.directory.fd)
            self.pending_retirement.discard(grant_id)
