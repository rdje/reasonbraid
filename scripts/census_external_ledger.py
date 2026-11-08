#!/usr/bin/env python3
"""Census the ROADMAP §7.4 external dependency ledger.

`SIGNOFF-REPAIR.6.8.2`. §7.4 says the ledger records the named fields for
every protocol, SDK, CLI, provider and harness, that *CI warns on expired
checks*, and that *release gates require fresh records for exposed compatibility
profiles*.

🔴 **Nothing read the file.** `grep -rln "external-ledger" scripts/ .github/
Makefile deploy/` returned nothing: the warning §7.4 advertises did not exist,
the release gate's freshness requirement had no implementation, and the ledger's
own header described both as though they ran.

    python3 -B scripts/census_external_ledger.py             # the census
    python3 -B scripts/census_external_ledger.py --check     # the gate: shape only
    python3 -B scripts/census_external_ledger.py --stale     # the §7.4 warning
    python3 -B scripts/census_external_ledger.py --triggers  # the mechanical triggers
    python3 -B scripts/census_external_ledger.py --json
    python3 -B scripts/census_external_ledger.py --self-test

⛔ **`--check` GATES SHAPE AND NEVER AGE, and the reason is `SIGNOFF-REPAIR.11.6`:
derive a number, never choose one.** §7.4 says CI *warns* on an expired check and
gives no horizon; inventing "30 days" here would be a threshold nobody derived,
enforced forever. So staleness is REPORTED with each row's age and the horizon is
left undecided — owned, not guessed.

⛔ **IT PARSES THIS FILE'S SHAPE, NOT YAML, and says so rather than implying
generality.** `pyyaml` is not a dependency of this repository and adding one to
read a file the project writes by hand would be the wrong trade. The parser
handles what the ledger is: a `entries:` list whose members start at `  - name:`
and whose fields are either a scalar, a `[]`, a block scalar (`>-`) or a
`  - ` list. ⚠️ A field spelled any other way reads as ABSENT, which fails
`--check` loudly rather than passing quietly — the safe direction.
"""

from __future__ import annotations

import contextlib
import datetime as dt
import io
import json
import re
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LEDGER = Path("docs/dependencies/external-ledger.yaml")
VENDOR = Path(".project-data/cargo/registry/src")
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"

# ⛔ The §7.4 field names, plus the two the ledger's own header documents as
# additions (`kind`, `baseline`). Quoted from the roadmap, not paraphrased.
REQUIRED = [
    "name", "owner", "source_url", "checked_at",
    "tested_versions", "protocol_versions", "license",
    "supported_features", "transports", "auth_modes",
    "known_semantic_losses", "conformance_results",
    "security_notes", "upgrade_policy", "revalidation_trigger",
]
DOCUMENTED_ADDITIONS = ["kind", "baseline"]


def entries(text: str) -> list[dict[str, object]]:
    """Split the ledger into entries and read each field.

    A field's value is one of: a scalar, an empty list `[]`, a block scalar
    (`>-`), or a `  - ` item list. Anything else is not represented, which makes
    it read as absent.
    """
    blocks = re.split(r"^  - name:", text, flags=re.M)[1:]
    out: list[dict[str, object]] = []
    for block in blocks:
        block = "  - name:" + block
        fields: dict[str, object] = {}
        lines = block.splitlines()
        for i, line in enumerate(lines):
            m = re.match(r"^\s+-?\s*([a-z_]+):\s*(.*)$", line)
            if not m:
                continue
            key, rest = m.group(1), m.group(2)
            if key not in REQUIRED + DOCUMENTED_ADDITIONS:
                continue
            rest = re.sub(r"\s+#.*$", "", rest).strip()
            if rest == "[]":
                fields[key] = []
            elif rest in (">-", "|", ">"):
                body = []
                for nxt in lines[i + 1:]:
                    if re.match(r"^\s+[a-z_]+:", nxt) or nxt.startswith("  - name:"):
                        break
                    body.append(nxt.strip())
                fields[key] = " ".join(b for b in body if b)
            elif rest:
                fields[key] = rest.strip('"')
            else:
                items = []
                for nxt in lines[i + 1:]:
                    if re.match(r"^\s{4,}- ", nxt):
                        items.append(re.sub(r"\s+#.*$", "", nxt.strip()[2:]).strip().strip('"'))
                    elif nxt.strip():
                        break
                fields[key] = items
        out.append(fields)
    return out


