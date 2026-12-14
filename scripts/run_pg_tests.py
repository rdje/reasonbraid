#!/usr/bin/env python3
"""Run selected native suites in a supervised, disposable PostgreSQL cluster."""

from __future__ import annotations

import argparse
from contextlib import ExitStack, contextmanager
from dataclasses import dataclass
import json
import math
import os
from pathlib import Path
import secrets
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
from typing import Callable
from uuid import uuid4

from project_env import ROOT, local_directory, project_environment, toolchain_directory

SERVER_SUITES = (
    "pg_guard atomic_transaction outbox_worker node_channel authority authority_transaction authority_issuance enrollment_transaction bootstrap_recovery budget command_api node_work "
    "aggregate_library identity_store node_enrollment node_inbox invitations messages retirement backup_restore "
    "migration_upgrade escalation node_replacement profiles evaluation routing policy rls command_ordering node_result_ordering administrative_effects "
    "quota quarantine classification federation cards mcp_listen mcp_write allowlist regions site_authority site_operator_cli site_registry_http evidence_git_snapshot charters health operator_surfaces console_browser tenant_export tenant_import independent_node"
).split()
SUITES = {name: ("reasonbraid-server", name) for name in SERVER_SUITES}
SUITES["message_transactions"] = ("reasonbraid-server", None)
SUITES["mailbox_reservations"] = ("reasonbraid-server", None)
SUITES["mailbox_admissions"] = ("reasonbraid-server", None)
SUITES["mailbox_private_release"] = ("reasonbraid-server", None)
SUITES.update({"mcp": ("reasonbraid-mcp", None), "cli_end_to_end": ("reasonbraid-cli", "cli_end_to_end")})
# DOC-0286 records the fixture/library contracts for this bounded group. Cargo
# prepares the server package's binaries when building these integration tests.
# If a fixture requires another package's executable, remove its suite until that
# preparation contract is qualified again. Other selections keep the full build.
SUITES_WITHOUT_WORKSPACE_BUILD = frozenset(
    "administrative_effects node_enrollment node_channel node_replacement retirement "
    "authority authority_transaction command_api command_ordering mcp_write".split()
)
TERMINAL_SIGNALS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)
POSTGRES_STOP_STAGES = ((signal.SIGINT, 20), (signal.SIGQUIT, 5))
TEST_STOP_STAGES = ((signal.SIGTERM, 5), (signal.SIGKILL, 5))
MANAGED_CLEANUP_SECONDS = sum(seconds for _, seconds in POSTGRES_STOP_STAGES + TEST_STOP_STAGES) + 5
CHILD_EXEC = """
import os, signal, sys
signal.pthread_sigmask(signal.SIG_UNBLOCK, (signal.SIGINT, signal.SIGTERM, signal.SIGHUP))
os.execvpe(sys.argv[1], sys.argv[1:], os.environ)
"""


class RunnerError(RuntimeError):
    pass


class ShutdownUnverified(RunnerError):
    pass


@dataclass(frozen=True)
class ManagedWindow:
    expected_end: int
    monotonic_deadline: float
    cleanup: dict[str, str] | None = None

    def timeout(self, local_timeout=None):
        remaining = min(self.expected_end - time.time(), self.monotonic_deadline - time.monotonic())
        work_seconds = remaining - MANAGED_CLEANUP_SECONDS
        if work_seconds <= 0:
            raise RunnerError("coordinator window has reached the PostgreSQL cleanup reserve")
        return min(work_seconds, local_timeout) if local_timeout is not None else work_seconds


@dataclass(frozen=True)
class ManagedCleanup:
    receipt_binding: dict[str, str]
    confirm: Callable[[], None]
    bind_workspace: Callable[[Path], None]


