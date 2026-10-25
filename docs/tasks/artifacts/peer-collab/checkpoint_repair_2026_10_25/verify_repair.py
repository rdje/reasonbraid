"""Qualify the current R0760 repair against its retained original and book.

Owner: PEER-COLLAB.4.3.2.2.2.3.38.2. Read-only apart from the new result file;
no checkpoint step or old checkpoint main executes. Refuse output overwrite.
"""
from pathlib import Path
import ast
import hashlib
import json
import runpy
import subprocess

ROOT = Path(__file__).resolve().parents[5]
OUT = ROOT / 'target/checkpoint_repair_2026-10-25'


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def outside_steps(data):
    tree = ast.parse(data)
    steps = [node for node in tree.body if isinstance(node, ast.AnnAssign)
             and isinstance(node.target, ast.Name) and node.target.id == 'STEPS']
    assert len(steps) == 1, 'expected the actual annotated STEPS declaration'
    tree.body.remove(steps[0])
    return ast.dump(tree, include_attributes=False)


def main():
    destination = OUT / 'final_precommit.json'
    assert not destination.exists(), 'preserve previous result'
    before = (OUT / 'original_run_checkpoint.py').read_bytes()
    after = (ROOT / 'scripts/run_checkpoint.py').read_bytes()
    assert outside_steps(before) == outside_steps(after)
    # Falsify the equality with a non-step change, not a plan change it excludes.
    changed = after + b'\nrepair_control = True\n'
    assert outside_steps(before) != outside_steps(changed)
    fixture = json.loads((ROOT / 'scripts/tests/fixtures/checkpoint_commands_before.json').read_text())
    assert fixture['source'] == pin(before)
    assert subprocess.check_output(['git', 'show', fixture['source_commit'] + ':scripts/run_checkpoint.py'],
                                   cwd=ROOT) == before
    assert (ROOT / 'scripts/tests/test_run_checkpoint.py').read_bytes() == (OUT / 'original_test_run_checkpoint.py').read_bytes()
    previous = subprocess.check_output(['git', 'show', 'HEAD:LIVE_STATUS.md'], cwd=ROOT).decode()
    current = (ROOT / 'LIVE_STATUS.md').read_text()

    def status(text):
        return text[text.index('## Current status'):text.index('\n## 2026-')]

    assert status(previous) == status(current)
    entries = []
    for name in ('CHANGELOG.md', 'DEV_NOTES.md', 'LIVE_STATUS.md'):
        text = (ROOT / name).read_text()
        start = text.index('## 2026-10-25 — Checkpoint browser/reference repair')
        end = text.index('\n## ', start + 1)
        entries.append(text[start:end])
    assert len(set(entries)) == 1
    reader = runpy.run_path(str(ROOT / 'docs/tasks/artifacts/dev-tooling/verify_documentation_artifact.py'),
                            run_name='repair_final_reader')
    manifest = {name: pin(data) for name, data in reader['manifest'](ROOT / 'docs/book/book').items()}
    assert manifest == json.loads((OUT / 'publication/artifact_manifest.json').read_text())
    assert not (ROOT / 'target/api-reference-build/.xtask-api.lock').exists()
    report = dict(returncode=0, unchanged_ast_outside_steps=True,
                  non_step_fault_detected=True, original_fixture_and_git_source_exact=True,
                  identical_tests_before_after=True, permanent_status_unchanged=True,
                  identical_live_entry=pin(entries[0].encode()),
                  current_book_matches_qualified_manifest=True, writer_lock_absent=True)
    with destination.open('x') as stream:
        stream.write(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, indent=2))


if __name__ == '__main__':
    main()
