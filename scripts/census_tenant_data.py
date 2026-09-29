#!/usr/bin/env python3
"""The tenant-data population, derived from the migrations (`PHASE-8.5.4.1`).

ADR-035 makes the export the exit path: one tenant's data leaves as a
digest-pinned bundle and is imported through an ordered ladder. What "one
tenant's data" is has to be derived, not listed: 87 tables, and 39 of them
carry no tenant column. Many of those still BELONG to a tenant through a
foreign key (a node's keys belong to the node, which belongs to the tenant);
some are content several tenants share (an evidence snapshot is stored once
and cited per tenant); the rest are the site's own configuration.

For every migrated table it answers:

    tenant        the table carries a tenant column
    owned         no tenant column, but a foreign-key chain reaches a tenant
                  table; the chain is printed, and the export follows it
    referenced    no chain to a tenant, but a tenant or owned table references
                  it: shared content or site configuration the tenant's rows
                  point at, which the export must CARRY or NAME; each such
                  table needs a verdict in `.doctrine/tenant_data_verdicts.tsv`
    site          nothing tenant-side references it: site configuration,
                  outside every tenant's export

    python3 -B scripts/census_tenant_data.py             # the population
    python3 -B scripts/census_tenant_data.py --check     # refuse a table with no verdict
    python3 -B scripts/census_tenant_data.py --self-test

⚠️ It reads migration text. A reference expressed only in application code
(a column holding another table's id with no FOREIGN KEY) is invisible to it;
the verdict ledger is where such a link is recorded once found.
"""

from __future__ import annotations

import re
import sys
from collections import deque
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import census_get_route_binding as binding  # noqa: E402  (one table and tenant-column reading)

VERDICTS = ROOT / ".doctrine" / "tenant_data_verdicts.tsv"
NAME = r"(?:[a-z_][a-z_0-9]*\.)?([a-z_][a-z_0-9]*)"
REFERENCES = re.compile(r"REFERENCES\s+" + NAME, re.IGNORECASE)
CREATE = re.compile(r"CREATE TABLE(?:\s+IF NOT EXISTS)?\s+" + NAME + r"\s*\(", re.IGNORECASE)
ALTER = re.compile(r"ALTER TABLE(?:\s+ONLY)?\s+" + NAME + r"\s+(ADD\b[^;]*);", re.IGNORECASE | re.DOTALL)


def foreign_keys(texts: list[str]) -> dict[str, set[str]]:
    """table → the tables its foreign keys reference (self-references dropped)."""
    edges: dict[str, set[str]] = {}
    for text in texts:
        for m in CREATE.finditer(text):
            end = binding.balanced(text, m.end() - 1)
            body = text[m.end():end]
            for ref in REFERENCES.finditer(body):
                if ref.group(1) != m.group(1):
                    edges.setdefault(m.group(1), set()).add(ref.group(1))
        for m in ALTER.finditer(text):
            for ref in REFERENCES.finditer(m.group(2)):
                if ref.group(1) != m.group(1):
                    edges.setdefault(m.group(1), set()).add(ref.group(1))
    return edges


COLUMN = re.compile(r"^\s*([a-z_][a-z_0-9]*)\s+[A-Za-z]", re.MULTILINE)
PK_INLINE = re.compile(r"^\s*([a-z_][a-z_0-9]*)\s+[A-Za-z][^,\n]*PRIMARY KEY", re.MULTILINE | re.IGNORECASE)
PK_CONSTRAINT = re.compile(r"PRIMARY KEY\s*\(\s*([a-z_][a-z_0-9]*)\s*\)", re.IGNORECASE)
NOT_COLUMNS = {"primary", "foreign", "unique", "check", "constraint", "exclude", "create", "alter"}


def top_level_items(body: str) -> list[str]:
    """A table body split on the commas outside parentheses and comments, so a
    column is found whether it opens a line or follows another on the same one."""
    body = re.sub(r"--[^\n]*", "", body)
    items, depth, current = [], 0, []
    for ch in body:
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        if ch == "," and depth == 0:
            items.append("".join(current))
            current = []
        else:
            current.append(ch)
    items.append("".join(current))
    return items


