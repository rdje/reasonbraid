"""Sampled guards for trusted fixed preparation workers on the qualified host.

Caller-selected monitored strength is mandatory. Hard caps and whole-tree
accounting are unsupported and refused before child creation. This module is
not a general untrusted-command or credentialed-inference runner.
"""

from dataclasses import dataclass
import math
import os
import platform
import selectors
import subprocess
import sys
import time

import harness_owned_child as owned
import harness_private_store as store
from harness_process_metrics import OwnedMetrics, public_api


class CleanupPending(RuntimeError):
    """The caller must finish this owned handle; no normal result may strand it."""

    def __init__(self, child, receipt):
        super().__init__("monitored worker cleanup remains owned")
        self.child, self.receipt = child, receipt


@dataclass(frozen=True)
class Limits:
    cpu_seconds: float
    footprint_bytes: int
    deadline: float
    interval: float = 0.02
    output_bytes: int = 16384


def supported_host():
    # Counters are calibrated only for this host profile; changed OS needs proof.
    return sys.platform == "darwin" and platform.machine() == "arm64" and platform.mac_ver()[0] == "27.0"


def finite(value, minimum, maximum):
    return type(value) in (int, float) and math.isfinite(value) and minimum <= value <= maximum


def admit(arguments, limits, strength, accounting_scope, cancel):
    if (type(strength) is not str or strength != "monitored"
            or type(accounting_scope) is not str or accounting_scope != "trusted-direct-process"):
        raise store.Refused("hard or whole-tree resource guarantee unavailable")
    if (not isinstance(limits, Limits) or not finite(limits.cpu_seconds, 0.05, 30)
            or type(limits.footprint_bytes) is not int or not 16384 <= limits.footprint_bytes <= 512 * 1024 * 1024
            or not finite(limits.interval, 0.01, 0.05)
            or type(limits.output_bytes) is not int or not 0 < limits.output_bytes <= 16384
            or not finite(limits.deadline, 0, float("inf"))
            or not 0 < limits.deadline - time.monotonic() <= 60):
        raise store.Refused("finite monitored worker limits required")
    if (not isinstance(arguments, list) or not 1 <= len(arguments) <= 32
            or any(not isinstance(arg, str) or not arg or "\0" in arg or len(arg) > 1024
                   for arg in arguments) or sum(len(arg) for arg in arguments) > 8192):
        raise store.Refused("bounded trusted worker arguments required")
    if cancel is not None and not callable(getattr(cancel, "is_set", None)):
        raise store.Refused("monitored cancellation signal required")
    if cancel is not None and cancel.is_set():
        raise store.Refused("monitored worker precancelled")
    if not supported_host():
        raise store.Refused("monitored worker host unqualified")
    owned.available()


def stop_reason(limits, cancel):
    if cancel is not None and cancel.is_set():
        return "cancelled"
    if time.monotonic() >= limits.deadline:
        return "deadline"
    return None