LOCK_CITED = re.compile(r"^([A-Za-z0-9_-]+)\s+([0-9][0-9A-Za-z.+-]*)\s*\(Cargo\.lock\)")


def lock_versions(text: str) -> dict[str, list[str]]:
    """Every package version `Cargo.lock` resolves."""
    out: dict[str, list[str]] = {}
    for m in re.finditer(r'^\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"', text, re.M):
        out.setdefault(m.group(1), []).append(m.group(2))
    return out


def lock_drift(rows: list[dict[str, object]], lock: dict[str, list[str]]) -> list[str]:
    """A `tested_versions` entry that CITES `Cargo.lock` must agree with it.

    🔴 **FOUND BY HAND FIRST, WHICH IS WHY IT IS MECHANISED.** The
    workload-identity row recorded `rustls 0.23.43 (Cargo.lock)` while the lock
    had moved to `0.23.45`. A version claim whose own stated source is a file in
    this repository, disagreeing with that file, is unambiguously wrong — and it
    is the shape `docs/knowledge/a-metric-scoped-to-one-record-ages-silently.md`
    names: a number with a producer nobody re-runs.

    ⚠️ Only entries carrying the `(Cargo.lock)` marker are checked, and that is
    deliberate: the marker is what makes the claim checkable against a named
    source. An entry without it claims something looser and is not graded here.
    """
    out: list[str] = []
    for row in rows:
        name = str(row.get("name", "?"))
        for entry in row.get("tested_versions", []) or []:
            m = LOCK_CITED.match(str(entry))
            if not m:
                continue
            crate, claimed = m.group(1), m.group(2)
            resolved = lock.get(crate)
            if resolved is None:
                out.append(f"`{name}`: cites `{crate} {claimed} (Cargo.lock)` and the lock has no such package")
            elif claimed not in resolved:
                out.append(
                    f"`{name}`: cites `{crate} {claimed} (Cargo.lock)` and the lock resolves "
                    f"{resolved} — the row's own source has moved"
                )
    return out


def shape_breaches(rows: list[dict[str, object]]) -> list[str]:
    """§7.4's SHAPE, and nothing about time."""
    out: list[str] = []
    if not rows:
        out.append("the ledger carries no entries")
    for row in rows:
        name = str(row.get("name", "<unnamed>"))
        for field in REQUIRED:
            if field not in row:
                out.append(f"`{name}`: §7.4 names `{field}` and the entry has no such field")
        checked = str(row.get("checked_at", ""))
        if checked and not re.fullmatch(r"\d{4}-\d{2}-\d{2}", checked):
            out.append(f"`{name}`: checked_at `{checked}` is not an ISO date")
    return out


def ages(rows: list[dict[str, object]], today: dt.date) -> list[tuple[str, str, int]]:
    out = []
    for row in rows:
        checked = str(row.get("checked_at", ""))
        try:
            when = dt.date.fromisoformat(checked)
        except ValueError:
            continue
        out.append((str(row.get("name", "?")), checked, (today - when).days))
    return sorted(out, key=lambda r: -r[2])


def crate_requirement(manifest_text: str, crate: str) -> str | None:
    """One crate's requirement on `crate`, in ANY of cargo's spellings.

    🔴 **A REGEX GOT THIS WRONG AND THE ERROR WAS THE DANGEROUS DIRECTION.** The
    first version matched `base64 = "0.23"` and `base64 = { version = … }` and
    missed `[dependencies.base64]` with `version` on the next line — which is how
    `rmcp 3.2.0` declares it. It therefore found NOTHING, and the caller read
    "nothing" as "one requirement remains" and announced that the block had
    LIFTED. `tomllib` handles every form cargo accepts, and the caller no longer
    has a branch that an empty result can reach.
    """
    try:
        data = tomllib.loads(manifest_text)
    except Exception:
        return None
    for table in ("dependencies", "build-dependencies"):
        dep = data.get(table, {}).get(crate)
        if dep is None:
            continue
        req = dep if isinstance(dep, str) else dep.get("version") if isinstance(dep, dict) else None
        if isinstance(req, str) and req:
            return req
    return None


class TriggerUnavailable(ValueError):
    """Selected declarations are missing or cannot support this observation."""