def managed_window(ambient: dict[str, str]) -> ManagedWindow | None:
    marker = ambient.get("REASONBRAID_MANAGED_HOST_WINDOW")
    if marker is None:
        return None
    try:
        value = json.loads(marker)
        end = value["expected_end"]
        deadline = value["monotonic_deadline"]
        pausable = value["pausable"]
        custody = value.get("cleanup")
        if type(end) is not int or end <= 0 or type(deadline) not in (int, float):
            raise ValueError
        if not math.isfinite(end) or not math.isfinite(deadline) or deadline <= 0 or type(pausable) is not bool:
            raise ValueError
    except (ValueError, KeyError, TypeError, OverflowError) as error:
        raise RunnerError("invalid managed host window for the PostgreSQL runner") from error
    if pausable:
        raise RunnerError("the PostgreSQL runner requires a nonpausable coordinator window for its cleanup")
    if custody is not None and (
            type(custody) is not dict or set(custody) != {"state_dir", "grant_id", "claim_id"}
            or any(type(value) is not str or not value for value in custody.values())):
        raise RunnerError("invalid coordinator cleanup binding")
    window = ManagedWindow(end, deadline, custody)
    window.timeout()
    return window


@contextmanager
def track_managed_cleanup(window: ManagedWindow | None):
    if window is None or window.cleanup is None:
        yield None
        return

    sys.path.insert(0, str(ROOT / "deploy"))
    from coordinate_host import bind_cleanup_workspace, pin_queue_identity, queue_database, update_launch_cleanup

    custody = window.cleanup
    cleanup_id = str(uuid4())
    with pin_queue_identity() as (verify, scope):
        def update(*, finished):
            with queue_database(custody["state_dir"], change=True, check_identity=verify) as db:
                update_launch_cleanup(db, custody["grant_id"], custody["claim_id"], cleanup_id,
                                      scope, finished=finished)

        def confirm():
            try:
                update(finished=True)
            except (OSError, RuntimeError, ValueError, sqlite3.Error) as error:
                raise ShutdownUnverified(f"coordinator cleanup unconfirmed: {error}") from error

        def bind_workspace(path):
            with queue_database(custody["state_dir"], change=True, check_identity=verify) as db:
                bind_cleanup_workspace(db, custody["grant_id"], custody["claim_id"], cleanup_id,
                                       scope, path.relative_to(ROOT).as_posix())

        update(finished=False)
        binding = {"grant_id": custody["grant_id"], "claim_id": custody["claim_id"], "cleanup_id": cleanup_id}
        yield ManagedCleanup(binding, confirm, bind_workspace)


def group_exists(pid: int) -> bool:
    try:
        os.killpg(pid, 0)
        return True
    except ProcessLookupError:
        return False


def stop_group(process: subprocess.Popen, *, postgres: bool = False) -> None:
    """Reap the direct child and prove its process group is gone before cleanup."""
    def absent() -> bool:
        process.poll()
        try:
            return not group_exists(process.pid)
        except PermissionError:
            # Darwin can report EPERM for an owned zombie between poll and the
            # group probe. Reap/reobserve within the existing deadline. A denied
            # observation is never evidence that the group disappeared.
            return False

    stages = POSTGRES_STOP_STAGES if postgres else TEST_STOP_STAGES
    for sig, seconds in stages:
        if absent():
            process.wait()
            return
        try:
            os.killpg(process.pid, sig)
        except ProcessLookupError:
            process.wait()
            return
        except PermissionError:
            # The same exit race can affect the signal. Continue bounded
            # observation; a genuinely persistent refusal must still fail.
            pass
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if absent():
                process.wait()
                return
            time.sleep(0.05)
    raise RunnerError(f"process group {process.pid} has not stopped; retain its workspace")


@contextmanager
def uninterrupted_cleanup():
    handlers = {
        sig: signal.signal(sig, signal.SIG_IGN)
        for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)
    }
    try:
        yield
    finally:
        for sig, handler in handlers.items():
            signal.signal(sig, handler)


@contextmanager
def deferred_interrupts():
    """Publish a new child handle before delivering a pending terminal signal."""
    previous = signal.pthread_sigmask(signal.SIG_BLOCK, TERMINAL_SIGNALS)
    try:
        yield
    finally:
        signal.pthread_sigmask(signal.SIG_SETMASK, previous)


