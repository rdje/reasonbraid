#!/usr/bin/env python3
"""The route-level admission census, re-derivable at any commit.

`SIGNOFF-REPAIR.3.3.4.1` censused the authority WRITERS and their callers by
name; `scripts/census_authority_paths.py` is that instrument. This is the other
half, which `SIGNOFF-REPAIR.3.3.4.13` needs: for every registered HTTP route,
HOW is the caller admitted, and does the route MUTATE?

    python3 -B scripts/census_admission_paths.py            # the staging index
    python3 -B scripts/census_admission_paths.py --self-test # the ground truth
    python3 -B scripts/census_admission_paths.py --json      # machine-readable

⛔ It is TRANSITIVE over locally defined functions, and that is not a refinement
— it is the difference between a true and a false answer. A first version of this
census classified `/v1/admin/grants/{grant_id}/revoke` as unadmitted because the
handler's own body only calls `run_revocation`; the admission is one level down.
Five routes were wrong that way. The closure below follows local calls to a fixed
point, so a handler that delegates is classified by what it actually reaches.

⛔ The closure stays inside the API module (api.rs and its declared children),
and the reason is a measurement rather than a preference. R0724 made the private
transition child visible without widening this to service modules. Calls and
imports retain their namespace; historical/index runs read all children at the
same revision. An earlier version followed calls across the whole crate so that it
could find the `INSERT`/`UPDATE` statements, which now live in `authority/*.rs`
and the service modules. At that scope a lexical name-matching closure
over-approximates to uselessness: it classified 53 of 118 routes as reaching the
thread-command path and 41 as reaching a guarded transaction, because once the
closure leaves the handler file it reaches shared helpers that reach everything.
Both numbers are false. The instrument therefore does NOT try to answer "does
this route mutate" by reading code; it answers it from the route's own declared
HTTP verb, which is a fact the router states rather than one this script infers.

Its limits remain explicit: it is lexical, not an AST pass; it sees neither
dynamic dispatch nor SQL built at runtime, and it does not evaluate conditional
compilation. It classifies ROUTES, and it cannot tell you whether a gate is the RIGHT
one — only which gate is reached.

R0740 preserves the comment-induced inspection misclassification and its red
controls. Graph edges and gate labels now use free-function call tokens from
code, excluding comments, literals, declarations and longer-name substrings.
Route and module registrations likewise exclude literal/comment text. This
remains lexical potential reach, with a reporting priority when several gate
conventions occur; it does not establish execution on every branch or guard
retention through commit.
"""
import json
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys

from check_string_continuation import TOKEN, block_end

SOURCE = "crates/reasonbraid-server/src/api.rs"
ROOT = Path(__file__).resolve().parents[1]
MODULE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;", re.M)
USE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?use\s+([^;]+);", re.M)
CALL_PATH = re.compile(r"(?<![\w:.])((?:[a-z_]\w*\s*::\s*)*[a-z_]\w*)")

FN = re.compile(r"^\s*(?:pub(?:\(\w+\))?\s+)?(?:async\s+)?fn\s+(\w+)", re.M)
ROUTE = re.compile(r'\.route\(\s*"([^"]+)",\s*((?:[a-z]+\(\w+\)\.?)+)', re.S)
VERB = re.compile(r"([a-z]+)\((\w+)\)")