def selected_requirement(path: Path, label: str, name: str, version: str | None) -> str:
    """Read one public manifest; absence is never a convergence observation."""
    try:
        text = path.read_text(encoding="utf-8")
        data = tomllib.loads(text)
        package = data.get("package", {})
        if package.get("name") != name or (version is not None and package.get("version") != version):
            raise TriggerUnavailable(f"selected manifest identity mismatch: {label}")
        requirement = crate_requirement(text, "base64")
    except (OSError, UnicodeError, tomllib.TOMLDecodeError, AttributeError, TypeError) as error:
        raise TriggerUnavailable(f"selected manifest unavailable or invalid: {label}") from error
    # This trigger observes the known zero-major declaration lines. More general
    # ranges or a changed declaration need revalidation, not an invented solver.
    match = re.fullmatch(r"[\^~=]?\s*(0\.\d+)(?:\.\d+)?", requirement or "")
    if match is None:
        raise TriggerUnavailable(f"missing or unsupported base64 declaration: {label}")
    return match.group(1)


def base64_split(root: Path) -> dict[str, list[str]]:
    """Observe the known direct SDK/server declaration pair, not a feature graph.

    Cargo.lock selects the SDK. Other cache contents cannot establish either
    presence or convergence. No dependency graph is resolved or fetched here.
    """
    try:
        packages = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf-8")).get("package", [])
        locked = [package for package in packages if package.get("name") == "rmcp"]
    except (OSError, UnicodeError, tomllib.TOMLDecodeError, AttributeError, TypeError) as error:
        raise TriggerUnavailable("Cargo.lock unavailable or invalid") from error
    if (len(locked) != 1 or not isinstance(locked[0].get("version"), str)
            or locked[0].get("source") != CRATES_IO):
        raise TriggerUnavailable("one crates.io-pinned rmcp package is required in Cargo.lock")
    version = locked[0]["version"]
    # A lock version is data, never a glob/path selector supplied by a manifest.
    if re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+(?:[-+][A-Za-z0-9.+-]+)?", version) is None:
        raise TriggerUnavailable("unsupported locked rmcp version")
    try:
        manifests = list((root / VENDOR).glob(f"index.crates.io-*/rmcp-{version}/Cargo.toml"))
    except OSError as error:
        raise TriggerUnavailable("cached registry unavailable") from error
    if len(manifests) != 1:
        raise TriggerUnavailable(f"one canonical cached manifest for locked rmcp {version} is required")
    inputs = [(manifests[0], f"rmcp {version}", "rmcp", version),
              (root / "crates/reasonbraid-server/Cargo.toml", "reasonbraid-server",
               "reasonbraid-server", None)]
    requirements: dict[str, list[str]] = {}
    for path, label, name, expected in inputs:
        line = selected_requirement(path, label, name, expected)
        requirements.setdefault(line, []).append(label)
    return requirements