def child_argv(argv: list[str]) -> list[str]:
    # The child inherits the temporary mask. A tiny explicit-interpreter
    # trampoline restores it before exec, without a preexec_fn in the parent.
    return [sys.executable, "-B", "-c", CHILD_EXEC, *argv]


def run_command(
    argv: list[str], env: dict[str, str], *, output=None, timeout=None,
    started: Callable[[int], None] | None = None, capture: bool = False,
    input_text: str | None = None,
) -> subprocess.CompletedProcess:
    window = managed_window(env)
    process = None
    try:
        with deferred_interrupts():
            process = subprocess.Popen(
                child_argv(argv), cwd=ROOT, env=env,
                stdout=subprocess.PIPE if capture else output,
                stderr=subprocess.STDOUT if output or capture else None,
                stdin=subprocess.PIPE if input_text is not None else None,
                start_new_session=True, text=capture or input_text is not None,
            )
        if started:
            started(process.pid)
        if window is not None:
            timeout = window.timeout(timeout)
        if capture or input_text is not None:
            stdout, _ = process.communicate(input=input_text, timeout=timeout)
        else:
            process.wait(timeout=timeout)
            stdout = None
        return subprocess.CompletedProcess(argv, process.returncode, stdout)
    finally:
        if process:
            with uninterrupted_cleanup():
                try:
                    stop_group(process)
                except (OSError, RunnerError) as error:
                    raise ShutdownUnverified("could not prove the owned child stopped") from error
                finally:
                    if capture and process.stdout:
                        process.stdout.close()
                    if process.stdin:
                        process.stdin.close()


def pg_environment(ambient: dict[str, str], pg_bin: Path) -> dict[str, str]:
    # libpq services/options could redirect a client or alter readiness SQL.
    env = {
        key: value for key, value in ambient.items()
        if not key.startswith("PG") and key != "DATABASE_URL"
    }
    env.update({
        "PGCONNECT_TIMEOUT": "2",
        "PATH": str(pg_bin) + os.pathsep + env.get("PATH", os.defpath),
    })
    return env


def available_port(requested: int) -> int:
    with socket.socket() as reservation:
        reservation.bind(("127.0.0.1", requested))
        return reservation.getsockname()[1]


def pg_tools(ambient: dict[str, str]) -> Path:
    selected = ambient.get("PG_BIN")
    if not selected and ambient.get("PG_PREFIX"):
        selected = str(Path(ambient["PG_PREFIX"]) / "bin")
    if not selected:
        postgres = shutil.which("postgres")
        if postgres:
            selected = str(Path(postgres).parent)
        elif shutil.which("brew"):
            result = run_command(["brew", "--prefix", "postgresql@16"], ambient, capture=True, timeout=10)
            if result.returncode == 0:
                selected = str(Path(result.stdout.strip()) / "bin")
    if not selected:
        raise RunnerError("set PG_BIN to installed PostgreSQL 16 binaries")
    directory = Path(selected).resolve(strict=True)
    for tool in ("postgres", "initdb", "psql", "createdb", "dropdb", "pg_dump", "pg_restore"):
        if not os.access(directory / tool, os.X_OK):
            raise RunnerError(f"missing PostgreSQL tool: {tool}")
    version = run_command([str(directory / "postgres"), "--version"], ambient, capture=True, timeout=10)
    if version.returncode or not version.stdout.startswith("postgres (PostgreSQL) 16."):
        raise RunnerError("PG_BIN must select PostgreSQL 16")
    return directory


