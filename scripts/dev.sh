#!/usr/bin/env bash
# scripts/dev.sh — the one-command development environment (PHASE-1.7.1).
#
# Starts the loopback server and an on-volume PostgreSQL cluster. The
# disposable developer loop starts a fresh cluster. Retained mode keeps the
# local database and the tenant bootstrap state together across starts.
#
# Run bash scripts/dev.sh --help for usage.
#
# SIGNOFF-REPAIR.11.3.3:
#   · it waits for ITS OWN server — its process alive and the line rb-server
#     prints only after binding the port — so a port already held by another
#     server fails the boot instead of letting `--check` PASS against it;
#   · the cluster's data directory is removed only once no server is running on
#     it, and a stop it cannot confirm is REPORTED with the directory left in
#     place, instead of "torn down" either way;
#   · it builds THIS repository (`cd "$ROOT"`), through `scripts/project_env.py`,
#     never the caller's directory with the ambient cargo home;
#   · `--check`'s CLI state lives in the run's own directory, and the database
#     URL reaches no command line (rb-server reads DATABASE_URL).
set -euo pipefail
umask 077
unset REASONBRAID_INSTANCE_LEASE

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

SERVER_PORT=4310
PG_PORT=55432
CHECK_MODE=0
PREBUILT=0
RETAIN_DATA=0
while [ $# -gt 0 ]; do
    case "$1" in
        -h|--help)
            cat <<'EOF'
Usage: bash scripts/dev.sh [options]

Start a local ReasonBraid server and PostgreSQL on loopback.

  --port N       Control-plane port (default 4310).
  --pg-port N    PostgreSQL port (default 55432).
  --prebuilt     Use the prepared server and CLI binaries.
  --check        Verify startup, CLI enrollment and teardown.
  --retain-data  Keep local data across starts. Requires --prebuilt without --check.
  -h, --help     Show this help and exit.

PG_BIN can point to the PostgreSQL 16 binaries. The default uses Homebrew.
Use make start for retained local data or make dev to build a disposable instance.
EOF
            exit 0
            ;;
        --port|--pg-port)
            if [[ $# -lt 2 || $2 == --* || $2 == -h ]]; then
                echo "dev.sh: $1 requires a port number." >&2
                exit 2
            fi
            if [ "$1" = "--port" ]; then
                SERVER_PORT="$2"
            else
                PG_PORT="$2"
            fi
            shift 2
            ;;
        --check) CHECK_MODE=1; shift ;;
        --prebuilt) PREBUILT=1; shift ;;
        --retain-data) RETAIN_DATA=1; shift ;;
        *) echo "dev.sh: unknown flag: $1" >&2; exit 2 ;;
    esac
done

if ! [[ "$SERVER_PORT" =~ ^[1-9][0-9]{0,4}$ && "$PG_PORT" =~ ^[1-9][0-9]{0,4}$ ]] ||
    (( SERVER_PORT > 65535 || PG_PORT > 65535 || SERVER_PORT == PG_PORT )); then
    echo "ReasonBraid needs two different port numbers from 1 to 65535." >&2
    exit 2
fi
if [ "$RETAIN_DATA" = "1" ] && { [ "$PREBUILT" != "1" ] || [ "$CHECK_MODE" = "1" ]; }; then
    echo "Run 'make start' to keep local ReasonBraid data between starts." >&2
    exit 2
fi
LOCAL_HOST_APP="${REASONBRAID_LOCAL_HOST_APP:-}"
if [ -n "$LOCAL_HOST_APP" ] && [ "$RETAIN_DATA" != "1" ]; then
    echo "Use a retained launcher to run a prepared ReasonBraid Host bundle." >&2
    exit 2
fi

SERVER_BIN="$ROOT/target/debug/rb-server"
CLI_BIN="$ROOT/target/debug/rb"
if [ "$PREBUILT" = "1" ]; then
    for binary in "$SERVER_BIN" "$CLI_BIN"; do
        if [ ! -x "$binary" ]; then
            echo "ReasonBraid needs ${binary##*/}. Run 'make dev' to build and start it." >&2
            exit 1
        fi
    done
    if [ "$CHECK_MODE" = "0" ] && ! command -v jq >/dev/null; then
        echo "ReasonBraid needs jq to prepare its local trial tenant." >&2
        exit 1
    fi
