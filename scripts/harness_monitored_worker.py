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
from harness_prepared_storage import Writer
from harness_runtime_profile import PinnedAsset
from harness_provider_stdin import CredentialStdin


class CleanupPending(RuntimeError):
    """Own the child/group and any unclosed pipes; finish them before handoff."""

    def __init__(self, child, receipt, *, errors=()):
        super().__init__("monitored worker cleanup remains owned")
        self.child, self.receipt = child, receipt
        self._errors = tuple(errors)

    @property
    def errors(self):
        """Original observation/cleanup causes, never serialized as receipt data."""
        return self._errors


@dataclass(frozen=True)
class Limits:
    cpu_seconds: float
    footprint_bytes: int
    deadline: float
    interval: float = 0.02
    output_bytes: int = 16384


# Exact native calibrations only; a new patch version still requires proof.
SUPPORTED_HOST_PROFILES = frozenset({"darwin-27.0-arm64", "darwin-27.0.1-arm64",
                                     "darwin-27.2.1-arm64"})


def supported_host_profile(value):
    """Recognize an exact calibrated label as data, never workload provenance."""
    return type(value) is str and value in SUPPORTED_HOST_PROFILES


def host_profile():
    """Return the exact qualified local profile, never a version-family guess."""
    profile = f"{sys.platform}-{platform.mac_ver()[0]}-{platform.machine()}"
    return profile if supported_host_profile(profile) else None


def supported_host():
    return host_profile() is not None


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
    return _run(arguments, work, limits, strength=strength, accounting_scope=accounting_scope, cancel=cancel)


def monitored_file_command(arguments, work, limits, *, input_asset, output,
                           strength, accounting_scope, cancel=None):
    """Trusted public reader: held pinned stdin, private streamed stdout.

    Limits.output_bytes bounds stderr only; Writer.maximum bounds disk stdout.
    Failure receipts do not finish storage: caller propagates refusal through
    its PreparedFiles context. Direct read-byte totals for inherited stdin are
    unknown; held source pin/stamp checkpoints are separate from reader success.
    """
    admit(arguments, limits, strength, accounting_scope, cancel)
    if (not isinstance(input_asset, PinnedAsset) or not isinstance(output, Writer)
            or output.directory is not work):
        raise store.Refused("held pinned input and same-directory private output required")
    input_asset.check(); output.check()
    if output.tell() != 0:
        raise store.Refused("new empty streamed stdout output required")
    os.lseek(input_asset.fd, 0, os.SEEK_SET)
    return _run(arguments, work, limits, strength=strength, accounting_scope=accounting_scope,
                cancel=cancel, input_asset=input_asset, stdout_file=output)


def _checked_stdin_fd(source, deadline, cancel, input_asset):
    if type(source) is CredentialStdin:
        if (input_asset is not None or cancel is not source.lease.cancel
                or deadline > source.lease.deadline):
            raise store.Refused("bound credential stdin lifecycle required")
        source.check()
        return source.fd
    # A separate closed anonymous-header family, never a key-file lease or a
    # structural callback/FD adapter. Legacy input does not import this family.
    from harness_mailbox_source_stdin import _MailboxSourceStdin
    if type(source) is not _MailboxSourceStdin:
        raise store.Refused("bound credential stdin lifecycle required")
    return source._engine_fd(deadline, cancel, input_asset)