def monitored_command(arguments, work, limits, *, strength, accounting_scope, cancel=None):
    """Return bounded bytes and a truthful receipt, including refusals after launch.

    Only the trusted host chooses arguments/limits. Keep the direct leader
    unreaped until final sampling and all group signals; never use poll here.
    """
    admit(arguments, limits, strength, accounting_scope, cancel)
    api = public_api()  # unavailable metric refuses before creating a child
    work.check()
    with store.Directory.root() as anchor:
        if not work.private or not work.still_named_by(anchor):
            raise store.Refused("private bound worker directory required")
    if stop_reason(limits, cancel):
        raise store.Refused("monitored worker admission expired")
    path = store.ROOT / work.relative
    environment = {"PATH": os.defpath, "LANG": "C", "HOME": str(path), "TMPDIR": str(path)}
    started = time.monotonic()
    try:
        child = subprocess.Popen(arguments, cwd=path, env=environment, stdin=subprocess.DEVNULL,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
    except OSError as error:
        raise store.Refused("monitored worker unavailable") from error
    receipt = {"strength": "monitored", "accounting_scope": "trusted-direct-process",
               "hard_caps": False, "peak_memory_bytes": None, "process_tree_cpu_seconds": None,
               "process_tree_memory_bytes": None, "sample_count": 0, "process_start_token": None, "cpu_observed_seconds": None,
               "footprint_max_observed_bytes": None, "max_sample_gap_seconds": None,
               "max_query_seconds": None, "cpu_guard_seconds": limits.cpu_seconds,
               "footprint_guard_bytes": limits.footprint_bytes, "interval_seconds": limits.interval,
               "cpu_observed_overshoot_seconds": None, "footprint_observed_overshoot_bytes": None,
               "final_cpu_observed": False, "group_signals_confirmed": False,
               "direct_child_reaped": False, "output_retained_bytes": 0, "output_observed_bytes": 0, "output_complete": False,
               "outcome": "observation_unknown",
               "launch_qualified": False}
    output, previous, next_sample = {"stdout": bytearray(), "stderr": bytearray()}, None, started
    try:
        metric = OwnedMetrics(child, _api=api)
        with selectors.DefaultSelector() as selector:
            for name in output:
                pipe = getattr(child, name)
                os.set_blocking(pipe.fileno(), False)
                selector.register(pipe, selectors.EVENT_READ, name)
            while True:
                reason = stop_reason(limits, cancel)
                if reason:
                    receipt["outcome"] = reason
                    break
                exited = owned.exited_unreaped(child)
                now = time.monotonic()
                if now >= next_sample or exited:
                    sample = metric.sample()
                    receipt["sample_count"] += 1
                    receipt["process_start_token"] = sample.start_token
                    receipt["cpu_observed_seconds"] = sample.cpu_ns / 1e9
                    receipt["footprint_max_observed_bytes"] = max(
                        receipt["footprint_max_observed_bytes"] or 0, sample.footprint_bytes)
                    receipt["max_query_seconds"] = max(receipt["max_query_seconds"] or 0, sample.query_seconds)
                    if previous is not None:
                        receipt["max_sample_gap_seconds"] = max(receipt["max_sample_gap_seconds"] or 0,
                                                                 sample.observed_at - previous.observed_at)
                    previous, next_sample = sample, sample.observed_at + limits.interval
                    receipt["cpu_observed_overshoot_seconds"] = max(0, sample.cpu_ns / 1e9 - limits.cpu_seconds)
                    receipt["footprint_observed_overshoot_bytes"] = max(
                        0, receipt["footprint_max_observed_bytes"] - limits.footprint_bytes)
                    if sample.cpu_ns / 1e9 >= limits.cpu_seconds:
                        receipt["outcome"] = "cpu_guard"
                        break
                    if sample.footprint_bytes >= limits.footprint_bytes:
                        receipt["outcome"] = "footprint_guard"
                        break
                    if exited:
                        receipt["final_cpu_observed"] = True
                    reason = stop_reason(limits, cancel)
                    if reason:
                        receipt["outcome"] = reason
                        break
                if exited and not selector.get_map():
                    receipt["outcome"] = "completed"
                    receipt["output_complete"] = True
                    break
                events = selector.select(min(0.05, max(0, next_sample - time.monotonic()),
                                             max(0, limits.deadline - time.monotonic())))
                for key, _ in events:
                    data = os.read(key.fd, min(4096, limits.output_bytes - receipt["output_retained_bytes"] + 1))
                    if not data:
                        selector.unregister(key.fileobj)
                        continue
                    receipt["output_observed_bytes"] += len(data)
                    if receipt["output_retained_bytes"] + len(data) > limits.output_bytes:
                        receipt["outcome"] = "output_limit"
                        break
                    output[key.data].extend(data)
                    receipt["output_retained_bytes"] += len(data)
                if receipt["outcome"] == "output_limit":
                    break
    except (store.Refused, OSError):
        receipt["outcome"] = "observation_unknown"
    finally:
        try:
            owned.kill_and_reap(child)
            receipt["group_signals_confirmed"] = True
        except store.Refused:
            receipt["outcome"] = "cleanup_unknown"
        finally:
            child.stdout.close(); child.stderr.close()
            receipt["direct_child_reaped"] = child.returncode is not None
            receipt["child_exit"] = child.returncode
            receipt["elapsed_seconds"] = time.monotonic() - started
    if not receipt["direct_child_reaped"]:
        raise CleanupPending(child, receipt)
    if receipt["outcome"] == "completed" and child.returncode != 0:
        receipt["outcome"] = "child_failed"
    return bytes(output["stdout"]), bytes(output["stderr"]), receipt