fi

PG_PREFIX="${PG_PREFIX:-$(brew --prefix postgresql@16 2>/dev/null || true)}"
PG_BIN="${PG_BIN:-$PG_PREFIX/bin}"
for tool in initdb pg_ctl createdb; do
    if [ ! -x "$PG_BIN/$tool" ]; then
        echo "error: $PG_BIN/$tool not found — install postgresql@16 (brew install postgresql@16)" >&2
        exit 1
    fi
done

# Derive persistent storage from the checkout and keep runtime logs per run.
if [ "$RETAIN_DATA" = "1" ]; then
    if [ ! -x "$PG_BIN/psql" ]; then
        echo "ReasonBraid needs PostgreSQL 16, including psql, to reopen its local database." >&2
        exit 1
    fi
    STORE="$(python3 -B - "$SERVER_PORT" "$PG_PORT" <<'PY'
import errno
import os
import socket
import sys
sys.path.insert(0, "scripts")
from project_env import ROOT, local_directory

server_port, pg_port = [int(value) for value in sys.argv[1:]]
for port in (server_port, pg_port):
    with socket.socket() as listener:
        listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try:
            listener.bind(("127.0.0.1", port))
        except OSError as error:
            print(f"ReasonBraid could not open port {port}. If ReasonBraid is already running, keep using its existing link.",
                  file=sys.stderr)
            sys.exit(os.EX_TEMPFAIL if error.errno == errno.EADDRINUSE else 1)

relative = f".project-data/reasonbraid-local/{server_port}"
try:
    for subdir in ("", "/data", "/cli"):
        directory = local_directory(ROOT, relative + subdir)
        metadata = directory.stat()
        if metadata.st_uid != os.geteuid() or metadata.st_mode & 0o077:
            raise ValueError(f"{directory.relative_to(ROOT)} must be private and owned by you")
    local_directory(ROOT, "target")
except (OSError, ValueError) as error:
    sys.exit(f"ReasonBraid could not open its local storage. {error}")
print(ROOT / relative)
PY
)"
    if [ -L "$STORE/start.lock" ]; then
        echo "ReasonBraid could not lock its local storage. Check start.lock in the local data directory." >&2
        exit 1
    fi
    # The helper and launcher share the same open file description.
    exec 9>>"$STORE/start.lock"
    if ! python3 -B -c 'import fcntl; fcntl.flock(9, fcntl.LOCK_EX | fcntl.LOCK_NB)' 2>/dev/null; then
        echo "ReasonBraid is already starting or running with this local data directory." >&2
        exit 1
    fi
    RELOAD_LOCATOR="$STORE/reload.locator"
    if [ -L "$RELOAD_LOCATOR" ] || { [ -e "$RELOAD_LOCATOR" ] && [ ! -f "$RELOAD_LOCATOR" ]; }; then
        echo "ReasonBraid found an invalid reload address in its local data directory." >&2
        exit 1
    fi
    if "$PG_BIN/pg_ctl" -D "$STORE/data" status >/dev/null 2>&1; then
        echo "The local ReasonBraid database is already running. Stop its existing launcher before starting again." >&2
        exit 1
    fi
    TMP="$(mktemp -d "$ROOT/target/dev-runtime.XXXXXX")"
    PG_DATA="$STORE/data"
    CLI_STATE="$STORE/cli"
    PG_STOP_MODE=fast
else
    mkdir -p "$ROOT/target"
    TMP="$(mktemp -d "$ROOT/target/dev-ephemeral.XXXXXX")"
    PG_DATA="$TMP/data"
    CLI_STATE="$TMP/cli"
    PG_STOP_MODE=immediate
fi
SERVER_LOG="$TMP/server.log"

SERVER_PID=""
HOST_SERVICES_PID=""
TAIL_PID=""
TORN_DOWN=""
PG_LAUNCH_ATTEMPT=0
RELOAD_CONTROL=""
OWNER_PIPE=""
MAILBOX_ATTACHMENTS=""
UNVERIFIED_SERVER_SHUTDOWN=125 # Matches deploy/run_local_server.py.
SERVER_UNVERIFIED=0
HOST_SERVICES_UNVERIFIED=0