# Reporting priority for several reached gate conventions. This is not an
# ordering of access strength or proof that a particular branch executes.
GATES = [
    # 🔴 FIRST, AND ADDED BY `SIGNOFF-REPAIR.7.1.2.1` AFTER IT MADE THIS CENSUS
    # LIE ABOUT ITS OWN ROUTE. Every site-authority route reaches
    # `resolve_principal` and none of the other needles, so all TEN of them fell
    # through to `identity only` — the weakest label in the table — while each in
    # fact requires an explicitly issued site grant evaluated against its actual
    # boundary. Measured, not estimated: eight are mutating
    # (`/v1/admin/adapters`, its revoke, `/v1/admin/regions` and its two pair
    # verbs, `/v1/snapshots/expire-due`, the named tombstone, and
    # `/v1/workflow-profiles`), and two are the audited registry reads.
    #
    # It is FIRST so the report distinguishes site-authority conventions from
    # the other calls their wrappers also reach. Priority is a reporting choice,
    # not a claim that one kind of authority is universally stronger.
    #
    # ⚠️ The consequence is NOT confined to this file: `.7.1.1` published "33
    # routes write site-global state on enrolment alone" over this classifier's
    # output, and that figure is restated in five live documents.
    # `SIGNOFF-REPAIR.7.1.2.1.1` owns re-deriving and correcting them.
    # R1119's exact service convention independently requires the actual
    # requesting human's current site capability and tenant administration on
    # the retained transaction. This label does not prove every branch runs.
    ("site authority", ("site_receipt_response", "site_registry_response",
                        "crate::mailbox::grants::issue_in_tx")),
    # These exact services evaluate MessageSend or TenantAdmin on the actual
    # caller-retained guarded transaction. Keep the graph API-bounded; the label
    # is not proof of guard retention or execution on every branch.
    ("guarded transaction", ("authorize_in_tx", "_in_one_transaction", "enroll_in_guard",
                             "crate::messages::send::send_in_tx",
                             "crate::mailbox::policy::configure_in_tx")),
    ("command path", ("apply_authorized_command", "run_thread_command")),
    ("pool tenant-admin inspection", ("authorize_tenant_admin_inspection",)),
    ("pool tenant-admin", ("authorize_tenant_admin",)),
    ("pool authorize", ("authorize_guarded",)),
    ("pool profile read gate", ("authorize_profile_read", "classify_reader")),
    ("identity only", ("resolve_principal",)),
]


def code_text(text):
    """Mask comments/literals, retaining offsets, newlines and lifetimes."""
    chunks, at = [], 0
    while (match := TOKEN.search(text, at)) is not None:
        chunks.append(text[at:match.start()])
        end = match.end()
        if match.group("block") is not None:
            end = block_end(text, match.start())
        elif match.group("raw") is not None:
            close = '"' + match.group("hashes")
            found = text.find(close, end)
            end = len(text) if found < 0 else found + len(close)
        token = text[match.start():end]
        chunks.append(token if match.group("lifetime") is not None
                      else re.sub(r"[^\n]", " ", token))
        at = end
    return "".join(chunks) + text[at:]


def function_body(code, start):
    """A declared function's balanced body, excluding its signature."""
    parens = brackets = angles = 0
    for at in range(start, len(code)):
        char = code[at]
        if char == "(":
            parens += 1
        elif char == ")":
            parens -= 1
        elif char == "[":
            brackets += 1
        elif char == "]":
            brackets -= 1
        elif char == "<":
            angles += 1
        elif char == ">" and code[at - 1:at] != "-":
            angles -= 1
        elif char == "{" and parens == brackets == angles == 0:
            depth, end = 1, at + 1
            while depth and end < len(code):
                depth += (code[end] == "{") - (code[end] == "}")
                end += 1
            if depth:
                raise ValueError("unterminated API function body")
            return at + 1, end - 1
    raise ValueError("API function has no body")


def split_functions(text):
    code = code_text(text)
    bodies, depth, previous = {}, 0, 0
    for match in FN.finditer(code):
        between = code[previous:match.start()]
        depth += between.count("{") - between.count("}")
        previous = match.start()
        if depth:
            continue
        start, end = function_body(code, match.end())
        bodies[match.group(1)] = text[start:end]
    return bodies