def columns_and_keys(texts: list[str]) -> tuple[dict[str, set[str]], dict[str, list[str]]]:
    """(table → its column names, single-column primary key → the tables keyed by it)."""
    columns: dict[str, set[str]] = {}
    keys: dict[str, list[str]] = {}
    for text in texts:
        for m in CREATE.finditer(text):
            end = binding.balanced(text, m.end() - 1)
            body = text[m.end():end]
            names = set()
            for segment in top_level_items(body):
                first = COLUMN.match(segment)
                if first and first.group(1).lower() not in NOT_COLUMNS:
                    names.add(first.group(1))
            columns.setdefault(m.group(1), set()).update(names)
            pk = PK_INLINE.findall(body) + PK_CONSTRAINT.findall(body)
            if len(pk) == 1:
                keys.setdefault(pk[0], []).append(m.group(1))
        for m in re.finditer(r"ALTER TABLE(?:\s+ONLY)?\s+" + NAME + r"\s+ADD COLUMN(?:\s+IF NOT EXISTS)?\s+([a-z_][a-z_0-9]*)",
                             text, re.IGNORECASE):
            columns.setdefault(m.group(1), set()).add(m.group(2))
    return columns, keys


SEQUENCE_TYPE = re.compile(r"^\s*([a-z_][a-z_0-9]*)\s+(?:(?:BIG|SMALL)?SERIAL\b|[^,]*\bGENERATED\s+(?:ALWAYS|BY\s+DEFAULT)\s+AS\s+IDENTITY\b)",
                           re.IGNORECASE)


def sequence_columns(texts: list[str]) -> dict[str, set[str]]:
    """table → the columns a sequence assigns (SERIAL or IDENTITY). Such a value
    is the exporting site's, not the tenant's: the export omits it and the
    importing site assigns its own (`PHASE-8.5.4.4.2`)."""
    found: dict[str, set[str]] = {}
    for text in texts:
        for m in CREATE.finditer(text):
            end = binding.balanced(text, m.end() - 1)
            for segment in top_level_items(text[m.end():end]):
                column = SEQUENCE_TYPE.match(segment)
                if column and column.group(1).lower() not in NOT_COLUMNS:
                    found.setdefault(m.group(1), set()).add(column.group(1))
        for m in re.finditer(r"ALTER TABLE(?:\s+ONLY)?\s+" + NAME + r"\s+ADD COLUMN(?:\s+IF NOT EXISTS)?\s+([^;,]*)",
                             text, re.IGNORECASE):
            column = SEQUENCE_TYPE.match(m.group(2))
            if column:
                found.setdefault(m.group(1), set()).add(column.group(1))
    return found


def named_links(table: str, columns: dict[str, set[str]], keys: dict[str, list[str]]) -> list[str]:
    """The tables `table` names by a column, without a foreign key: a column equal
    to another table's single-column primary key, or ending in `_<that key>`
    (`parent_snapshot_id` names the table keyed `snapshot_id`). The table itself
    is never its own target, and when several OTHER tables share the key, the one
    named after it wins (`node_id` → `nodes`), or none does."""
    found = []
    for column in sorted(columns.get(table, ())):
        if column == "tenant_id":
            continue
        for key, targets in keys.items():
            if not (column == key or column.endswith("_" + key)):
                continue
            others = [t for t in targets if t != table]
            stem = key[:-3] if key.endswith("_id") else key
            if len(others) > 1:
                others = [t for t in others if t in (stem, stem + "s", "evidence_" + stem + "s")]
            if len(others) == 1:
                found.append(others[0])
    return sorted(set(found))