wait_server() {
    local status=0
    wait "$SERVER_PID" 2>/dev/null || status=$?
    SERVER_PID=""
    if [ "$status" -eq "$UNVERIFIED_SERVER_SHUTDOWN" ]; then SERVER_UNVERIFIED=1; fi
    return "$status"
}

wait_host_services() {
    local status=0
    wait "$HOST_SERVICES_PID" 2>/dev/null || status=$?
    HOST_SERVICES_PID=""
    if [ "$status" -eq "$UNVERIFIED_SERVER_SHUTDOWN" ]; then HOST_SERVICES_UNVERIFIED=1; fi
    return "$status"
}

wait_mailbox_attachments() {
    if [ -z "$MAILBOX_ATTACHMENTS" ]; then return 0; fi
    python3 -B - "$MAILBOX_ATTACHMENTS" <<'PY'
import fcntl
import os
import sys
import time

fd = os.open(sys.argv[1], os.O_RDWR | os.O_NOFOLLOW)
try:
    deadline = time.monotonic() + 15
    while True:
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            break
        except BlockingIOError:
            if time.monotonic() >= deadline:
                sys.exit(1)
            time.sleep(0.1)
finally:
    os.close(fd)
PY
}

# Reap the processes this run started before cleaning its runtime directory.
# Retained data is outside that directory.
teardown() {
    if [ -n "$TORN_DOWN" ]; then return 0; fi
    TORN_DOWN=1
    if [ -n "$RELOAD_CONTROL" ]; then
        rm -f "$RELOAD_LOCATOR"
        exec 8>&-
    fi
    if [ -n "$OWNER_PIPE" ]; then exec 7>&-; fi
    if [ -n "$TAIL_PID" ]; then kill "$TAIL_PID" >/dev/null 2>&1 || true; wait "$TAIL_PID" 2>/dev/null || true; fi
    if [ -n "$SERVER_PID" ]; then
        kill "$SERVER_PID" >/dev/null 2>&1 || true
        wait_server || true
    fi
    if [ -n "$HOST_SERVICES_PID" ]; then wait_host_services || true; fi
    local stopped=0
    if [ "$PG_LAUNCH_ATTEMPT" = "0" ] || ! "$PG_BIN/pg_ctl" -D "$PG_DATA" status >/dev/null 2>&1; then
        stopped=1
    elif "$PG_BIN/pg_ctl" -D "$PG_DATA" -m "$PG_STOP_MODE" stop >/dev/null 2>&1; then
        stopped=1
    elif ! "$PG_BIN/pg_ctl" -D "$PG_DATA" status >/dev/null 2>&1; then
        stopped=1
        echo "dev: pg_ctl reported the stop failed, but no server is running on the cluster" >&2
    fi
    local mailbox_stopped=0
    if wait_mailbox_attachments; then mailbox_stopped=1; fi
    if [ "$stopped" = "1" ] && [ "$SERVER_UNVERIFIED" = "0" ] && [ "$HOST_SERVICES_UNVERIFIED" = "0" ] &&
        [ "$mailbox_stopped" = "1" ]; then
        rm -rf "$TMP"
        if [ "$RETAIN_DATA" = "1" ]; then
            echo "ReasonBraid stopped. Your local data is saved."
        else
            echo "dev: ephemeral PostgreSQL + server torn down"
        fi
        return 0
    fi
    if [ "$stopped" = "0" ]; then
        echo "ReasonBraid could not confirm the database stopped. Its data is at $PG_DATA." >&2
    fi
    if [ "$SERVER_UNVERIFIED" = "1" ]; then
        echo "ReasonBraid could not confirm server process departure. Its log is at $SERVER_LOG." >&2
    fi
    if [ "$HOST_SERVICES_UNVERIFIED" = "1" ]; then
        echo "ReasonBraid could not confirm host process departure. Its log is at $TMP/host-services.log." >&2
    fi
    if [ "$mailbox_stopped" = "0" ]; then
        echo "ReasonBraid could not confirm departure of its attached mailbox processes. Its runtime directory is at $TMP." >&2
    fi
    return 1
}
trap 'teardown || exit 1' EXIT