def function_calls(text):
    """Bare/scoped free-function calls, including balanced turbofish types."""
    code, at = code_text(text), 0
    while (match := CALL_PATH.search(code, at)) is not None:
        at = match.end()
        # A single colon can precede a struct field's genuine call. A double
        # colon here means an unmatched qualifier (for example an opaque type).
        if re.search(r"(?:\bfn|\.|::)\s*$", code[:match.start()]):
            continue
        while at < len(code) and code[at].isspace():
            at += 1
        if (types := re.match(r"::\s*<", code[at:])) is not None:
            depth, at = 1, at + types.end()
            while depth and at < len(code):
                if code[at] == "<":
                    depth += 1
                elif code[at] == ">" and code[at - 1] != "-":
                    depth -= 1
                at += 1
            while at < len(code) and code[at].isspace():
                at += 1
            if depth:
                continue
        if code[at:at + 1] == "(":
            yield re.sub(r"\s*::\s*", "::", match.group(1))


def reachable(name, bodies, seen=None):
    """Every local function `name` reaches, itself included."""
    seen = seen if seen is not None else set()
    if name in seen or name not in bodies:
        return seen
    seen.add(name)
    for callee in set(function_calls(bodies[name])):
        if callee in bodies:
            reachable(callee, bodies, seen)
    return seen


def api_sources(text, reader=None):
    """Only api.rs and its declared children; never the whole service crate.

    The reader keeps a historical/index census on the same revision as its
    root file. Missing declared children refuse instead of dropping a gate.
    """
    if reader is None:
        def reader(path):
            file = ROOT / path
            return file.read_text() if file.is_file() else None
    sources = {(): text}
    pending = [((), PurePosixPath(SOURCE), text)]
    while pending:
        namespace, path, source = pending.pop()
        base = path.parent if path.name == "mod.rs" else path.with_suffix("")
        for name in MODULE.findall(code_text(source)):
            child = namespace + (name,)
            if child in sources:
                continue
            matches = []
            for candidate in (base / f"{name}.rs", base / name / "mod.rs"):
                content = reader(candidate.as_posix())
                if content is not None:
                    matches.append((candidate, content))
            if len(matches) != 1:
                raise ValueError(f"declared API module {child} is unavailable or ambiguous")
            candidate, content = matches[0]
            sources[child] = content
            pending.append((child, candidate, content))
    return sources


def api_path(parts, namespace):
    if parts[:2] == ["crate", "api"]:
        return tuple(parts[2:])
    if parts[0] == "crate":
        return None
    scope = namespace
    while parts and parts[0] == "super":
        if not scope:
            return None
        scope, parts = scope[:-1], parts[1:]
    if parts and parts[0] == "self":
        parts = parts[1:]
    return scope + tuple(parts)


def api_imports(text, namespace):
    aliases = {}
    for declaration in USE.findall(code_text(text)):
        if "{" in declaration:
            prefix, members = declaration.split("{", 1)
            entries = [prefix + item.strip() for item in members.rstrip().rstrip("}").split(",") if item.strip()]
        else:
            entries = [declaration.strip()]
        for entry in entries:
            named = re.split(r"\s+as\s+", entry.strip(), maxsplit=1)
            path, alias = named[0], named[1] if len(named) == 2 else ""
            parts = [part.strip() for part in path.strip().split("::")]
            if parts[-1] == "*":
                continue
            destination = api_path(parts, namespace)
            if destination is not None:
                if parts[-1] == "self":
                    destination = destination[:-1]
                aliases[alias.strip() or destination[-1]] = destination
    return aliases


def api_graph(sources):
    bodies = {(namespace, name): body for namespace, text in sources.items()
              for name, body in split_functions(text).items()}
    imports = {namespace: api_imports(text, namespace) for namespace, text in sources.items()}
    return bodies, imports


def api_reachable(handler, sources, graph=None):
    bodies, imports = api_graph(sources) if graph is None else graph
    pending, seen, found = [((), handler)], set(), set()
    while pending:
        key = pending.pop()
        if key in seen:
            continue
        seen.add(key)
        namespace, name = key
        if key not in bodies:
            export = imports.get(namespace, {}).get(name)
            if export:
                pending.append((export[:-1], export[-1]))
            continue
        found.add(key)
        for call in function_calls(bodies[key]):
            parts = call.split("::")
            alias = imports[namespace].get(parts[0])
            destination = alias + tuple(parts[1:]) if alias is not None else api_path(parts, namespace)
            if destination:
                pending.append((destination[:-1], destination[-1]))
    return found, bodies