def _run(arguments, work, limits, *, strength, accounting_scope, cancel,
         input_asset=None, stdout_file=None, _admission=None, _pass_fds=(), _stdin_source=None,
         _errors=None, _before_spawn=None, _capture=None):
    # Private engine seams for fixed VM and provider diagnostics. Public
    # preparation wrappers expose neither arbitrary inheritance nor secrets.
    # A fresh original caller may retain actual handled causes privately even
    # when confirmed cleanup returns an ordinary uncertain receipt. Never clear
    # prior causes or serialize them as receipt/provenance/accounting DATA.
    if _errors is not None and (type(_errors) is not list or _errors):
        raise store.Refused("fresh private monitored cause collector required")
    if _before_spawn is not None and not callable(_before_spawn):
        raise store.Refused("fixed private spawn boundary check required")
    if _capture is not None and (type(_capture) is not list or _capture):
        raise store.Refused("fresh private monitored capture collector required")
    errors = [] if _errors is None else _errors
    admission = admit if _admission is None else _admission
    admission(arguments, limits, strength, accounting_scope, cancel)
    if (type(_pass_fds) is not tuple or len(_pass_fds) > 5
            or any(type(fd) is not int or fd < 3 for fd in _pass_fds)
            or len(set(_pass_fds)) != len(_pass_fds)):
        raise store.Refused("explicit finite inherited descriptor set required")
    if _stdin_source is not None:
        _checked_stdin_fd(_stdin_source, limits.deadline, cancel, input_asset)
    api = public_api()  # unavailable metric refuses before creating a child
    work.check()
    with store.Directory.root() as anchor:
        if not work.private or not work.still_named_by(anchor):
            raise store.Refused("private bound worker directory required")
    if stop_reason(limits, cancel):
        raise store.Refused("monitored worker admission expired")
    if input_asset is not None:
        input_asset.check(); stdout_file.check()
    path = store.ROOT / work.relative
    environment = {"PATH": os.defpath, "LANG": "C", "HOME": str(path), "TMPDIR": str(path)}
    stdin_fd = subprocess.DEVNULL if input_asset is None else input_asset.fd
    if _stdin_source is not None:
        stdin_fd = _checked_stdin_fd(_stdin_source, limits.deadline, cancel, input_asset)
    started = time.monotonic()
    if _before_spawn is not None:
        if _before_spawn() is not None or stop_reason(limits, cancel):
            raise store.Refused("original fixed spawn boundary refused")
    try:
        child = subprocess.Popen(arguments, cwd=path, env=environment,
                                 stdin=stdin_fd,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True,
                                 pass_fds=_pass_fds)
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
    if stdout_file is not None:
        receipt.update(stdout_observed_bytes=0, stdout_known_written_bytes=0,
                       stdout_maximum_bytes=stdout_file.maximum, stderr_observed_bytes=0,
                       stderr_retained_bytes=0, input_asset_bytes=input_asset.size,
                       input_asset_sha256=input_asset.digest, input_child_read_bytes=None,
                       input_identity_verified=False, artifact_qualified=False, image_qualified=False)
    output, previous, next_sample = {"stdout": bytearray(), "stderr": bytearray()}, None, started
    interruption = None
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
                    disk_stdout = stdout_file is not None and key.data == "stdout"
                    retained = receipt["stderr_retained_bytes"] if stdout_file is not None else receipt["output_retained_bytes"]
                    remaining = (stdout_file.maximum - stdout_file.count) if disk_stdout else (limits.output_bytes - retained)
                    data = os.read(key.fd, min(65536 if disk_stdout else 4096, remaining + 1))
                    if not data:
                        selector.unregister(key.fileobj)
                        continue
                    receipt["output_observed_bytes"] += len(data)
                    if stdout_file is not None:
                        field = "stdout_observed_bytes" if disk_stdout else "stderr_observed_bytes"
                        receipt[field] += len(data)
                    if len(data) > remaining:
                        receipt["outcome"] = "output_limit"
                        break
                    if disk_stdout:
                        try:
                            stdout_file.write(data)
                        except (store.Refused, OSError) as error:
                            errors.append(error)
                            receipt["outcome"] = "output_io_unknown"
                            break
                    else:
                        output[key.data].extend(data)
                        if stdout_file is not None:
                            receipt["stderr_retained_bytes"] += len(data)
                    receipt["output_retained_bytes"] += len(data)
                if receipt["outcome"] in ("output_limit", "output_io_unknown"):
                    break
    except BaseException as error:
        errors.append(error)
        if isinstance(error, (store.Refused, OSError)):
            receipt["outcome"] = "observation_unknown"
        else:
            # Defer propagation until cleanup has either consumed the child or
            # returned its actual owned handle. An exception escaping finally
            # would skip the CleanupPending check below.
            interruption = error
            receipt["outcome"] = "interrupted"
    finally:
        try:
            owned.kill_and_reap(child)
            receipt["group_signals_confirmed"] = True
        except BaseException as error:
            errors.append(error)
            receipt["outcome"] = "cleanup_unknown"
            if not isinstance(error, store.Refused) and interruption is None:
                interruption = error
        finally:
            for pipe in (child.stdout, child.stderr):
                try:
                    pipe.close()
                except BaseException as error:
                    errors.append(error)
                    receipt["outcome"] = "cleanup_unknown"
                    if interruption is None:
                        interruption = error
            receipt["direct_child_reaped"] = child.returncode is not None
            receipt["child_exit"] = child.returncode
            receipt["elapsed_seconds"] = time.monotonic() - started
            if stdout_file is not None:
                receipt["stdout_known_written_bytes"] = stdout_file.entry["known_written_bytes"]
                receipt["output_retained_bytes"] = receipt["stdout_known_written_bytes"] + receipt["stderr_retained_bytes"]
    try:
        if not receipt["direct_child_reaped"]:
            cause = interruption if interruption is not None else errors[0]
            raise CleanupPending(child, receipt, errors=errors) from cause
        if interruption is not None or receipt["outcome"] == "cleanup_unknown":
            # A consumed child grants no cleanup retry. Preserve the actual causes
            # instead of reducing a failed signal/wait/close to a receipt label.
            if len(errors) == 1:
                raise errors[0]
            raise BaseExceptionGroup("monitored observation and cleanup failed", errors) from None
        if receipt["outcome"] == "completed" and child.returncode != 0:
            receipt["outcome"] = "child_failed"
        if input_asset is not None:
            try:
                input_asset.check(); stdout_file.check()
                receipt["input_identity_verified"] = True
            except (store.Refused, OSError) as error:
                errors.append(error)
                receipt["outcome"] = "input_or_output_identity_unknown"
        return bytes(output["stdout"]), bytes(output["stderr"]), receipt
    finally:
        if _capture is not None:
            _capture.append((bytes(output['stdout']),bytes(output['stderr']),dict(receipt)))