def report(rows, today) -> int:
    print(f"external dependency ledger — {len(rows)} entr(ies), ROADMAP §7.4")
    print()
    for name, checked, age in ages(rows, today):
        print(f"  {name[:56]:<58} checked_at {checked}  ({age} days)")
    print()
    empty = [(str(r.get("name", "?")), f) for r in rows for f in REQUIRED
             if isinstance(r.get(f), list) and not r[f]]
    unver = [str(r.get("name", "?")) for r in rows if r.get("license") == "unverified"]
    print(f"  fields still empty: {len(empty)}")
    for name, field in empty:
        print(f"      {name[:44]:<46} {field}")
    print(f"  licenses still `unverified`: {unver or 'none'}")
    print()
    lock = lock_versions((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    bad = shape_breaches(rows) + lock_drift(rows, lock)
    print("  shape + lock agreement:", "complete" if not bad else f"{len(bad)} breach(es)")
    for b in bad:
        print(f"      {b}")
    print()
    print("  --stale reports the ages alone; --triggers evaluates the mechanical triggers.")
    return 0


def triggers(root: Path) -> int:
    """Evaluate the triggers a machine CAN evaluate."""
    print("mechanical revalidation triggers")
    print()
    print("  MCP / rmcp — the Streamable-HTTP block (SIGNOFF-REPAIR.6.6):")
    try:
        split = base64_split(root)
    except TriggerUnavailable as error:
        print(f"      UNKNOWN: {error}")
        print("      No declaration-split verdict; prepare locked sources and revalidate.")
        return 2
    for major in sorted(split):
        who = sorted(set(split[major]))
        print(f"      base64 declaration line {major}: {who}")
    # Retain a defensive empty-result guard in addition to selected-input
    # coverage. Neither missing declarations nor cache-wide counts establish
    # convergence, and convergence itself is only a revalidation candidate.
    if not split:
        print("      🔴 INSTRUMENT FAILURE: no base64 requirement found at all.")
        print(f"         Expected the vendored registry under {VENDOR}. This is not a")
        print("         verdict about the split — it is this check unable to answer.")
        return 2
    if len(split) == 1:
        print("      FIRED: selected direct declaration lines converge; revalidate the SDK/profile.")
    else:
        print("      not fired: the selected direct declaration lines still differ.")
    print("      This is no feature-graph/compatibility verdict or permission to enable HTTP.")
    return 0


def self_test() -> int:
    arms: list[tuple[str, bool]] = []
    good = (
        'entries:\n'
        '  - name: "X"\n'
        '    kind: "sdk"\n'
        '    owner: "o"\n'
        '    source_url: "u"\n'
        '    checked_at: "2026-09-20"\n'
        '    tested_versions:\n'
        '      - "v 1.0"\n'
        '    protocol_versions: []\n'
        '    license: "MIT"\n'
        '    supported_features: []\n'
        '    transports: []\n'
        '    auth_modes: []\n'
        '    known_semantic_losses: []\n'
        '    conformance_results: []\n'
        '    security_notes: []\n'
        '    upgrade_policy: "p"\n'
        '    revalidation_trigger: >-\n'
        '      a release\n'
        '    baseline: "b"\n'
    )
    rows = entries(good)
    arms.append(("a complete entry parses", len(rows) == 1))
    # 1 the SILENT case first — without it every arm below passes against a
    #   predicate that always breaches.
    arms.append(("a complete entry has no shape breach", shape_breaches(rows) == []))
    # 2 a MISSING §7.4 field is refused by name
    missing = entries(good.replace('    license: "MIT"\n', ""))
    got = shape_breaches(missing)
    arms.append(("a missing §7.4 field is refused by name", any("license" in b for b in got)))
    # 3 ⛔ AN EMPTY LIST IS NOT A MISSING FIELD. `[]` means "not yet pinned", which
    #   the ledger's own header defines; gating on it would demand invention.
    arms.append(("an empty list is present, not missing", rows[0]["protocol_versions"] == []))
    # 4 a block scalar is read as its text, not dropped
    arms.append(("a block scalar parses", rows[0]["revalidation_trigger"] == "a release"))
    # 5 an item list parses, and the inline comment is stripped
    listed = entries(good.replace('      - "v 1.0"\n', '      - "v 1.0"   # a note\n'))
    arms.append(("a list item drops its inline comment", listed[0]["tested_versions"] == ["v 1.0"]))
    # 6 a malformed date is refused — the field exists, so only the shape check sees it
    bad = entries(good.replace('"2026-09-20"', '"soon"'))
    arms.append(("a non-ISO checked_at is refused", any("ISO" in b for b in shape_breaches(bad))))
    # 7 ages are computed from the row, not from a stored number
    arms.append(("an age is derived", ages(rows, dt.date(2026, 9, 30))[0][2] == 10))
    # 8 ⛔ AGE IS NEVER A BREACH. §7.4 says CI WARNS; a horizon nobody derived
    #   must not block, and this arm is what stops one being added quietly.
    old = entries(good.replace('"2026-09-20"', '"2020-01-01"'))
    arms.append(("a very old row is NOT a shape breach", shape_breaches(old) == []))
    # 9 ⛔ THE TRIGGER'S PARSER, in every spelling cargo accepts. A regex that
    #   handled two of the three announced that the upstream block had LIFTED.
    arms.append(("an inline string requirement parses",
                 crate_requirement('[dependencies]\nbase64 = "0.22"\n', "base64") == "0.22"))
    arms.append(("an inline table requirement parses",
                 crate_requirement('[dependencies]\nbase64 = { version = "0.22", optional = true }\n', "base64") == "0.22"))
    arms.append(("a SEPARATE dependency table parses — the form that was missed",
                 crate_requirement('[dependencies.base64]\nversion = "0.23"\noptional = true\n', "base64") == "0.23"))
    # 10 and the negative side: a manifest that does not depend on it says so,
    #    so arm 9 is not passing against a function that returns something always.
    arms.append(("a manifest without the crate returns None",
                 crate_requirement('[dependencies]\nserde = "1"\n', "base64") is None))
    arms.append(("a numeric version is not a Cargo requirement",
                 crate_requirement('[dependencies.base64]\nversion = 0.22\n', "base64") is None))
    # Controlled complete and incomplete inputs grade the instrument. A live
    # cache's state is an observation, never a requirement that convergence fail.
    scratch_parent = ROOT / "target"
    scratch_parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=scratch_parent) as empty, contextlib.redirect_stdout(io.StringIO()):
        absent = triggers(Path(empty))
    arms.append(("an absent vendored tree is an instrument failure, not a verdict", absent == 2))
    with tempfile.TemporaryDirectory(dir=scratch_parent) as scratch:
        root = Path(scratch)
        (root / "Cargo.lock").write_text(
            f'[[package]]\nname="rmcp"\nversion="3.2.0"\nsource="{CRATES_IO}"\n',
        )

        def manifest(path, name, version, requirement):
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(f'[package]\nname="{name}"\nversion="{version}"\n'
                            f'[dependencies.base64]\nversion="{requirement}"\n')

        def observation():
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                status = triggers(root)
            return status, output.getvalue()

        sdk = root / VENDOR / "index.crates.io-fixture" / "rmcp-3.2.0" / "Cargo.toml"
        server = root / "crates/reasonbraid-server/Cargo.toml"
        manifest(sdk, "rmcp", "3.2.0", "0.23")
        manifest(server, "reasonbraid-server", "0.1.0", "0.22")
        status, text = observation()
        arms.append(("complete selected declarations report their differing lines",
                     status == 0 and set(base64_split(root)) == {"0.22", "0.23"}
                     and "not fired" in text))
        manifest(root / VENDOR / "index.crates.io-fixture/unrelated-1.0.0/Cargo.toml", "unrelated", "1.0.0", "0.24")
        manifest(root / VENDOR / "index.crates.io-fixture/rmcp-0.1.0/Cargo.toml", "rmcp", "0.1.0", "0.24")
        arms.append(("unrelated and old SDK cache entries do not enter the selected inventory",
                     set(base64_split(root)) == {"0.22", "0.23"}))
        sdk.unlink()
        status, text = observation()
        arms.append(("a partial cache without the locked SDK cannot announce convergence",
                     status == 2 and "FIRED" not in text))
        manifest(sdk, "rmcp", "3.2.0", "0.22")
        status, text = observation()
        arms.append(("matching selected lines request revalidation despite unrelated cache",
                     status == 0 and "FIRED" in text and len(base64_split(root)) == 1
                     and "no feature-graph/compatibility verdict" in text
                     and "ordinary feature" not in text))
        second = root / VENDOR / "index.crates.io-other/rmcp-3.2.0/Cargo.toml"
        manifest(second, "rmcp", "3.2.0", "0.22")
        arms.append(("ambiguous cached SDK identities are unknown", observation()[0] == 2))
        second.unlink()
        manifest(sdk, "rmcp", "0.1.0", "0.22")
        arms.append(("a selected directory with the wrong package identity is unknown",
                     observation()[0] == 2))
        manifest(sdk, "rmcp", "3.2.0", ">=0.22")
        arms.append(("unsupported requirement ranges are unknown", observation()[0] == 2))
        manifest(sdk, "rmcp", "3.2.0", "0.22")
        server.unlink()
        arms.append(("a missing owned server declaration is unknown", observation()[0] == 2))
        manifest(server, "reasonbraid-server", "0.1.0", "0.22")
        sdk.unlink()
        manifest(root / VENDOR / "foreign/rmcp-3.2.0/Cargo.toml", "rmcp", "3.2.0", "0.22")
        arms.append(("a foreign registry cache cannot supply the selected SDK", observation()[0] == 2))
        manifest(sdk, "rmcp", "3.2.0", "0.22")
        lock = (root / "Cargo.lock").read_text()
        (root / "Cargo.lock").write_text(lock.replace(CRATES_IO, "registry+fixture"))
        arms.append(("an unsupported locked registry is unknown", observation()[0] == 2))
        (root / "Cargo.lock").write_text(lock.replace('version="3.2.0"', 'version="../outside"'))
        arms.append(("a locked version cannot select a path or glob", observation()[0] == 2))
        (root / "Cargo.lock").write_text(lock)
        sdk.write_text("not valid TOML")
        arms.append(("a malformed selected manifest is unknown", observation()[0] == 2))
    try:
        observed = sorted(base64_split(ROOT))
        print(f"self-test NOTE: live selected declaration lines {observed}; not a feature verdict")
    except TriggerUnavailable as error:
        print(f"self-test NOTE: live selected declarations unavailable: {error}; not graded")
    # 12 ⛔ THE LOCK-DRIFT ARM, from a defect found by hand: a row cited
    #    `rustls 0.23.43 (Cargo.lock)` while the lock resolved 0.23.45.
    lock = {"rustls": ["0.23.45"]}
    drifted = [{"name": "W", "tested_versions": ["rustls 0.23.43 (Cargo.lock)"]}]
    arms.append(("a version that has drifted from the lock is refused",
                 any("has moved" in b for b in lock_drift(drifted, lock))))
    # 13 ... and the agreeing case is SILENT, so arm 12 is not passing against a
    #    predicate that refuses everything.
    agreed = [{"name": "W", "tested_versions": ["rustls 0.23.45 (Cargo.lock)"]}]
    arms.append(("an agreeing version is silent", lock_drift(agreed, lock) == []))
    # 14 an entry WITHOUT the marker is not graded — the marker is what names the
    #    source the claim is checkable against.
    unmarked = [{"name": "W", "tested_versions": ["rustls 0.23.43"]}]
    arms.append(("an unmarked version is not graded", lock_drift(unmarked, lock) == []))
    # 15 a cited crate the lock does not carry at all is refused
    ghost = [{"name": "W", "tested_versions": ["nosuch 1.0 (Cargo.lock)"]}]
    arms.append(("a cited crate absent from the lock is refused",
                 any("no such package" in b for b in lock_drift(ghost, lock))))
    # 16 the lock parser finds a real package rather than returning empty
    real_lock = lock_versions((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    arms.append(("the real Cargo.lock parses", "rmcp" in real_lock and "rustls" in real_lock))
    # 17 and the LIVE ledger agrees with the LIVE lock
    arms.append(("the live ledger agrees with the live lock",
                 lock_drift(entries((ROOT / LEDGER).read_text(encoding="utf-8")), real_lock) == []))
    # 18 the real ledger parses, and every entry it holds is complete
    real = entries((ROOT / LEDGER).read_text(encoding="utf-8"))
    arms.append(("the real ledger parses to >=1 entry", len(real) >= 1))
    arms.append(("the real ledger is shape-complete", shape_breaches(real) == []))

    passed = sum(1 for _, ok in arms if ok)
    for label, ok in arms:
        print(f"  {'PASS' if ok else 'FAIL'}  {label}")
    print(f"census_external_ledger --self-test: {passed}/{len(arms)} controls pass")
    return 0 if passed == len(arms) else 1


def main(argv: list[str]) -> int:
    mode = argv[1] if len(argv) > 1 else ""
    if mode == "--self-test":
        return self_test()
    if mode == "--triggers":
        return triggers(ROOT)
    rows = entries((ROOT / LEDGER).read_text(encoding="utf-8"))
    today = dt.date.today()
    if mode == "--json":
        print(json.dumps({"entries": rows, "ages": ages(rows, today)}, indent=2))
        return 0
    if mode == "--stale":
        for name, checked, age in ages(rows, today):
            print(f"{age:>5} days  {checked}  {name}")
        print("\n⚠️ ROADMAP §7.4 says CI WARNS on an expired check and names no horizon.")
        print("   No threshold is applied here; one would be a number nobody derived.")
        return 0
    if mode == "--check":
        lock = lock_versions((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
        found = shape_breaches(rows) + lock_drift(rows, lock)
        for line in found:
            print(f"EXTERNAL-LEDGER: {line}", file=sys.stderr)
        if found:
            print(
                "  ROADMAP §7.4 names the fields every ledger entry records. An empty list\n"
                "  is a legitimate 'not yet pinned'; an ABSENT field is a record that cannot\n"
                "  be read. Add the field to docs/dependencies/external-ledger.yaml.",
                file=sys.stderr,
            )
            return 1
        return 0
    return report(rows, today)


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