def classify(dimensioned: dict[str, bool], edges: dict[str, set[str]],
             columns: dict[str, set[str]] | None = None,
             keys: dict[str, list[str]] | None = None) -> dict[str, dict]:
    """table → {"kind": tenant|owned|owned-by-name|referenced|site, "via": [...]}.

    `owned-by-name` is a table that reaches tenant data only through a column
    NAMED like another table's key, with no foreign key: the export must follow
    it, and it is a data-model gap, because nothing stops an orphan row.
    `referenced` is what tenant data points at, transitively; `adjacent` points
    up at it without being reached. Both need a verdict."""
    result: dict[str, dict] = {}
    for table, has_tenant in dimensioned.items():
        if has_tenant:
            result[table] = {"kind": "tenant", "via": []}
    # owned: breadth-first over outgoing foreign keys to the nearest tenant table
    for table in dimensioned:
        if table in result:
            continue
        seen, queue = {table}, deque([(table, [table])])
        found = None
        while queue and found is None:
            current, path = queue.popleft()
            for target in sorted(edges.get(current, ())):
                if target in seen or target not in dimensioned:
                    continue
                if dimensioned.get(target) and target != "tenants":
                    found = path + [target]
                    break
                seen.add(target)
                queue.append((target, path + [target]))
        if found:
            result[table] = {"kind": "owned", "via": found}
    columns, keys = columns or {}, keys or {}
    # owned by name: a named link to a tenant or owned table, no foreign key
    for table in dimensioned:
        if table in result:
            continue
        owners = [t for t in named_links(table, columns, keys)
                  if result.get(t, {}).get("kind") in ("tenant", "owned") and t != "tenants"]
        if owners:
            result[table] = {"kind": "owned-by-name", "via": [table] + owners[:1]}
    tenant_side = {t for t, r in result.items() if r["kind"] in ("tenant", "owned", "owned-by-name")}

    def points_at(table: str) -> set[str]:
        return set(edges.get(table, ())) | set(named_links(table, columns, keys))

    # referenced: what tenant data points at, and what THAT points at in turn
    # (a cited snapshot's stored bytes), by foreign key or by column name
    frontier = deque(sorted(tenant_side))
    reached: dict[str, set[str]] = {}
    while frontier:
        source = frontier.popleft()
        for target in sorted(points_at(source)):
            if target in result or target not in dimensioned:
                continue
            first = target not in reached
            reached.setdefault(target, set()).add(source)
            if first:
                frontier.append(target)
    for table, sources in reached.items():
        result[table] = {"kind": "referenced", "via": sorted(sources)}
    # adjacent: points UP at tenant-side or referenced content without being
    # reached from it (a snapshot's derivations, a pair of declared regions).
    # Whether the export carries it is a judgement, so it is flagged, never
    # dropped as site configuration.
    for table in dimensioned:
        if table in result:
            continue
        targets = sorted(t for t in points_at(table) if t != "tenants"
                         and result.get(t, {}).get("kind") in ("tenant", "owned", "owned-by-name", "referenced"))
        if targets:
            result[table] = {"kind": "adjacent", "via": targets}
        else:
            result[table] = {"kind": "site", "via": []}
    return result


VERDICT_KINDS = {"carry", "name", "exclude"}


def load_verdicts(path: Path = VERDICTS) -> dict[str, str]:
    return {table: verdict for table, (verdict, _) in load_ledger(path).items()}


def load_ledger(path: Path = VERDICTS) -> dict[str, tuple[str, str]]:
    """table → (verdict, reason), from the TSV ledger."""
    if not path.is_file():
        return {}
    ledger: dict[str, tuple[str, str]] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        fields = line.split("\t")
        ledger[fields[0]] = (fields[1] if len(fields) > 1 else "", fields[2] if len(fields) > 2 else "")
    return ledger


def ledger_breaches(result: dict[str, dict], ledger: dict[str, tuple[str, str]],
                    edges: dict[str, set[str]] | None = None,
                    sequences: dict[str, set[str]] | None = None) -> list[str]:
    """Every table needs a verdict from the closed set and a reason, a row for a
    table the migrations no longer create is stale, a CARRIED table may not
    hold a foreign key into a table that is not carried, which the import could
    never satisfy, and a carried table whose key a sequence assigns may not be
    referenced by any table: the importing site assigns that key again, and a
    reference to the old value would point at nothing (`PHASE-8.5.4.4.2`). The
    edges are table to table, so ANY reference refuses, the conservative reading."""
    breaches = [f"{t}: no verdict" for t in sorted(set(result) - set(ledger))]
    breaches += [f"{t}: a verdict for a table no migration creates" for t in sorted(set(ledger) - set(result))]
    for table, (verdict, reason) in sorted(ledger.items()):
        if table in result and verdict not in VERDICT_KINDS:
            breaches.append(f"{table}: verdict `{verdict}` is not carry, name or exclude")
        if table in result and not reason.strip():
            breaches.append(f"{table}: a verdict with no reason")
    for table, (verdict, _) in sorted(ledger.items()):
        if verdict != "carry":
            continue
        for target in sorted((edges or {}).get(table, ())):
            if target in ledger and ledger[target][0] != "carry":
                breaches.append(f"{table}: carried, with a foreign key into `{target}`, "
                                f"which is `{ledger[target][0]}`; the import could not satisfy it")
    for table, columns in sorted((sequences or {}).items()):
        if ledger.get(table, ("", ""))[0] != "carry":
            continue
        for referrer in sorted(t for t, targets in (edges or {}).items() if table in targets):
            breaches.append(f"{table}: carried, and `{referrer}` holds a foreign key into it while a "
                            f"sequence assigns its {', '.join(sorted(columns))}; the importing site "
                            f"assigns that again, so the reference would point at nothing")
    return breaches


