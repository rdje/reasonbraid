#!/usr/bin/env python3
"""Inspect retained instances owned by this ReasonBraid checkout."""

import argparse
from datetime import datetime, timezone
import fcntl
import http.client
import json
import os
from pathlib import Path
import re
import stat

from request_local_reload import ROOT, reload_control, require_local_directory, require_private


PORT_NAME = re.compile(r"[1-9][0-9]{0,4}")
ID_SUFFIX = r"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}"
TENANT_ID = re.compile(f"ten_{ID_SUFFIX}")
OPERATOR_ID = re.compile(f"hpr_{ID_SUFFIX}")
PRESENCE_LIMIT = 256 * 1024


def has_owner(store: Path) -> bool:
    lock = store / "start.lock"
    require_private(lock, stat.S_ISREG)
    fd = os.open(lock, os.O_RDONLY | os.O_NOFOLLOW)
    try:
        # The retained launcher holds an exclusive lock for its whole run.
        fcntl.flock(fd, fcntl.LOCK_SH | fcntl.LOCK_NB)
    except BlockingIOError:
        return True
    finally:
        os.close(fd)
    return False


def serves_tenant(port: int, operator: str, tenant: str) -> bool:
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=1)
    try:
        connection.request("GET", "/v1/directory/presence",
                           headers={"x-reasonbraid-principal": operator})
        response = connection.getresponse()
        if response.status != 200:
            return False
        body = response.read(PRESENCE_LIMIT + 1)
        if len(body) > PRESENCE_LIMIT:
            return False
        presence = json.loads(body)
        if not isinstance(presence, dict):
            return False
        own_tenant = presence.get("own_tenant")
        return isinstance(own_tenant, dict) and own_tenant.get("tenant_id") == tenant
    except (OSError, http.client.HTTPException, ValueError):
        return False
    finally:
        connection.close()


def serving_instance(store: Path) -> dict | None:
    port = int(store.name)
    try:
        require_private(store, stat.S_ISDIR)
        if not has_owner(store):
            return None
        control = reload_control(store.name)
        path = control / "instance.json"
        require_private(path, stat.S_ISREG)
        with path.open("rb") as record:
            instance = json.loads(record.read(2048))
        if not isinstance(instance, dict) or instance.get("port") != port:
            return None
        pg_port = instance.get("pg_port")
        tenant = instance.get("tenant_id")
        operator = instance.get("operator_id")
        if (type(pg_port) is not int or not 1 <= pg_port <= 65535 or port == pg_port
                or not isinstance(tenant, str) or not TENANT_ID.fullmatch(tenant)
                or not isinstance(operator, str) or not OPERATOR_ID.fullmatch(operator)):
            return None
        if not serves_tenant(port, operator, tenant) or reload_control(store.name) != control:
            return None
        if not has_owner(store):
            return None
    except (OSError, ValueError):
        return None
    server = f"http://127.0.0.1:{port}"
    return {
        "server": server,
        "port": port,
        "pg_port": pg_port,
        "tenant_id": tenant,
        "onboarding_url": f"{server}/onboarding?tenant_id={tenant}",
    }


def local_instances() -> list[dict]:
    storage = ROOT / ".project-data/reasonbraid-local"
    try:
        require_local_directory(storage)
        require_private(storage, stat.S_ISDIR)
    except FileNotFoundError:
        return []
    records = []
    for store in storage.iterdir():
        if PORT_NAME.fullmatch(store.name) and int(store.name) <= 65535:
            if instance := serving_instance(store):
                records.append(instance)
    return sorted(records, key=lambda instance: instance["port"])


def local_instance_status(port: int) -> dict | None:
    store = ROOT / ".project-data" / "reasonbraid-local" / str(port)
    try:
        require_local_directory(store)
        require_private(store, stat.S_ISDIR)
        instance = serving_instance(store)
        if instance is not None:
            state = "serving"
        elif has_owner(store):
            state = "unavailable"
        else:
            state = "inactive"
    except FileNotFoundError:
        return None
    observed_at = datetime.now(timezone.utc).isoformat(timespec="seconds")
    return {"port": port, "state": state, "observed_at": observed_at, "instance": instance}


def print_instance(instance: dict) -> None:
    print(f"{instance['server']}  tenant {instance['tenant_id']}")
    print(f"  Onboarding {instance['onboarding_url']}")
    print(f"  PostgreSQL port {instance['pg_port']}")


def print_status(status: dict) -> None:
    port = status["port"]
    if status["instance"] is not None:
        print(f"ReasonBraid on port {port} is serving.")
        print_instance(status["instance"])
    elif status["state"] == "unavailable":
        print(f"The ReasonBraid launcher on port {port} is active. The server could not be verified.")
    else:
        print(f"The retained ReasonBraid instance on port {port} has no active launcher.")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json", action="store_true", help="print the instance records as JSON")
    parser.add_argument("--status", metavar="PORT", type=int, help="inspect one retained instance")
    args = parser.parse_args()
    if args.status is not None:
        if not 1 <= args.status <= 65535:
            parser.error("the local ReasonBraid port must be between 1 and 65535")
        try:
            status = local_instance_status(args.status)
        except (OSError, ValueError) as error:
            parser.exit(1, f"Could not inspect local ReasonBraid instance. {error}\n")
        if status is None:
            parser.exit(1, f"No retained ReasonBraid instance on port {args.status}.\n")
        if args.json:
            print(json.dumps(status))
        else:
            print_status(status)
        return 0
    try:
        instances = local_instances()
    except (OSError, ValueError) as error:
        parser.exit(1, f"Could not inspect local ReasonBraid instances. {error}\n")
    if args.json:
        print(json.dumps({"instances": instances}))
    elif not instances:
        print("No local ReasonBraid instances are currently serving.")
    else:
        for instance in instances:
            print_instance(instance)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