if [ "$RETAIN_DATA" = "1" ]; then
    trap 'exit 130' INT
    trap 'exit 143' TERM
fi

pin_server() {
    cp -p "$SERVER_BIN" "$1" || return 1
    python3 -B - "$1" <<'PY'
import hashlib
import sys

with open(sys.argv[1], "rb") as binary:
    print(hashlib.file_digest(binary, "sha256").hexdigest())
PY
}

SERVER_EXEC="$SERVER_BIN"
if [ "$RETAIN_DATA" = "1" ]; then
    # Pin the executable for this launch even if a build replaces the prepared binary.
    SERVER_EXEC="$TMP/rb-server"
    SERVER_SHA="$(pin_server "$SERVER_EXEC")"
    # These workers normally resolve next to the executable in target/debug.
    # Preserve that lookup for the private snapshot and honor existing overrides.
    export R2_WORKER_BIN="${R2_WORKER_BIN-${SERVER_BIN%/*}/reasonbraid-extract}"
    export R3_WORKER_BIN="${R3_WORKER_BIN-${SERVER_BIN%/*}/reasonbraid-browse}"
fi

missing_database() {
    echo "ReasonBraid could not find the database for this local enrollment. Restore the saved database before starting." >&2
    exit 1
}

if [ ! -f "$PG_DATA/PG_VERSION" ]; then
    if [ -e "$CLI_STATE/state.json" ]; then
        missing_database
    fi
    if ! "$PG_BIN/initdb" -D "$PG_DATA" -A trust -U postgres >"$TMP/init.log" 2>&1; then
        echo "ReasonBraid could not initialize its local database." >&2
        tail -n 8 "$TMP/init.log" >&2
        exit 1
    fi
fi
PG_LAUNCH_ATTEMPT=1
# Every client connects by loopback TCP. A Unix socket would impose the
# operating system's filesystem path limit on the checkout.
if ! "$PG_BIN/pg_ctl" -D "$PG_DATA" -l "$TMP/postgres.log" \
    -o "-p $PG_PORT -c unix_socket_directories= -c listen_addresses=127.0.0.1" -w start >"$TMP/start.log" 2>&1; then
    echo "ReasonBraid could not start its database on port $PG_PORT. Check whether another instance is using it." >&2
    tail -n 8 "$TMP/start.log" "$TMP/postgres.log" >&2 || true
    exit 1
fi

PG_CONNECTION=(-h 127.0.0.1 -p "$PG_PORT" -U postgres -w)
DATABASE_EXISTS=""
if [ "$RETAIN_DATA" = "1" ]; then
    LOCAL_PG=(env PGHOSTADDR=127.0.0.1 PGSSLMODE=disable "$PG_BIN/psql" -XAt -v ON_ERROR_STOP=1)
    if [ "$("${LOCAL_PG[@]}" "${PG_CONNECTION[@]}" -d postgres -c 'SHOW data_directory')" != "$PG_DATA" ]; then
        echo "ReasonBraid found a different database on the local port. Check the existing instance before restarting." >&2
        exit 1
    fi
    DATABASE_EXISTS="$("${LOCAL_PG[@]}" "${PG_CONNECTION[@]}" -d postgres \
        -c "SELECT 1 FROM pg_database WHERE datname = 'reasonbraid_dev'")"
    if [ "$DATABASE_EXISTS" != "1" ] && [ -e "$CLI_STATE/state.json" ]; then
        missing_database
    fi
fi
if [ "$DATABASE_EXISTS" != "1" ]; then
    PGHOSTADDR=127.0.0.1 PGSSLMODE=disable "$PG_BIN/createdb" "${PG_CONNECTION[@]}" reasonbraid_dev
fi

DATABASE_URL="postgres://postgres@127.0.0.1:$PG_PORT/reasonbraid_dev?sslmode=disable"
export DATABASE_URL

if [ "$PREBUILT" = "0" ]; then
    python3 -B "$ROOT/scripts/project_env.py" cargo build --bins -q
