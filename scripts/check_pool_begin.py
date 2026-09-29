#!/usr/bin/env python3
"""POOL-BEGIN: a PostgreSQL transaction starts through `crate::db::begin`, never
through the driver's own `begin` (`SIGNOFF-REPAIR.11.2.12`).

SQLx 0.8.6 counts a PostgreSQL transaction only once `BEGIN` is acknowledged,
and its rollback guard rolls back only a counted one. A caller dropped in
between (a handler whose client disconnected) returns a connection still inside
a transaction to the pool. The pool's ping succeeds there, so the next request's
acknowledged write can be undone by an unrelated rollback. Measured, not
inferred: `a_begin_cancelled_before_its_acknowledgement_leaves_no_transaction_behind`
in `crates/reasonbraid-server/tests/atomic_transaction.rs`.

`crates/reasonbraid-server/src/db.rs` runs `BEGIN` on its own task, so an
abandoned transaction is counted and rolled back by the driver. The one other
sanctioned start is the guarded runner's `begin_with` in
`crates/reasonbraid-server/src/authority/transaction.rs`, which closes its
leased connection unless a commit was confirmed.

    python3 -B scripts/check_pool_begin.py              # the check
    python3 -B scripts/check_pool_begin.py --census     # every transaction start
    python3 -B scripts/check_pool_begin.py --self-test

⚠️ SCOPE. Product source of the crates that use PostgreSQL through SQLx, every
`#[cfg(test)]` item excluded. `reasonbraid-node` is excluded because
its journal is SQLite, whose driver rolls back a `BEGIN` it could not deliver
(`sqlx-sqlite-0.8.6/src/connection/worker.rs`, `Command::Begin`). Tests may use
the driver directly. It reads text: a transaction started through a macro or a
re-export under another name is not seen.
"""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(__file__).resolve().parent))
from census_route_documentation import test_block_spans  # noqa: E402  (one definition of test code)
POSTGRES_CRATES = ("reasonbraid-server", "reasonbraid-cli", "reasonbraid-mcp")
SANCTIONED = {
    "crates/reasonbraid-server/src/db.rs",
    "crates/reasonbraid-server/src/authority/transaction.rs",
}
# `.begin()` possibly split by rustfmt (`pool\n    .begin()`), `begin_with(`, and
# `Transaction::begin(`.
START = re.compile(r"\.begin\(\)|\bbegin_with\(|Transaction::begin\(")


def product_text(text: str) -> str:
    """The file with every `#[cfg(test)]` item blanked, braced or not, line
    numbers kept: test code is not product. ⛔ This check's first version cut at
    the first `#[cfg(test)]` and hid four real starts behind test-only items
    while its census of the same tree said 27; the exclusion is now the one the
    route censuses share (`census_route_documentation.test_block_spans`)."""
    chars = list(text)
    for start, end in test_block_spans(text):
        for index in range(start, end):
            if chars[index] != "\n":
                chars[index] = " "
    return "".join(chars)


def tracked_sources() -> dict[str, str]:
    patterns = [f"crates/{crate}/src/*.rs" for crate in POSTGRES_CRATES] + [
        f"crates/{crate}/src/**/*.rs" for crate in POSTGRES_CRATES
    ]
    listed = subprocess.run(
        ["git", "ls-files", *patterns], cwd=ROOT, capture_output=True, text=True, check=True
    ).stdout.split()
    return {rel: (ROOT / rel).read_text(encoding="utf-8") for rel in listed if (ROOT / rel).is_file()}


def starts(files: dict[str, str]) -> tuple[list[str], list[str]]:
    """(unsanctioned starts — breaches, sanctioned starts), as `file:line: text`."""
    breaches, sanctioned = [], []
    for rel, text in sorted(files.items()):
        for number, line in enumerate(product_text(text).split("\n"), 1):
            if START.search(line) and not line.lstrip().startswith("//"):
                entry = f"{rel}:{number}: {line.strip()}"
                (sanctioned if rel in SANCTIONED else breaches).append(entry)
    return breaches, sanctioned


def self_test() -> int:
    fixture = {
        "crates/reasonbraid-server/src/api.rs": "\n".join([
            "    let mut tx = state.pool.begin().await?;",
            "    let mut tx = pool",
            "        .begin()",
            "        .await?;",
            "    let tx = sqlx::Transaction::begin(conn, None).await?;",
            "    let mut tx = crate::db::begin(&state.pool).await?;",
            "    // pool.begin() is what db::begin replaces",
            "#[cfg(test)]",
            "const DELAYED_BEGIN: &str = \"BEGIN; SELECT pg_sleep(0.5)\";",
            "    let mut late = state.pool.begin().await?;",
            "#[cfg(test)]",
            "mod tests {",
            "    let tx = pool.begin().await.unwrap();",
            "}",
        ]),
        "crates/reasonbraid-server/src/db.rs": "    match tokio::spawn(async move { pool.begin().await }).await {",
        "crates/reasonbraid-server/src/authority/transaction.rs": "            .begin_with(begin)",
    }
    breaches, sanctioned = starts(fixture)
    assert [e.split(":")[1] for e in breaches] == ["1", "3", "5", "10"], breaches
    assert len(sanctioned) == 2, sanctioned
    print("check_pool_begin: self-test OK (a pool begin, one split by rustfmt and a Transaction::begin "
          "refused; a start after a test-only ITEM still refused; the helper, a comment and a test module ignored; db.rs and the leased runner sanctioned)")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()
    breaches, sanctioned = starts(tracked_sources())
    if "--census" in argv:
        print(f"unsanctioned transaction starts (refused): {len(breaches)}")
        for entry in breaches:
            print(f"  {entry}")
        print(f"sanctioned: {len(sanctioned)}")
        for entry in sanctioned:
            print(f"  {entry}")
        return 0
    if breaches:
        print("POOL-BEGIN: a PostgreSQL transaction starts outside crate::db::begin:", file=sys.stderr)
        for entry in breaches:
            print(f"    {entry}", file=sys.stderr)
        print("  SQLx counts a transaction only once BEGIN is acknowledged, so a caller cancelled in", file=sys.stderr)
        print("  between returns a connection still inside it to the pool, and the next request's", file=sys.stderr)
        print("  acknowledged write can be rolled back. Use crate::db::begin(&pool).await.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