class Cluster:
    def __init__(self, root: Path, pg_bin: Path, env: dict[str, str], port: int = 0):
        self.root, self.pg_bin, self.env = root, pg_bin, pg_environment(env, pg_bin)
        self.window = managed_window(env)
        self.port = available_port(port)  # Occupied explicit ports fail before creating data.
        parent = local_directory(root, "target/pg-tests")
        self.path = Path(tempfile.mkdtemp(prefix="run-", dir=parent))
        self.relative = str(self.path.relative_to(root))
        # SQLx falls back to the home passfile if a custom file is absent or
        # unmatched. A matching synthetic fixture password stops that fallback.
        passfile = self.path / "fixture.pgpass"
        passfile.write_text("*:*:*:*:reasonbraid-owned-fixture\n")
        passfile.chmod(0o600)
        self.env.update({
            "PGPASSFILE": str(passfile), "PGSYSCONFDIR": str(self.path),
            "PGHOST": "127.0.0.1", "PGPORT": str(self.port), "PGUSER": "postgres",
        })
        self.token = secrets.token_hex(24)
        self.database = "rb_test_" + secrets.token_hex(12)
        self.process: subprocess.Popen | None = None
        self.log = None
        self.unsafe_cleanup = False
        self.command_count = 0
        self.receipt = {
            "workspace": self.relative, "database": self.database,
            "port": self.port, "state": "created",
        }
        self.record()

    def record(self):
        pending = self.path / "runner.next.json"
        with pending.open("w") as stream:
            stream.write(json.dumps(self.receipt, indent=2) + "\n")
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(pending, self.path / "runner.json")

    def command_started(self, pid: int):
        self.receipt.pop("command_exit", None)
        self.receipt.update({"command_pid": pid, "state": "running"})
        self.record()

    def run_test_command(self, command: list[str]) -> int:
        self.command_count += 1
        log_path = self.path / f"command-{self.command_count}.log"
        self.receipt["command_log"] = str(log_path.relative_to(self.root))
        try:
            with log_path.open("w") as output:
                return run_command(
                    command, self.env, output=output, started=self.command_started,
                ).returncode
        finally:
            # Preserve diagnostics during execution and replay them without
            # loading an unbounded test log into memory.
            if log_path.exists():
                with log_path.open(errors="replace") as output:
                    shutil.copyfileobj(output, sys.stdout)
                sys.stdout.flush()

    def sql_args(self, database: str) -> list[str]:
        return [
            str(self.pg_bin / "psql"), "-X", "-w", "-h", "127.0.0.1",
            "-p", str(self.port), "-U", "postgres", "-d", database,
            "-v", "ON_ERROR_STOP=1", "-At",
        ]

    def create_database(self):
        # Recheck identity on the SAME connection that creates the database.
        # A port reused after the readiness probe must not receive a mutation.
        query = r"""
SELECT CASE WHEN current_setting('data_directory') = :'expected_directory'
  AND current_setting('reasonbraid.test_owner', true) = :'expected_owner'
THEN format('CREATE DATABASE %I', :'new_database')
ELSE 'SELECT 1/0 /* runner identity mismatch: refuse creation */'
END
\gexec
"""
        result = run_command(self.sql_args("postgres") + [
            "-v", f"expected_directory={self.path / 'data'}",
            "-v", f"expected_owner={self.token}",
            "-v", f"new_database={self.database}",
        ], self.env, output=self.log, input_text=query, timeout=10)
        if result.returncode:
            raise RunnerError("database creation failed or server identity changed")

    def start(self):
        self.log = (self.path / "postgres.log").open("w")
        initialized = run_command([
            str(self.pg_bin / "initdb"), "-D", str(self.path / "data"),
            "-A", "trust", "-U", "postgres", "--no-instructions",
        ], self.env, output=self.log, timeout=60)
        if initialized.returncode:
            raise RunnerError("initdb failed; inspect retained postgres.log")
        # Disable Unix sockets entirely: their default directory is often off-volume.
        if self.window is not None:
            self.window.timeout()
        with deferred_interrupts():
            self.process = subprocess.Popen(child_argv([
                str(self.pg_bin / "postgres"), "-D", str(self.path / "data"),
                "-h", "127.0.0.1", "-p", str(self.port), "-k", "",
                "-c", "max_connections=100", "-c", f"reasonbraid.test_owner={self.token}",
            ]), cwd=self.root, env=self.env, stdout=self.log, stderr=subprocess.STDOUT, start_new_session=True)
        self.receipt.update({"postgres_pid": self.process.pid, "state": "starting"})
        self.record()
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise RunnerError("owned PostgreSQL exited during startup")
            identity_query = (
                "SELECT current_setting('data_directory'), "
                "current_setting('reasonbraid.test_owner', true)"
            )
            result = run_command(
                self.sql_args("postgres") + ["-c", identity_query],
                self.env, capture=True, timeout=4,
            )
            if result.returncode == 0:
                expected = f"{self.path / 'data'}|{self.token}"
                if result.stdout.strip() != expected or self.process.poll() is not None:
                    raise RunnerError("port reached a server without this runner's identity; refusing mutation")
                break
            time.sleep(0.1)
        else:
            raise RunnerError("owned PostgreSQL did not become ready")
        self.create_database()
        self.env.update({
            "DATABASE_URL": f"postgres://postgres@127.0.0.1:{self.port}/{self.database}?sslmode=disable",
            "RB_TEST_CLUSTER": self.relative, "RB_TEST_OWNER": self.token,
            "RB_TEST_DATABASE": self.database, "RUST_TEST_THREADS": "1",
        })
        self.receipt["state"] = "ready"
        self.record()
        print(f"pg-tests: owned cluster {self.relative}; database {self.database}; port {self.port}", flush=True)

    def finish(self, success: bool, *, managed_cleanup: ManagedCleanup | None = None):
        try:
            if self.process:
                stop_group(self.process, postgres=True)
                if self.window is not None and self.window.cleanup is not None and self.process.returncode != 0:
                    raise ShutdownUnverified("the managed postmaster's clean shutdown is unconfirmed")
            if self.unsafe_cleanup:
                raise RunnerError("a test command could not be reaped; retain its workspace")
        except (OSError, RunnerError):
            self.receipt["state"] = "shutdown-unverified"
            self.record()
            raise
        finally:
            if self.log:
                self.log.close()
        self.receipt["state"] = "stopped"
        if managed_cleanup is not None:
            self.receipt["managed_shutdown"] = managed_cleanup.receipt_binding
        self.record()
        if managed_cleanup is not None:
            managed_cleanup.confirm()
        if success:
            shutil.rmtree(self.path)
            if self.path.exists():
                raise RunnerError("cluster cleanup left residue")
            print(f"pg-tests: stopped and removed {self.relative}", flush=True)
        else:
            print(f"pg-tests: stopped; failure evidence retained in {self.relative}", file=sys.stderr, flush=True)