fi
# Readiness of OUR server: alive, bound (the startup line follows the bind), and
# answering. Any answer on the port proved nothing: with the port already held,
# our server failed to bind and `--check` went on against the other one.
if [ "$RETAIN_DATA" = "1" ]; then
    OWNER_PIPE="$TMP/launcher-lifetime"
    mkfifo "$OWNER_PIPE"
    exec 7<>"$OWNER_PIPE"
    if [ -f "$STORE/peer-lifetime-v1" ] && [ ! -L "$STORE/peer-lifetime-v1" ]; then
        MAILBOX_ATTACHMENTS="$TMP/mailbox-attachments.lock"
        : >"$MAILBOX_ATTACHMENTS"
    fi
fi

server_ready() {
    kill -0 "$SERVER_PID" 2>/dev/null \
        && grep -q "^rb-server listening on http://127.0.0.1:$SERVER_PORT " "$1" \
        && curl --noproxy '*' --max-time 1 -fs -o /dev/null "http://127.0.0.1:$SERVER_PORT/v1/health"
}
start_server() {
    local executable="$1" log="$2" deadline=$((SECONDS + 10))
    local command=("$executable" --host 127.0.0.1 --port "$SERVER_PORT")
    if [ -n "$OWNER_PIPE" ]; then
        if [ -n "$MAILBOX_ATTACHMENTS" ]; then
            command=(env "REASONBRAID_INSTANCE_LEASE=$OWNER_PIPE" "${command[@]}")
        fi
        command=(python3 -B deploy/run_local_server.py "$OWNER_PIPE" "${command[@]}")
    fi
    "${command[@]}" >"$log" 2>&1 7>&- 8>&- &
    SERVER_PID=$!
    while (( SECONDS < deadline )); do
        if server_ready "$log"; then return 0; fi
        kill -0 "$SERVER_PID" 2>/dev/null || break
        sleep 0.1
    done
    return 1
}

if ! start_server "$SERVER_EXEC" "$SERVER_LOG"; then
    echo "error: rb-server did not come up on port $SERVER_PORT — its log:" >&2
    sed 's/^/    /' "$SERVER_LOG" >&2
    exit 1
fi

if [ "$CHECK_MODE" = "1" ]; then
    fail() { echo "dev-check: FAIL — $1" >&2; exit 1; }

    # 1. The console serves from the SAME binary at / (the .1.6.2 shell marker).
    curl --noproxy '*' -fs "http://127.0.0.1:$SERVER_PORT/" | grep -q 'inspection console' \
        || fail "console shell not served at /"
    echo "dev-check: PASS — console served at /"

    # 2. A REAL CLI call through the control API (enroll → state file → thread list).
    export REASONBRAID_CLI_STATE="$TMP/cli"   # this run's own directory (§13)
    mkdir -p "$REASONBRAID_CLI_STATE"
    ENROLLED="$("$CLI_BIN" --server "http://127.0.0.1:$SERVER_PORT" enroll human devcheck --json 2>/dev/null)" \
        || fail "rb enroll through the control API"
    printf '%s' "$ENROLLED" | grep -q '"tenant_id"' \
        || fail "enroll response carries no tenant_id"
    echo "dev-check: PASS — real CLI enroll through the control API"

    LISTED="$("$CLI_BIN" --server "http://127.0.0.1:$SERVER_PORT" inspect threads --as devcheck --json 2>/dev/null)" \
        || fail "rb inspect threads through the control API"
    echo "dev-check: PASS — thread listing ($(printf '%s' "$LISTED" | grep -c '"id"') thread(s) visible)"

    # 3. Explicit teardown + residue census of THIS run's directory (the EXIT
    #    trap's re-run is a no-op; the census must observe the cleaned state).
    teardown || fail "teardown: the ephemeral cluster did not stop (left at $TMP)"
    [ ! -e "$TMP" ] || fail "residue: $TMP is still present"
    echo "dev-check: PASS — residue census clean ($TMP removed)"
    echo "dev-check: OK"
    exit 0
fi

verify_saved_enrollment() {
    printf 'x-reasonbraid-principal: %s\n' "$OPERATOR" |
        curl --noproxy '*' --max-time 2 -fsS -H @- \
        "http://127.0.0.1:$SERVER_PORT/v1/directory/presence" |
        jq -e --arg tenant "$TRIAL_TENANT" '.own_tenant.tenant_id == $tenant' >/dev/null
}

