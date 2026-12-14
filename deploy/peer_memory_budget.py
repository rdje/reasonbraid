"""Sample native footprint in a peer runner's own unreaped process group."""

import ctypes
import errno
import os

from harness_process_metrics import Usage, public_api


MAX_GROUP_MEMBERS = 1024
MAX_MARGIN_BYTES = 64 * 1024**2


def in_group(pid, group):
    try:
        return os.getpgid(pid) == group
    except ProcessLookupError:
        return False


class PeerMemoryBudget:
    def __init__(self, group, peak_bytes):
        self.group = group
        self.limit = peak_bytes - min(peak_bytes // 10, MAX_MARGIN_BYTES)
        self.read_usage = public_api().query
        self.list_members = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True).proc_listpgrppids
        self.list_members.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_int]
        self.list_members.restype = ctypes.c_int
        self.members = (ctypes.c_int * (MAX_GROUP_MEMBERS + 1))()

    def exceeded(self):
        ctypes.set_errno(0)
        count = self.list_members(self.group, self.members, ctypes.sizeof(self.members))
        if ctypes.get_errno() or not 1 <= count <= MAX_GROUP_MEMBERS:
            raise ValueError("The peer process group could not be enumerated completely.")
        members = self.members[:count]
        if self.group not in members or len(set(members)) != count or any(pid <= 1 for pid in members):
            raise ValueError("The peer process group membership could not be confirmed.")
        total = 0
        usage = Usage()
        for pid in members:
            if not in_group(pid, self.group):
                continue
            if self.read_usage(pid, 0, ctypes.byref(usage)) != 0:
                if ctypes.get_errno() == errno.ESRCH:
                    continue  # The descendant can exit between the two native calls.
                raise ValueError("The peer process footprint could not be read.")
            if in_group(pid, self.group):
                total += usage.phys_footprint
        return total >= self.limit