def cargo_command(suite: str) -> list[str]:
    if suite == "message_transactions":
        return ["python3", "-B", "scripts/run_mailbox_transaction_control.py", "--"]
    if suite == "mailbox_reservations":
        return ["python3", "-B", "scripts/run_mailbox_transaction_control.py", "--control", "reservation", "--"]
    if suite == "mailbox_admissions":
        return ["python3", "-B", "scripts/run_mailbox_transaction_control.py", "--control", "admission", "--"]
    if suite == "mailbox_private_release":
        return ["python3", "-B", "scripts/run_mailbox_transaction_control.py", "--control", "private_release", "--"]
    package, test = SUITES[suite]
    command = ["cargo", "test", "--locked", "-p", package]
    if test:
        command += ["--test", test]
    return command + ["--", "--nocapture", "--test-threads=1"]


def interrupted(signum, _frame):
    raise KeyboardInterrupt(f"signal {signum}")


def requires_workspace_build(suites: list[str], demonstration: bool) -> bool:
    """Retain full preparation unless every explicit target has a scoped contract."""
    return demonstration or not suites or any(
        suite not in SUITES_WITHOUT_WORKSPACE_BUILD
        or SUITES.get(suite) != ("reasonbraid-server", suite)
        for suite in suites
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suites", nargs="*", help="named integration suites; no names runs the broad suite")
    parser.add_argument("--list", action="store_true", help="list supported suite names without starting PostgreSQL")
    parser.add_argument("--demo", action="store_true", help="also run the two-host demonstration")
    parser.add_argument("--port", type=int, default=0, help="explicit loopback port; default chooses an available port")
    parser.add_argument("--prepare-workspace-binaries", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.list:
        print("\n".join(SUITES))
        return 0
    if not 0 <= args.port <= 65535:
        parser.error("port must be between 0 and 65535")
    unknown = sorted(set(args.suites) - SUITES.keys())
    if unknown:
        parser.error("unknown suite(s): " + ", ".join(unknown))
    os.umask(0o077)
    cluster = None
    succeeded = False
    cleanup_verified = True
    cleanup = None
    custody = ExitStack()
    code = 1
    handlers = {sig: signal.getsignal(sig) for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)}
    try:
        ambient = dict(os.environ)
        window = managed_window(ambient)
        env = project_environment(ROOT, ambient, toolchain_directory(ROOT, ambient))
        for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            signal.signal(sig, interrupted)
        cleanup = custody.enter_context(track_managed_cleanup(window))
        if args.prepare_workspace_binaries and requires_workspace_build(args.suites, args.demo):
            # The shell entrypoint requests the same preparation locally and in
            # CI. Keep it outside the suite list, after validation and before any
            # cluster, with the existing child publication/reaping discipline.
            code = run_command(["cargo", "build", "--workspace", "--bins", "--locked"], env).returncode
            if code:
                return code if code > 0 else 128 - code
        elif args.prepare_workspace_binaries:
            print("pg-tests: using Cargo's package preparation for selected server suites", flush=True)
        cluster = Cluster(ROOT, pg_tools(ambient), env, args.port)
        if cleanup is not None:
            cleanup.bind_workspace(cluster.path)
        cluster.start()
        suites = list(dict.fromkeys(args.suites)) if args.suites else list(SUITES)
        commands = [cargo_command(suite) for suite in suites]
        if args.demo or (not args.suites and ambient.get("RB_DEMO", "1") != "0"):
            commands.append(["bash", "scripts/demo_two_host.sh", "--database-url", cluster.env["DATABASE_URL"]])
        for command in commands:
            label = " ".join(command[:command.index("--")]) if "--" in command else "demonstration"
            print("pg-tests: running " + label, flush=True)
            cluster.receipt["command"] = label
            try:
                code = cluster.run_test_command(command)
            except (OSError, RunnerError):
                cluster.unsafe_cleanup = True
                raise
            cluster.receipt.update({"command_exit": code, "state": "ready" if code == 0 else "command-failed"})
            cluster.record()
            if code:
                code = code if code > 0 else 128 - code
                break
        else:
            succeeded, code = True, 0
    except KeyboardInterrupt:
        code = 130
        print("pg-tests: interrupted; stopping owned processes", file=sys.stderr)
    except ShutdownUnverified as error:
        cleanup_verified = False
        code = 1
        print(f"pg-tests: cleanup unverified: {error}", file=sys.stderr)
    except (OSError, ValueError, RunnerError, sqlite3.Error, subprocess.TimeoutExpired) as error:
        code = 1
        print(f"pg-tests: refused: {error}", file=sys.stderr)
    except BaseException:
        cleanup_verified = False
        raise
    finally:
        try:
            # Repeated terminal signals must not interrupt proof of shutdown.
            with uninterrupted_cleanup():
                confirmation = cleanup if cleanup_verified else None
                try:
                    if cluster and confirmation is None:
                        cluster.finish(succeeded)
                    elif cluster:
                        cluster.finish(succeeded, managed_cleanup=confirmation)
                    elif confirmation is not None:
                        confirmation.confirm()
                except (OSError, RunnerError) as error:
                    retained = f"; retain {cluster.relative}" if cluster else ""
                    print(f"pg-tests: cleanup failed: {error}{retained}", file=sys.stderr)
                    code = 1
        finally:
            custody.close()
            for sig, handler in handlers.items():
                signal.signal(sig, handler)
    return code


if __name__ == "__main__":
    raise SystemExit(main())
