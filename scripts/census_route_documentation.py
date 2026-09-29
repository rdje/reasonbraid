#!/usr/bin/env python3
"""Census the server's PRODUCT HTTP routes against what the book documents
(`SIGNOFF-REPAIR.11.8`).

The director reviews the BOOK, not the code (`CLAUDE.md` §7), so a route the
book does not describe is a surface the reviewer cannot see. Nothing derives or
compares the two: `git grep -ln '\\.route(' -- scripts .githooks knowledge-map`
returns zero, so no check reads the route table at all.

⚠️ THE FIRST CENSUS WAS AN UPPER BOUND AND SAID SO. A naive collector reported
"111 routes, 24 named, 87 not" — wrong in both directions at once:

  - it counted FIXTURE routes. `crates/reasonbraid-server/src/fetcher.rs`
    registers `/big`, `/bomb`, `/gz-ok`, `/redir-loop` and friends inside a
    `#[cfg(test)]` module — "a tiny local origin: the routes the refusals and
    the ceilings target" — which is test scaffolding, not API surface. That
    INFLATED the gap;
  - it accepted a passing MENTION as documentation, because it matched the path
    as a substring anywhere in the book. That DEFLATED it.

🔴 AND THE SECOND CENSUS WAS WRONG IN BOTH DIRECTIONS TOO — `SIGNOFF-REPAIR.11.8.1`.
Its key DELETED path parameters, so `/v1/snapshots/{snapshot_id}` and
`/v1/snapshots` collapsed onto one key (the item route credited to the submit
route's line) while `/v1/snapshots/{snapshot_id}/derivations` became
`/v1/snapshots/derivations`, a path no book writes (three documented routes
reported absent). The published `35 described / 68 absent` is superseded by the
counts this file now produces. See `route_key`.

This instrument separates both. A route is a PRODUCT route when it is registered
outside every `#[cfg(test)]` block. A route is DESCRIBED when the book names it
next to an HTTP method (`GET /v1/admin/metrics`), which is the shape a contract
line takes; merely MENTIONED when the path appears without one. The three counts
are reported separately because they answer different questions, and collapsing
them is how the first census went wrong in both directions.

    python3 -B scripts/census_route_documentation.py
    python3 -B scripts/census_route_documentation.py --self-test

Self-test: scripts/census_route_documentation.py --self-test
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SERVER_SRC = "crates/reasonbraid-server/src"
BOOK_SRC = "docs/book/src"
METHODS = ("GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS")


def tracked(pathspec: str) -> list[Path]:
    out = subprocess.run(
        ["git", "ls-files", pathspec], cwd=ROOT, capture_output=True, text=True, check=True
    ).stdout.split()
    return [ROOT / p for p in out]


def code_only(text: str) -> str:
    """`text` with every string, character literal and comment blanked to spaces,
    newlines and length kept, so an offset into it is an offset into `text`.

    ⛔ Brace counting over raw text ends a test module at the first `}` inside a
    string: `crates/reasonbraid-server/src/ui.rs`'s tests hold `.find("\\n}\\n")`,
    and the span stopped there, leaving the rest of the module counted as
    product (SIGNOFF-REPAIR.11.4.7.2.1.1.1). Handles escapes, raw strings of any
    hash count, byte strings, `'{'` against a lifetime, and nested block comments.
    """
    out = list(text)
    i, n = 0, len(text)

    def blank(start: int, end: int) -> None:
        for k in range(start, min(end, n)):
            if out[k] != "\n":
                out[k] = " "

    while i < n:
        c = text[i]
        if text.startswith("//", i):
            end = text.find("\n", i)
            end = n if end < 0 else end
            blank(i, end)
            i = end
        elif text.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            blank(i, j)
            i = j
        elif c in "rb" and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            j = i + 1 if c == "r" else (i + 2 if text.startswith("br", i) else i + 1)
            hashes = 0
            while c != "b" or text.startswith("br", i):
                if j < n and text[j] == "#":
                    hashes, j = hashes + 1, j + 1
                    continue
                break
            if (c == "r" or text.startswith("br", i)) and j < n and text[j] == '"':
                close = '"' + "#" * hashes
                end = text.find(close, j + 1)
                end = n if end < 0 else end + len(close)
                blank(i, end)
                i = end
            elif c == "b" and i + 1 < n and text[i + 1] in "\"'":
                i += 1  # a byte string or byte char: handled as `"` / `'` next
            else:
                i += 1
        elif c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            blank(i, j + 1)
            i = j + 1
        elif c == "'":
            if i + 1 < n and text[i + 1] == "\\":
                end = text.find("'", i + 2)
                end = n if end < 0 else end + 1
                blank(i, end)
                i = end
            elif i + 2 < n and text[i + 2] == "'":
                blank(i, i + 3)
                i += 3
            else:
                i += 1  # a lifetime or a label
        else:
            i += 1
    return "".join(out)


def test_block_spans(text: str) -> list[tuple[int, int]]:
    """Character ranges covered by `#[cfg(test)]` blocks.

    Brace-depth tracking: a test module is `#[cfg(test)] mod … { … }` and its
    extent is the matching brace, so anything inside is scaffolding whatever it
    looks like. Ranges rather than a line filter, because the route regex below
    must run over the WHOLE text — see `product_routes`.
    """
    text = code_only(text)
    spans: list[tuple[int, int]] = []
    depth = 0
    pending = False
    start: int | None = None
    test_depth: int | None = None
    offset = 0
    for line in text.splitlines(keepends=True):
        stripped = line.strip()
        if test_depth is None and re.match(r"#\[cfg\(test\)\]", stripped):
            pending = True
            start = offset
        # ⛔ A test-only item WITHOUT braces (`#[cfg(test)] mod name;`, a
        # `const`) ends at its `;` (SIGNOFF-REPAIR.11.4.7.2.1.1.1). Waiting for
        # the next `{` instead made the span swallow the following product
        # block. Attribute lines, including a multi-line list, carry no item.
        item = re.sub(r"^\s*(#\[[^\]]*\]\s*)+", "", line)
        if pending and item.strip() and not item.lstrip().startswith(("#[", ")]", "//")):
            semi, brace = item.find(";"), item.find("{")
            if semi >= 0 and (brace < 0 or semi < brace):
                offset += len(line)
                spans.append((start or 0, offset))
                pending = False
                start = None
                continue
        opens, closes = line.count("{"), line.count("}")
        if pending and opens:
            test_depth = depth
            pending = False
        depth += opens - closes
        offset += len(line)
        if test_depth is not None and depth <= test_depth:
            spans.append((start or 0, offset))
            test_depth = None
            start = None
    if test_depth is not None:  # unterminated: treat the remainder as test code
        spans.append((start or 0, offset))
    return spans


def product_routes(text: str) -> list[str]:
    """Routes registered OUTSIDE every `#[cfg(test)]` block.

    ⚠️ The regex runs over the WHOLE text, not line by line. `.route(` and its
    path are frequently on separate lines, and a per-line scan silently found
    only 53 of `api.rs`'s 92 — a 42 % undercount that would have been published
    as a smaller documentation gap than the real one. The whitespace class has to
    cross a newline, so the `#[cfg(test)]` exclusion is a character range.
    """
    spans = test_block_spans(text)
    routes: list[str] = []
    for m in re.finditer(r'\.route\(\s*"([^"]+)"', text):
        if any(lo <= m.start() < hi for lo, hi in spans):
            continue
        routes.append(m.group(1))
    return routes


PARAM = re.compile(r"\{[^}]*\}")

# A path continues through word characters, `/`, `{` and `-`. A key may only
# match where the path ENDS, or `/v1/snapshots` matches inside
# `GET /v1/snapshots/{}` and the collection is credited to its item's line.
EDGE_RIGHT = r"(?![\w/{-])"

# ⛔ A METHOD AND ITS PATH ARE SEPARATED BY HORIZONTAL WHITESPACE, NOT BY ONE
# SPACE. This was a literal `" "` until `SIGNOFF-REPAIR.11.8.2`, and the book
# writes contract lines in ALIGNED blocks:
#
#     GET    /v1/profiles/{role_id}/card              mint the portable card
#
# Four spaces is not one, so that line — a method beside its path, which is this
# instrument's OWN definition of `described` — was classified `mentioned`, the
# class reserved for a path appearing without a method. The direction is
# UNDER-reporting documentation, which is the direction that inflates a
# published gap, and it is `.11.8.1`'s false-`absent` defect one whitespace lane
# over. It survived that leaf's five-sided falsification because every arm there
# wrote its method and path with a single space.
#
# ⚠️ Horizontal whitespace only. `\s` would cross a newline and let a method at
# the end of one line describe a path at the start of the next, which is not a
# contract line but two unrelated sentences.
SEPARATOR = r"[ \t]+"

# ⛔ THERE IS DELIBERATELY NO LEFT EDGE, and the reason is measured rather than
# assumed. One would guard a shorter route matching inside a longer one — but
# `tail_collisions` below reports that hazard at ZERO over this surface, and a
# left edge costs a real answer: the book shows `curl -i "$RB_URL/v1/admin/grants"`
# (`authority.md:375`), where the `L` of the variable is a word character, so
# `/v1/admin/grants` would read `absent` when the book plainly shows it. That is
# the same under-reporting this leaf exists to remove.
#
# The assumption is not left as a comment: the census PRINTS the collision count
# every run, so the day a route's key becomes the tail of another's, the reader
# is told a left edge is now needed instead of quietly getting a wrong number.


def route_key(route: str) -> str:
    """The route with every path parameter NORMALISED, not deleted.

    ⛔ This replaced a `stem()` that deleted parameters outright, and
    `SIGNOFF-REPAIR.11.8.1` measured what that cost — in both directions:

      - `/v1/snapshots/{snapshot_id}` and `/v1/snapshots` both stemmed to
        `/v1/snapshots`, so the book's `POST /v1/snapshots` — the SUBMIT route —
        satisfied the ITEM route's check and it was counted `described` by a
        line documenting a different route. Every collection/item pair in the
        surface had this shape;
      - a parameter in the MIDDLE of a path left a stem no book ever writes:
        `/v1/snapshots/{snapshot_id}/derivations` became
        `/v1/snapshots/derivations`, while the book names it
        `GET /v1/snapshots/{id}/derivations`. Three documented routes read
        `absent`.

    So `.11.8`'s published `35 described / 68 absent` was inflated in BOTH
    columns. Normalising instead — every `{whatever}` to `{}` on both sides —
    matches the book's own spelling and keeps two different routes apart.
    """
    return PARAM.sub("{}", route)


def tail_collisions(routes: list[str]) -> list[tuple[str, str]]:
    """Route pairs where one key is the TAIL of another, at a path boundary.

    The population that would need a left match edge. Reported rather than
    assumed away: it is zero today, and a census that silently depended on that
    would go wrong quietly the day it stopped being true.
    """
    keys = {route: route_key(route) for route in routes}
    return sorted(
        (short, long)
        for short in routes
        for long in routes
        if short != long
        and len(keys[long]) > len(keys[short])
        and keys[long].endswith(keys[short])
    )


def classify(routes: list[str], book: str) -> dict[str, list[str]]:
    book = PARAM.sub("{}", book)
    described, mentioned, absent = [], [], []
    for route in routes:
        key = re.escape(route_key(route))
        if not route_key(route):
            absent.append(route)
            continue
        if any(re.search(f"{re.escape(m)}{SEPARATOR}{key}{EDGE_RIGHT}", book)
               for m in METHODS):
            described.append(route)
        elif re.search(f"{key}{EDGE_RIGHT}", book):
            mentioned.append(route)
        else:
            absent.append(route)
    return {"described": described, "mentioned": mentioned, "absent": absent}


def self_test() -> int:
    failures: list[str] = []

    source = """
        let app = Router::new().route("/v1/real", get(h)).route("/v1/other", post(h));
        let more = Router::new().route(
            "/v1/multiline",
            get(h),
        );
        #[cfg(test)]
        mod tests {
            fn spawn_origin() {
                Router::new().route("/bomb", get(h)).route(
                    "/ok",
                    get(h),
                );
            }
        }
        fn after() { Router::new().route("/v1/after", get(h)); }
    """
    found = product_routes(source)
    for want in ("/v1/real", "/v1/other", "/v1/after", "/v1/multiline"):
        if want not in found:
            failures.append(f"product route {want} was not collected")
    for fixture in ("/bomb", "/ok"):
        if fixture in found:
            failures.append(f"fixture route {fixture} inside #[cfg(test)] was collected")

    # ⛔ THIS ARM USED TO ASSERT THE DEFECT. It read
    # `stem("/v1/calls/{call_id}/respond") == "/v1/calls/respond"` — codifying a
    # key no book ever writes as the correct answer, which is why the defect
    # survived its own control (`SIGNOFF-REPAIR.11.8.1`).
    if route_key("/v1/calls/{call_id}/respond") != "/v1/calls/{}/respond":
        failures.append(f"parameters not normalised: {route_key('/v1/calls/{call_id}/respond')}")

    book = "the route `GET /v1/described` returns …\nsomewhere /v1/mentioned appears in prose"
    got = classify(["/v1/described", "/v1/mentioned", "/v1/absent"], book)
    if got["described"] != ["/v1/described"]:
        failures.append(f"described misclassified: {got['described']}")
    if got["mentioned"] != ["/v1/mentioned"]:
        failures.append(f"mentioned misclassified: {got['mentioned']}")
    if got["absent"] != ["/v1/absent"]:
        failures.append(f"absent misclassified: {got['absent']}")

    # ── A COLLECTION AND ITS ITEM ARE TWO ROUTES, asserted in BOTH directions.
    # One direction alone passes under a key that is merely too tight.
    only_collection = "submit with `POST /v1/things` and read the result"
    got = classify(["/v1/things", "/v1/things/{thing_id}"], only_collection)
    if got["described"] != ["/v1/things"]:
        failures.append(f"the collection's own line did not describe it: {got}")
    if "/v1/things/{thing_id}" not in got["absent"]:
        failures.append(
            f"THE ITEM ROUTE WAS CREDITED TO THE COLLECTION'S LINE: {got}"
        )

    only_item = "read one with `GET /v1/things/{id}`"
    got = classify(["/v1/things", "/v1/things/{thing_id}"], only_item)
    if got["described"] != ["/v1/things/{thing_id}"]:
        failures.append(f"the item's own line did not describe it: {got}")
    if "/v1/things" not in got["absent"]:
        failures.append(f"THE COLLECTION WAS CREDITED TO THE ITEM'S LINE: {got}")

    # ── A parameter in the MIDDLE of a path must match the book's spelling.
    # The book writes `{id}`; the router writes `{thing_id}`. Deleting the
    # parameter produced `/v1/things/children`, which appears nowhere.
    mid = "traverse with `GET /v1/things/{id}/children` for the tree"
    got = classify(["/v1/things/{thing_id}/children"], mid)
    if got["described"] != ["/v1/things/{thing_id}/children"]:
        failures.append(f"a mid-path parameter did not match the book's spelling: {got}")

    # ── A METHOD AND ITS PATH ARE SEPARATED BY HORIZONTAL WHITESPACE ──
    # `SIGNOFF-REPAIR.11.8.2`. The book writes contract lines in ALIGNED blocks,
    # and a literal single space classified `GET    /v1/profiles/{role_id}/card`
    # as a bare `mentioned` — the class for a path with NO method beside it.
    # RED under a mutant restoring `f"{method} {key}"`.
    aligned = "GET    /v1/aligned/{id}/card              mint the portable card"
    got = classify(["/v1/aligned/{role_id}/card"], aligned)
    if got["described"] != ["/v1/aligned/{role_id}/card"]:
        failures.append(
            f"AN ALIGNED CONTRACT LINE WAS NOT COUNTED AS DESCRIBED: {got}"
        )
    # And the other direction, which is what keeps the widening honest: the
    # separator must not cross a NEWLINE, or a method ending one sentence would
    # describe a path beginning the next.
    across = "the verb is POST\n/v1/aligned/next is a different subject"
    got = classify(["/v1/aligned/next"], across)
    if got["mentioned"] != ["/v1/aligned/next"]:
        failures.append(
            f"a method on the PREVIOUS LINE described a path it does not name: {got}"
        )

    # ── The collision check that stands in for the absent left edge ──
    if tail_collisions(["/v1/things", "/v1/other"]):
        failures.append("tail_collisions reported a collision between unrelated routes")
    if not tail_collisions(["/v1/things", "/v1/scoped/v1/things"]):
        failures.append("tail_collisions missed a key that is the tail of another")
    # And the answer the missing left edge buys: a route behind a variable
    # prefix is still a mention. `authority.md` shows exactly this shape.
    got = classify(["/v1/admin/grants"], 'curl -i "$RB_URL/v1/admin/grants"')
    if got["mentioned"] != ["/v1/admin/grants"]:
        failures.append(f"a route behind a variable prefix was not seen: {got}")

    # SIGNOFF-REPAIR.11.4.7.2.1.1.1: a brace-less test-only item ends at its `;`
    # and must not swallow the next product block; a braced one, an attribute
    # list and a test module are still excluded.
    probe = ('#[cfg(test)]\nmod helpers;\nfn product_one() { r("/v1/one") }\n'
             '#[cfg(test)]\n#[allow(\n    dead_code,\n)]\nconst SEAM: &str = "BEGIN; SELECT 1";\n'
             'fn product_two() {}\n#[cfg(test)]\nfn only_test() {\n    body();\n}\n'
             '#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n')
    kept = "".join(c for i, c in enumerate(probe)
                   if not any(a <= i < b for a, b in test_block_spans(probe)))
    if "product_one" not in kept or "product_two" not in kept:
        failures.append("a brace-less #[cfg(test)] item swallowed the next product block")
    if any(name in kept for name in ("mod helpers", "SEAM", "only_test", "mod tests")):
        failures.append("a #[cfg(test)] item survived the exclusion")
    probe = ('#[cfg(test)]\nmod tests {\n    fn t() { s.find("\\n}\\n"); let c = \'}\'; }\n'
             '    // a } in a comment\n    /* and { here */\n    fn u<\'a>(x: &\'a str) { r#"}}"#; }\n'
             '    fn inside_tests() {}\n}\nfn product_three() {}\n')
    kept = "".join(c for i, c in enumerate(probe)
                   if not any(a <= i < b for a, b in test_block_spans(probe)))
    if "inside_tests" in kept:
        failures.append("a brace inside a string, char, raw string or comment ended a test module early")
    if "product_three" not in kept:
        failures.append("the product item after a test module was swallowed")
    for failure in failures:
        print(f"SELF-TEST FAILED: {failure}", file=sys.stderr)
    if failures:
        return 1
    print(
        "census_route_documentation --self-test: 4 product routes collected "
        "including a multi-line one, 2 cfg(test) fixtures excluded (one of them "
        "multi-line), parameters normalised rather than deleted, "
        "described/mentioned/absent each separated, a collection and its item "
        "kept apart in BOTH directions, and a mid-path parameter matched against "
        "the book's own spelling, tail collisions reported in both directions, "
        "and a route behind a variable prefix still seen; and a method is "
        "separated from its path by horizontal whitespace, so an ALIGNED "
        "contract line is proved to be `described` while a method on the "
        "PREVIOUS LINE is proved not to describe the path below it"
    )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true", help="run the instrument's controls")
    parser.add_argument("--list", action="store_true", help="name every route in each class")
    args = parser.parse_args()
    if args.self_test:
        return self_test()

    routes: list[str] = []
    for path in tracked(f"{SERVER_SRC}/*.rs") + tracked(f"{SERVER_SRC}/**/*.rs"):
        routes.extend(product_routes(path.read_text()))
    routes = sorted(set(routes))
    book = "\n".join(p.read_text() for p in tracked(f"{BOOK_SRC}/*.md"))
    got = classify(routes, book)

    print(f"product routes (outside #[cfg(test)]): {len(routes)}")
    for name in ("described", "mentioned", "absent"):
        print(f"  {name:10} {len(got[name]):3}")
    print()
    print("  described = the book names it beside an HTTP method (a contract line)")
    print("  mentioned = the path appears, without a method (may be a passing reference)")
    print("  absent    = the book does not name it at all")
    collisions = tail_collisions(routes)
    print()
    if collisions:
        print(f"⚠️  {len(collisions)} route key(s) are the TAIL of another route's key.")
        print("   A short key can now match inside a longer path, so `mentioned`")
        print("   is over-counted and the match needs a left edge. The pairs:")
        for short, long in collisions:
            print(f"     {short}  inside  {long}")
    else:
        print("  0 route keys are the tail of another's, so no left match edge is needed")
    if args.list:
        for name in ("absent", "mentioned", "described"):
            print(f"\n-- {name} ({len(got[name])})")
            for route in got[name]:
                print(f"     {route}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
