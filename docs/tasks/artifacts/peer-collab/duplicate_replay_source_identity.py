"""Check R0756 source preservation against DOC-0293, not a live-suite gate.

Run with Python -B from the R0756 checkout. Later sibling repairs intentionally
change this checkpoint's inputs. Public Git applies the original producer only
inside an exclusively created, repository-local proof directory.
"""
from pathlib import Path
import hashlib
import json
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[4]
BASE = "659375f8a05959c8b39784a7d67066164bb64949"
NODE = "crates/reasonbraid-server/src/authority/node_admin.rs"
API = "crates/reasonbraid-server/src/api.rs"
AUTHORITY = "crates/reasonbraid-server/src/authority.rs"
MAIN = "crates/reasonbraid-server/tests/administrative_effects.rs"
CONTROLS = "crates/reasonbraid-server/tests/support/admin_duplicate_replay_retirement.rs"
ARCHIVE = "docs/tasks/artifacts/peer-collab/admin_duplicate_replay_retirement_baseline.patch"
FUNCTION = b"pub(crate) async fn replay_command_with_possible_duplicate_in_one_transaction("
NOW = b"            let at = tx.database_now().await?;"


def pin(data):
    return {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def git_blob(path):
    return subprocess.check_output(
        ["git", "show", f"{BASE}:{path}"], cwd=ROOT,
    )


def check(original, current, expected_main, original_controls):
    old, new = original[NODE], current[NODE]
    old_body = old.index(NOW, old.index(FUNCTION))
    new_body = new.index(NOW, new.index(FUNCTION))
    old_prefix = old.index(
        b"/// Replay one dead-lettered command WITH the possible-duplicate authorization,"
    )
    new_prefix = new.index(b"/// Possible-duplicate replay calling-role refusals precede admission")
    assert old[:old_prefix] == new[:new_prefix], "preceding siblings changed"
    assert old[old_body:] == new[new_body:], "replay body or following siblings changed"
    following = old.index(b"/// Could an EARLIER incarnation", old_body)
    body = old[old_body:following]
    assert pin(body) == {
        "bytes": 8717,
        "sha256": "c77ac937d8a736fd24589e03f137fcc4446d4caa5c0ba65da41ee31dea5d3ebf",
    }, "the named original body does not match its published boundary"

    api = current[API]
    start = api.index(b"impl From<authority::DuplicateReplayError> for ControlApiError {")
    end = api.index(b"impl From<authority::PlainReplayError> for ControlApiError {", start)
    assert api[:start] + api[end:] == original[API], "HTTP siblings or handler changed"

    marker = b"pub(crate) use node_admin::{"
    old_exports, new_exports = original[AUTHORITY], current[AUTHORITY]
    old_start, new_start = old_exports.index(marker), new_exports.index(marker)
    old_end = old_exports.index(b"};", old_start)
    new_end = new_exports.index(b"};", new_start)
    assert old_exports[:old_start] == new_exports[:new_start]
    assert old_exports[old_end:] == new_exports[new_end:]
    old_names = [name.strip() for name in
                 old_exports[old_start + len(marker):old_end].split(b",") if name.strip()]
    new_names = [name.strip() for name in
                 new_exports[new_start + len(marker):new_end].split(b",") if name.strip()]
    assert new_names.count(b"DuplicateReplayError") == 1
    new_names.remove(b"DuplicateReplayError")
    assert old_names == new_names, "a sibling re-export changed"

    assert current[MAIN] == expected_main, "ordinary existing test source changed"
    assert pin(original_controls) == {
        "bytes": 27391,
        "sha256": "abc65b60c4f81264f4a34a0c26a4e690090a392d4fd86e30a75535e94f3c6d19",
    }, "the named original four cases do not match the baseline"
    promoted_controls = original_controls
    for source, count in (
        (b"breaker(&client, &base, &path, &b.role, body)", 1),
        (b"spawn_request(&client, &base, &path, &b.role, body)", 2),
    ):
        assert promoted_controls.count(source) == count, "borrow normalization sites changed"
        promoted_controls = promoted_controls.replace(source, source.replace(b"&path", b"path"))
    assert len(original_controls) - len(promoted_controls) == 3
    assert current[CONTROLS].startswith(promoted_controls), "original four cases changed beyond three borrow elisions"
    return {"original_body": pin(body), "original_four_cases": pin(original_controls),
            "promoted_four_cases": pin(promoted_controls), "borrow_operators_removed": 3}


def main():
    original = {name: git_blob(name) for name in (NODE, API, AUTHORITY, MAIN)}
    current = {name: (ROOT / name).read_bytes() for name in (*original, CONTROLS)}
    archive = git_blob(ARCHIVE)
    parent = ROOT / "target/peer_duplicate_replay_r0756/repair/final"
    parent.mkdir(parents=True, exist_ok=True)
    assert parent.resolve().is_relative_to(ROOT)
    assert parent.stat().st_dev == ROOT.stat().st_dev
    proof = Path(tempfile.mkdtemp(prefix="git-source-proof-", dir=parent))
    copied_main = proof / MAIN
    copied_main.parent.mkdir(parents=True)
    copied_main.write_bytes(original[MAIN])
    patch = proof / "original.patch"
    patch.write_bytes(archive)
    commands = []

    def apply(*options):
        argv = ["git", "apply", f"--directory={proof.relative_to(ROOT)}",
                *options, str(patch.relative_to(ROOT))]
        result = subprocess.run(argv, cwd=ROOT, capture_output=True)
        commands.append({"argv": argv, "exit": result.returncode,
                         "stdout": result.stdout.decode(), "stderr": result.stderr.decode()})
        (proof / "commands.json").write_text(json.dumps(commands, indent=2) + "\n")
        assert result.returncode == 0, commands[-1]

    apply("--check")
    apply()
    expected_main = copied_main.read_bytes()
    original_controls = (proof / CONTROLS).read_bytes()
    (proof / "original_four_cases.rs").write_bytes(original_controls)
    facts = check(original, current, expected_main, original_controls)
    positions = {
        "preceding_sibling": (NODE, 0),
        "replay_body": (NODE, current[NODE].index(NOW, current[NODE].index(FUNCTION))
                        + len(NOW) + 1),
        "following_sibling": (NODE, len(current[NODE]) - 2),
        "HTTP_source": (API, len(current[API]) - 2),
        "authority_exports": (AUTHORITY, 0),
        "sibling_reexport": (AUTHORITY, current[AUTHORITY].index(b"NodeRevokeResult,") + 3),
        "ordinary_test_source": (MAIN, 0),
        "original_four_cases": (CONTROLS, 0),
    }
    refused = []
    for label, (name, offset) in positions.items():
        changed = current.copy()
        data = changed[name]
        changed[name] = data[:offset] + bytes([data[offset] ^ 1]) + data[offset + 1:]
        try:
            check(original, changed, expected_main, original_controls)
        except AssertionError:
            refused.append(label)
        else:
            raise AssertionError(f"copied-source mutant was not refused: {label}")
    apply("--reverse", "--check")
    apply("--reverse")
    assert copied_main.read_bytes() == original[MAIN]
    assert not (proof / CONTROLS).exists()
    report = {
        "base": BASE, "facts": facts, "archive": pin(archive),
        "current_inputs": {name: pin(data) for name, data in current.items()},
        "copied_source_mutants_refused": refused, "Git_commands": commands,
        "proof_directory": str(proof.relative_to(ROOT)),
        "producer": pin(Path(__file__).read_bytes()),
        "scope": "source preservation only; copied-source controls are not native tests",
    }
    (proof / "verified.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report))


if __name__ == "__main__":
    main()