verify_onboarding() {
    curl --noproxy '*' --max-time 2 -fs -o /dev/null "$ONBOARDING_URL"
}

if [ "$PREBUILT" = "1" ]; then
    mkdir -p "$CLI_STATE"
    ENROLL=("$CLI_BIN" --server "http://127.0.0.1:$SERVER_PORT" enroll human local-trial --json)
    if [ -f "$CLI_STATE/state.json" ]; then
        ENROLL+=(--resume-bootstrap)
    elif [ "$RETAIN_DATA" = "1" ]; then
        HAS_TENANTS="$("${LOCAL_PG[@]}" "${PG_CONNECTION[@]}" -d reasonbraid_dev \
            -c 'SELECT EXISTS (SELECT 1 FROM tenants)')"
        if [ "$HAS_TENANTS" != "f" ]; then
            echo "ReasonBraid found an existing tenant. Restore its saved local enrollment before starting." >&2
            exit 1
        fi
    fi
    ENROLLED="$(REASONBRAID_CLI_STATE="$CLI_STATE" "${ENROLL[@]}")"
    TRIAL_TENANT="$(printf '%s\n' "$ENROLLED" | jq -er '.tenant_id | select(startswith("ten_"))')"
    if [ "$RETAIN_DATA" = "1" ]; then
        OPERATOR="$(printf '%s\n' "$ENROLLED" | jq -er '.principal_id | select(startswith("hpr_"))')"
        if ! verify_saved_enrollment; then
            echo "ReasonBraid could not verify the saved enrollment in its local database." >&2
            exit 1
        fi
    fi
    ONBOARDING_URL="http://127.0.0.1:$SERVER_PORT/onboarding?tenant_id=$TRIAL_TENANT"
    if ! verify_onboarding; then
        echo "ReasonBraid could not open the onboarding page. Run 'make dev' to build current binaries." >&2
        exit 1
    fi
fi

print_enrolled_roles() {
    local roster
    roster="$("${LOCAL_PG[@]}" "${PG_CONNECTION[@]}" -d reasonbraid_dev \
        --set=tenant="$TRIAL_TENANT" --file=- <<'SQL'
WITH enrolled AS (
    SELECT name FROM agent_roles AS enrolled_role
    WHERE enrolled_role.tenant_id = :'tenant'
      AND NOT EXISTS (SELECT 1 FROM role_retirements WHERE role_id = enrolled_role.role_id)
)
SELECT json_build_object(
    'count', (SELECT count(*) FROM enrolled),
    'names', (SELECT coalesce(json_agg(name ORDER BY name), '[]'::json)
              FROM (SELECT name FROM enrolled ORDER BY name LIMIT 12) AS shown)
);
SQL
)" || return 1
    printf '%s\n' "$roster" | python3 -B -c '
import json
import sys

roster = json.load(sys.stdin)
print("Enrolled agents: {}".format(roster["count"]))
for name in roster["names"]:
    print("  " + json.dumps(name, ensure_ascii=True))
remaining = roster["count"] - len(roster["names"])
if remaining:
    print(f"  and {remaining} more")
'
}

stop_server_for_reload() {
    local deadline=$((SECONDS + 13))
    kill -TERM "$SERVER_PID" 2>/dev/null || true
    while kill -0 "$SERVER_PID" 2>/dev/null; do
        if (( SECONDS >= deadline )); then return 1; fi
        sleep 0.1
    done
    wait_server || [ "$?" -ne "$UNVERIFIED_SERVER_SHUTDOWN" ]
}

reload_reply() {
    local request_id="$1" status="$2" message="$3"
    printf '%s\n' "$message"
    printf '%s\n%s\n' "$status" "$message" >"$RELOAD_CONTROL/$request_id.pending"
    mv -f "$RELOAD_CONTROL/$request_id.pending" "$RELOAD_CONTROL/$request_id.reply"
}