def classify(text, sources=None):
    sources = api_sources(text) if sources is None else sources
    graph = api_graph(sources)
    rows = []
    code = code_text(text)
    for registration in ROUTE.finditer(text):
        if code[registration.start():registration.start() + 6] != ".route":
            continue
        path, spec = registration.groups()
        for verb, handler in VERB.findall(spec):
            closure, bodies = api_reachable(handler, sources, graph)
            calls = {call for name in closure
                     for call in function_calls(bodies[name])}
            gate = "none"
            for label, needles in GATES:
                if any((call if "::" in needle else call.split("::")[-1]) == needle
                       or (needle.startswith("_") and call.split("::")[-1].endswith(needle))
                       for call in calls for needle in needles):
                    gate = label
                    break
            rows.append(
                {
                    "route": f"{verb.upper()} {path}",
                    "handler": handler,
                    "gate": gate,
                    # From the route's OWN declared verb, not from reading code.
                    # See the module docstring for why this is not lexical.
                    "mutates": verb.lower() != "get",
                    "reaches": len(closure),
                }
            )
    return sorted(rows, key=lambda r: (r["gate"], r["route"]))


def self_test():
    """The closure is the whole point, so prove it discriminates."""
    sample = """
async fn handler_direct() { resolve_principal(); authorize_in_tx(); }
async fn handler_delegating() { helper(); }
async fn helper() { authorize_in_tx(); sqlx::query("UPDATE t SET a = 1"); }
async fn handler_open() { resolve_principal(); }
"""
    bodies = split_functions(sample)
    misses = 0
    if "authorize_in_tx" not in "\n".join(bodies[n] for n in reachable("handler_delegating", bodies)):
        print("SELF-TEST MISS: the closure did not follow a delegating handler", file=sys.stderr)
        misses += 1
    if "authorize_in_tx" in bodies["handler_delegating"]:
        print("SELF-TEST MISS: the sample does not exercise indirection", file=sys.stderr)
        misses += 1
    direct = "\n".join(bodies[n] for n in reachable("handler_direct", bodies))
    if "authorize_in_tx" not in direct:
        print("SELF-TEST MISS: a direct call was not seen", file=sys.stderr)
        misses += 1
    if "authorize_in_tx" in "\n".join(bodies[n] for n in reachable("handler_open", bodies)):
        print("SELF-TEST MISS: an unadmitted handler was credited with a gate", file=sys.stderr)
        misses += 1
    # Recursion must terminate rather than blow the stack.
    recursive = "async fn a() { b(); }\nasync fn b() { a(); }\n"
    if reachable("a", split_functions(recursive)) != {"a", "b"}:
        print("SELF-TEST MISS: the closure did not terminate on a cycle", file=sys.stderr)
        misses += 1
    root = '.route("/x", post(handler))\nuse child::core;\nfn handler() { core(); }'
    sources = {(): root, ("child",): 'fn core() { helper(); }\nfn helper() { authorize_in_tx(); }'}
    if classify(root, sources)[0]["gate"] != "guarded transaction":
        print("SELF-TEST MISS: a private API re-export lost its admission", file=sys.stderr)
        misses += 1
    opaque = '.route("/x", post(handler))\nfn handler() { resolve_principal(); crate::service::helper(); }\nfn helper() { authorize_in_tx(); }'
    if classify(opaque, {(): opaque})[0]["gate"] != "identity only":
        print("SELF-TEST MISS: an opaque service credited an unrelated API helper", file=sys.stderr)
        misses += 1
    mention_cases = [
        ('// We do not use authorize_tenant_admin_inspection.', "pool authorize"),
        ('/* nested /* authorize_tenant_admin_inspection(); */ comment */', "pool authorize"),
        ('let unused = r##"quoted \"authorize_tenant_admin_inspection()\""##;', "pool authorize"),
        ('let unused = c"authorize_tenant_admin_inspection()";', "pool authorize"),
        ('let unused = authority::authorize_tenant_admin_inspection;', "pool authorize"),
        ('fn authorize_tenant_admin_inspection() {}', "pool authorize"),
        ('not_authorize_tenant_admin_inspection();', "pool authorize"),
        ('unrelated . authorize_tenant_admin_inspection();', "pool authorize"),
        ('authority :: authorize_tenant_admin_inspection :: <Vec<u8>>();', "pool tenant-admin inspection"),
        ('authority::retire_role_in_one_transaction();', "guarded transaction"),
        ('let request = Request { value: authority::authorize_in_tx() };', "guarded transaction"),
        ('crate::messages::send::send_in_tx();', "guarded transaction"),
        ('// crate::messages::send::send_in_tx();', "pool authorize"),
        ('let quoted = "crate::messages::send::send_in_tx()";', "pool authorize"),
        ('other::messages::send::send_in_tx();', "pool authorize"),
        ('send_in_tx();', "pool authorize"),
        ('unrelated.send_in_tx();', "pool authorize"),
        ('crate::mailbox::grants::issue_in_tx();', "site authority"),
        ('// crate::mailbox::grants::issue_in_tx();', "pool authorize"),
        ('let quoted = "crate::mailbox::grants::issue_in_tx()";', "pool authorize"),
        ('let function = crate::mailbox::grants::issue_in_tx;', "pool authorize"),
        ('other::mailbox::grants::issue_in_tx();', "pool authorize"),
        ('crate::mailbox::policy::configure_in_tx();', "guarded transaction"),
        ('// crate::mailbox::policy::configure_in_tx();', "pool authorize"),
        ('let quoted = "crate::mailbox::policy::configure_in_tx()";', "pool authorize"),
        ('let function = crate::mailbox::policy::configure_in_tx;', "pool authorize"),
        ('other::mailbox::policy::configure_in_tx();', "pool authorize"),
    ]
    for statement, expected in mention_cases:
        root = ('.route("/probe", get(handler))\nfn handler() {\n' + statement
                + '\nresolve_principal(); authorize_guarded();\n}')
        if classify(root, {(): root})[0]["gate"] != expected:
            print(f"SELF-TEST MISS: gate-call control {statement!r}", file=sys.stderr)
            misses += 1
    if misses:
        print(f"census_admission_paths: {misses} control(s) missed; refusing", file=sys.stderr)
        return 2
    total = 7 + len(mention_cases)
    print(f"census_admission_paths --self-test: {total}/{total} controls")
    return 0


def main():
    if "--self-test" in sys.argv:
        return self_test()
    rev = next((a for a in sys.argv[1:] if not a.startswith("--")), None)
    if rev:
        text = subprocess.run(
            ["git", "show", f"{rev}:{SOURCE}"], capture_output=True, check=True
        ).stdout.decode()
    else:
        text = subprocess.run(
            ["git", "show", f":{SOURCE}"], capture_output=True, check=True
        ).stdout.decode()
    def reader(path):
        result = subprocess.run(["git", "show", f"{rev or ''}:{path}"], capture_output=True)
        return result.stdout.decode() if result.returncode == 0 else None
    rows = classify(text, api_sources(text, reader))
    if "--json" in sys.argv:
        print(json.dumps(rows, indent=2))
        return 0
    print(f"registered route handlers: {len(rows)}")
    for gate in sorted({r["gate"] for r in rows}):
        group = [r for r in rows if r["gate"] == gate]
        mutating = sum(1 for r in group if r["mutates"])
        print(f"\n-- {gate}: {len(group)} routes, {mutating} of them mutate")
        for r in group:
            print(f"   {'MUT ' if r['mutates'] else '    '}{r['route']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