def census() -> dict[str, dict]:
    texts = [binding.read(p) for p in sorted((ROOT / "migrations").glob("*.sql"))]
    columns, keys = columns_and_keys(texts)
    return classify(binding.tenant_dimensioned_tables(), foreign_keys(texts), columns, keys)


def self_test() -> int:
    migration = """
    CREATE TABLE tenants (tenant_id TEXT PRIMARY KEY);
    CREATE TABLE hosts (host_id TEXT PRIMARY KEY, tenant_id TEXT NOT NULL REFERENCES tenants (tenant_id));
    CREATE TABLE nodes (node_id TEXT PRIMARY KEY, host_id TEXT NOT NULL REFERENCES hosts (host_id));
    CREATE TABLE node_keys (node_id TEXT NOT NULL REFERENCES nodes (node_id), prior TEXT REFERENCES node_keys (node_id));
    CREATE TABLE snapshots (snapshot_id TEXT PRIMARY KEY);
    CREATE TABLE citations (tenant_id TEXT NOT NULL, snapshot_id TEXT NOT NULL,
        FOREIGN KEY (snapshot_id) REFERENCES snapshots (snapshot_id));
    CREATE TABLE site_regions (region_id TEXT PRIMARY KEY);
    CREATE TABLE site_grants (grant_id TEXT PRIMARY KEY);
    ALTER TABLE hosts ADD COLUMN region_id TEXT REFERENCES public.site_regions (region_id);
    CREATE TABLE node_cursors (node_id TEXT PRIMARY KEY, high_water BIGINT NOT NULL);
    CREATE TABLE snapshot_bytes (digest TEXT PRIMARY KEY, parent_snapshot_id TEXT NOT NULL);
    CREATE TABLE site_gates (gate_id TEXT PRIMARY KEY);
    CREATE TABLE site_gate_results (result_id TEXT PRIMARY KEY, gate_id TEXT NOT NULL REFERENCES site_gates (gate_id));
    """
    dimensioned = {"tenants": True, "hosts": True, "nodes": False, "node_keys": False,
                   "snapshots": False, "citations": True, "site_regions": False, "site_grants": False,
                   "node_cursors": False, "snapshot_bytes": False, "site_gates": False,
                   "site_gate_results": False}
    columns, keys = columns_and_keys([migration])
    result = classify(dimensioned, foreign_keys([migration]), columns, keys)
    kinds = {t: r["kind"] for t, r in result.items()}
    assert kinds == {"tenants": "tenant", "hosts": "tenant", "citations": "tenant",
                     "nodes": "owned", "node_keys": "owned", "snapshots": "referenced",
                     "site_regions": "referenced", "site_grants": "site",
                     "node_cursors": "owned-by-name", "snapshot_bytes": "adjacent",
                     "site_gates": "site", "site_gate_results": "site"}, kinds
    assert result["node_cursors"]["via"] == ["node_cursors", "nodes"], result["node_cursors"]
    ledger = {t: ("carry", "why") for t in result}
    assert ledger_breaches(result, ledger) == [], "a complete ledger passes"
    del ledger["nodes"]
    ledger["gone"] = ("exclude", "why")
    ledger["hosts"] = ("keep", "why")
    ledger["tenants"] = ("carry", " ")
    assert ledger_breaches(result, ledger) == [
        "nodes: no verdict",
        "gone: a verdict for a table no migration creates",
        "hosts: verdict `keep` is not carry, name or exclude",
        "tenants: a verdict with no reason",
    ], ledger_breaches(result, ledger)
    carried = {t: ("carry", "why") for t in result}
    carried["nodes"] = ("exclude", "why")
    assert ledger_breaches(result, carried, foreign_keys([migration])) == [
        "node_keys: carried, with a foreign key into `nodes`, which is `exclude`; "
        "the import could not satisfy it",
    ], ledger_breaches(result, carried, foreign_keys([migration]))
    assert result["node_keys"]["via"] == ["node_keys", "nodes", "hosts"], result["node_keys"]
    assert result["snapshots"]["via"] == ["citations"], result["snapshots"]
    assert result["snapshot_bytes"]["via"] == ["snapshots"], "a child of shared content is adjacent"
    assert result["site_regions"]["via"] == ["hosts"], "an ALTER TABLE reference counts"
    sequenced = """
    CREATE TABLE tenants (tenant_id TEXT PRIMARY KEY);
    CREATE TABLE uses (use_id BIGSERIAL PRIMARY KEY, tenant_id TEXT NOT NULL REFERENCES tenants (tenant_id));
    CREATE TABLE counters (counter_id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
        tenant_id TEXT NOT NULL, label TEXT, total BIGINT GENERATED ALWAYS AS (1) STORED);
    CREATE TABLE marks (mark_id TEXT PRIMARY KEY, counter_id BIGINT NOT NULL REFERENCES counters (counter_id));
    ALTER TABLE marks ADD COLUMN position SMALLSERIAL;
    """
    seqs = sequence_columns([sequenced])
    assert seqs == {"uses": {"use_id"}, "counters": {"counter_id"}, "marks": {"position"}}, seqs
    everything = {t: ("carry", "why") for t in ("tenants", "uses", "counters", "marks")}
    assert ledger_breaches({t: {} for t in everything}, everything, foreign_keys([sequenced]), seqs) == [
        "counters: carried, and `marks` holds a foreign key into it while a sequence assigns its "
        "counter_id; the importing site assigns that again, so the reference would point at nothing",
    ], "a referenced sequence-keyed table refuses; an unreferenced one (`uses`, `marks`) passes"
    real = sequence_columns([binding.read(p) for p in sorted((ROOT / "migrations").glob("*.sql"))])
    assert "event_id" in real.get("quota_events", set()), f"the live corpus's BIGSERIAL is seen: {real}"
    print("census_tenant_data: self-test OK (a tenant column, a two-hop chain through a "
          "self-reference, a table-level FOREIGN KEY, an ALTER TABLE reference with a schema "
          "qualifier, a table owned only by a column name, a child of shared content flagged adjacent, "
          "a child of site configuration left site, referenced configuration and unreferenced site tables; "
          "the ledger refusing a missing, stale, out-of-set or unexplained verdict, a carried table "
          "keyed into one that is not carried, and a carried table whose sequence-assigned key is "
          "referenced; SERIAL, IDENTITY and an added column read, a generated column not, and the "
          "live corpus's BIGSERIAL seen)")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    result = census()
    verdicts = load_verdicts()
    if "--check" in argv:
        texts = [binding.read(p) for p in sorted((ROOT / "migrations").glob("*.sql"))]
        breaches = ledger_breaches(result, load_ledger(), foreign_keys(texts), sequence_columns(texts))
        if breaches:
            print("TENANT-DATA: the export's per-table verdicts are incomplete "
                  f"({VERDICTS.relative_to(ROOT)}):", file=sys.stderr)
            for breach in breaches:
                print(f"    {breach}", file=sys.stderr)
            print("  Judge each table: carry, name or exclude, with the reason. A table is judged "
                  "when it is created, not when an export first misses it.", file=sys.stderr)
            return 1
        return 0
    by_kind: dict[str, list[str]] = {}
    for table, r in sorted(result.items()):
        by_kind.setdefault(r["kind"], []).append(table)
    print(f"tables: {len(result)}")
    for kind in ("tenant", "owned", "owned-by-name", "referenced", "adjacent", "site"):
        tables = by_kind.get(kind, [])
        print(f"  {kind}: {len(tables)}")
        if kind in ("owned", "owned-by-name", "referenced", "adjacent"):
            for table in tables:
                if kind == "referenced":
                    via = "reached from " + ", ".join(result[table]["via"])
                elif kind == "adjacent":
                    via = "points at " + ", ".join(result[table]["via"])
                else:
                    via = " → ".join(result[table]["via"]) + (" (a column name, no foreign key)" if kind == "owned-by-name" else "")
                mark = "" if kind == "owned" else f"  [{verdicts.get(table, 'UNJUDGED')}]"
                print(f"    {table}: {via}{mark}")
        else:
            print("    " + " ".join(tables))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
