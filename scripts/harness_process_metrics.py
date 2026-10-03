#!/usr/bin/env python3
"""Public Darwin counters for one unreaped, owned direct child.

This is sampled observation, never an OS-enforced ceiling, process-tree charge
or peak-memory assertion. Installed OS libraries are read-only trusted inputs.
"""

import ctypes
from dataclasses import dataclass
import math
from subprocess import Popen as ChildProcess
import sys
import time

from harness_private_store import Refused


class Usage(ctypes.Structure):
    # Public sys/resource.h RUSAGE_INFO_V0; no private flavor or flags.
    _fields_ = [("uuid", ctypes.c_uint8 * 16)] + [
        (name, ctypes.c_uint64) for name in (
            "user_time", "system_time", "pkg_idle_wkups", "interrupt_wkups",
            "pageins", "wired_size", "resident_size", "phys_footprint",
            "proc_start_abstime", "proc_exit_abstime")]


class Timebase(ctypes.Structure):
    _fields_ = [("numer", ctypes.c_uint32), ("denom", ctypes.c_uint32)]


@dataclass(frozen=True)
class Sample:
    start_token: int
    cpu_ticks: int
    cpu_ns: int
    footprint_bytes: int
    resident_bytes: int
    observed_at: float
    query_seconds: float


@dataclass(frozen=True)
class API:
    query: object
    numer: int
    denom: int


def public_api():
    """Load the read-only public ABI before an admitted worker starts."""
    if sys.platform != "darwin":
        raise Refused("public process metric platform unqualified")
    try:
        library = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True)
        query = library.proc_pid_rusage
        query.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_void_p]
        query.restype = ctypes.c_int
        mach = ctypes.CDLL(None)
        timebase = mach.mach_timebase_info
        timebase.argtypes = [ctypes.POINTER(Timebase)]
        timebase.restype = ctypes.c_int
        ratio = Timebase()
        if timebase(ctypes.byref(ratio)) != 0 or not ratio.numer or not ratio.denom:
            raise Refused("public Mach timebase unavailable")
        return API(query, ratio.numer, ratio.denom)
    except (OSError, AttributeError) as error:
        raise Refused("public process metric unavailable") from error


class OwnedMetrics:
    """Bind only a caller-owned Popen before its result is reaped.

    The child stays unreaped throughout sampling, preventing PID reuse. The
    start token and monotone CPU counters additionally refuse a changed identity.
    Only the direct child's own CPU/current footprint are observed.
    """

    def __init__(self, child, *, _api=None):
        if (sys.platform != "darwin" or not isinstance(child, ChildProcess)
                or child.returncode is not None or type(child.pid) is not int or child.pid <= 0):
            raise Refused("owned Darwin child metric required")
        self.child = child
        api = public_api() if _api is None else _api
        if (not isinstance(api, API) or not callable(api.query)
                or any(type(n) is not int or not 0 < n < 2**32 for n in (api.numer, api.denom))):
            raise Refused("qualified public metric binding required")
        self.query, self.numer, self.denom = api.query, api.numer, api.denom
        self.previous = None

    def sample(self):
        if self.child.returncode is not None:
            raise Refused("reaped process metric refused")
        payload = Usage()
        before = time.monotonic()
        if self.query(self.child.pid, 0, ctypes.byref(payload)) != 0:
            raise Refused("public process metric unavailable")
        after = time.monotonic()
        ticks = payload.user_time + payload.system_time
        result = Sample(payload.proc_start_abstime, ticks, ticks * self.numer // self.denom,
                        payload.phys_footprint, payload.resident_size,
                        after, after - before)
        return self._accept(result)

    def _accept(self, result):
        if (not isinstance(result, Sample)
                or any(type(n) is not int or n < 0 for n in (
                    result.start_token, result.cpu_ticks, result.cpu_ns, result.footprint_bytes, result.resident_bytes))
                or result.start_token == 0 or result.cpu_ns != result.cpu_ticks * self.numer // self.denom
                or any(type(n) not in (int, float) or not math.isfinite(n) or n < 0
                       for n in (result.observed_at, result.query_seconds))):
            raise Refused("invalid process metric refused")
        old = self.previous
        if old is not None and (result.start_token != old.start_token
                                or result.cpu_ticks < old.cpu_ticks or result.cpu_ns < old.cpu_ns
                                or result.observed_at < old.observed_at):
            raise Refused("changed process metric refused")
        self.previous = result
        return result