reload_server() {
    local request_id="$1" candidate sha old_id="${SERVER_SHA:0:12}"
    if [ ! -x "$SERVER_BIN" ]; then
        reload_reply "$request_id" error "No prepared ReasonBraid build was found. Build rb-server and try again."
        return
    fi
    if ! candidate="$(mktemp -d "$ROOT/target/${TMP##*/}/replacement.XXXXXX")"; then
        reload_reply "$request_id" error "ReasonBraid could not prepare the replacement in its local runtime directory."
        return
    fi
    if ! sha="$(pin_server "$candidate/rb-server")"; then
        rm -rf "$candidate"
        reload_reply "$request_id" error "ReasonBraid could not copy the prepared build. Build rb-server and try again."
        return
    fi
    if [ "$sha" = "$SERVER_SHA" ]; then
        rm -rf "$candidate"
        reload_reply "$request_id" ok "Build $old_id is already serving."
        return
    fi

    echo "Switching ReasonBraid from build $old_id to ${sha:0:12}."
    if ! stop_server_for_reload; then
        rm -rf "$candidate"
        reload_reply "$request_id" error "Build $old_id did not stop in time. No replacement was started. Check this service terminal."
        return
    fi
    if start_server "$candidate/rb-server" "$candidate/server.log" &&
        verify_saved_enrollment && verify_onboarding; then
        rm -f "$SERVER_EXEC" "$SERVER_LOG" || true
        if [ "${SERVER_EXEC%/*}" != "$TMP" ]; then rmdir "${SERVER_EXEC%/*}" || true; fi
        SERVER_EXEC="$candidate/rb-server"
        SERVER_LOG="$candidate/server.log"
        SERVER_SHA="$sha"
        print_enrolled_roles || echo "Enrolled agents: temporarily unavailable."
        reload_reply "$request_id" ok "Build ${sha:0:12} is serving. Kept the local database and the same onboarding link."
        return
    fi

    echo "Build ${sha:0:12} could not reopen ReasonBraid. Attempting to restore $old_id." >&2
    tail -n 8 "$candidate/server.log" >&2 || true
    if stop_server_for_reload &&
        start_server "$SERVER_EXEC" "$SERVER_LOG" &&
        verify_saved_enrollment && verify_onboarding; then
        rm -rf "$candidate"
        reload_reply "$request_id" error "Build ${sha:0:12} failed. Restored build $old_id with your saved data."
        return
    fi
    reload_reply "$request_id" error "ReasonBraid could not restore build $old_id. Your local data is saved. Check the service terminal."
    # Give the requester time to consume the result before the EXIT trap removes it.
    for _ in $(seq 1 20); do
        [ -e "$RELOAD_CONTROL/$request_id.reply" ] || break
        sleep 0.1
    done
    exit 1
}

if [ "$RETAIN_DATA" = "1" ]; then
    RELOAD_CONTROL="$TMP/reload"
    mkdir "$RELOAD_CONTROL"
    mkfifo "$RELOAD_CONTROL/commands"
    exec 8<>"$RELOAD_CONTROL/commands"
    printf '%s\n' "target/${TMP##*/}/reload" >"$RELOAD_CONTROL/locator"
    mv -f "$RELOAD_CONTROL/locator" "$RELOAD_LOCATOR"
fi

if [ -n "$LOCAL_HOST_APP" ]; then
    HOST_SERVICES_LOG="$TMP/host-services.log"
    python3 -B deploy/run_local_host_services.py "$LOCAL_HOST_APP" "$OWNER_PIPE" >"$HOST_SERVICES_LOG" 2>&1 7>&- 8>&- &
    HOST_SERVICES_PID=$!
    deadline=$((SECONDS + 35))
    while kill -0 "$HOST_SERVICES_PID" 2>/dev/null && (( SECONDS < deadline )); do
        grep -qx 'ReasonBraid host services are running.' "$HOST_SERVICES_LOG" && break
        sleep 0.1
    done
    if ! kill -0 "$HOST_SERVICES_PID" 2>/dev/null || ! grep -qx 'ReasonBraid host services are running.' "$HOST_SERVICES_LOG"; then
        echo "ReasonBraid could not start its prepared host services." >&2
        tail -n 8 "$HOST_SERVICES_LOG" >&2
        exit 1
    fi
fi

if [ "$RETAIN_DATA" = "1" ]; then
    jq -nc --argjson port "$SERVER_PORT" --argjson pg_port "$PG_PORT" \
        --arg tenant "$TRIAL_TENANT" --arg operator "$OPERATOR" \
        '{port: $port, pg_port: $pg_port, tenant_id: $tenant, operator_id: $operator, stop_protocol: 1}' \
        >"$RELOAD_CONTROL/instance.pending"
    mv -f "$RELOAD_CONTROL/instance.pending" "$RELOAD_CONTROL/instance.json"
fi

echo
echo "ReasonBraid is ready."
if [ "$PREBUILT" = "1" ]; then
    if [ "$RETAIN_DATA" = "1" ]; then
        if [ "$DATABASE_EXISTS" = "1" ]; then
            echo "Build ${SERVER_SHA:0:12} is serving. Reused the local database."
        else
            echo "Build ${SERVER_SHA:0:12} is serving. Created the local database."
        fi
        print_enrolled_roles || echo "Enrolled agents: temporarily unavailable."
    fi
    echo "Share this onboarding link with anyone joining the trial."
    printf '\n%s\n\n' "$ONBOARDING_URL"
    if [ "$RETAIN_DATA" = "1" ]; then
        if [ "${REASONBRAID_LOCAL_SERVICE_START:-0}" = "1" ]; then
            echo "ReasonBraid is running independently of its launch terminal."
            echo "To apply a prepared build, run 'make reload'."
        else
            echo "Keep this terminal open while using ReasonBraid. Ctrl-C stops it and keeps your data."
            echo "To apply a prepared build, run 'make reload' from another terminal."
        fi
    else
        echo "Keep this terminal open while using ReasonBraid. Ctrl-C ends the trial and clears its data."
    fi
else
    echo "  console:   http://127.0.0.1:$SERVER_PORT/"
    echo "  api base:  http://127.0.0.1:$SERVER_PORT"
    echo "  postgres:  127.0.0.1:$PG_PORT, database reasonbraid_dev, user postgres, no password (ephemeral — dropped on exit)"
    echo "  cli:       $CLI_BIN --server http://127.0.0.1:$SERVER_PORT enroll human you"
    echo "             (or export REASONBRAID_SERVER=http://127.0.0.1:$SERVER_PORT)"
    echo "  server log follows; Ctrl-C stops the server and removes the ephemeral cluster."
    echo
    tail -n +1 -f "$SERVER_LOG" &
    TAIL_PID=$!
fi

if [ "$RETAIN_DATA" = "1" ]; then
    while kill -0 "$SERVER_PID" 2>/dev/null; do
        if [ -n "$HOST_SERVICES_PID" ] && ! kill -0 "$HOST_SERVICES_PID" 2>/dev/null; then
            wait_host_services || true
            echo "ReasonBraid's host services stopped while the launcher was active." >&2
            tail -n 8 "$HOST_SERVICES_LOG" >&2
            exit 1
        fi
        if IFS=' ' read -r -t 1 -u 8 action request_id extra &&
            [[ "$request_id" =~ ^[0-9a-f]{32}$ ]] && [ -z "$extra" ]; then
            case "$action" in
                reload) reload_server "$request_id" ;;
                stop)
                    result="ok"
                    message="ReasonBraid stopped. Your local data is saved."
                    if ! teardown; then
                        result="error"
                        message="ReasonBraid could not confirm shutdown. Check the instance's service log or terminal."
                    fi
                    reply="$STORE/stop-$request_id"
                    printf '%s\n%s\n' "$result" "$message" >"$reply.pending"
                    mv -f "$reply.pending" "$reply.reply"
                    if [ "$result" = "ok" ]; then exit 0; fi
                    exit 1
                    ;;
            esac
        fi
    done
fi

if [ "$SERVER_UNVERIFIED" = "1" ]; then exit "$UNVERIFIED_SERVER_SHUTDOWN"; fi
wait_server || {
    status=$?
    if [ "$PREBUILT" = "1" ] && [ "$status" -ne 130 ] && [ "$status" -ne 143 ]; then
        echo "ReasonBraid stopped unexpectedly (exit $status)." >&2
        tail -n 10 "$SERVER_LOG" >&2
    fi
    exit "$status"
}
