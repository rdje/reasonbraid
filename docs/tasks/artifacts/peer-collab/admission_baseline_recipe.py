#!/usr/bin/env python3
"""Regenerate the original admission red controls from authored Git sources."""
import ast
import hashlib
import json
from pathlib import Path
import re
import sys
import tempfile
import subprocess

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / '.githooks'))
from check_source_reviews import GitSources
from admission_predicate_comparison import resolve, ORIGINAL, CORRECTED
from pg_preparation_profiles_inputs import output_path
import historical_patch_support as support

SOURCE = 'scripts/tests/test_recruitment_census.py'
# R0739 shared-registry's _binding_module loads this literal sibling path.
# Its ordinary imports then reach census_route_documentation.py transitively.
FILE_ROOTS = ('scripts/census_get_route_binding.py',)
MEMBERS = frozenset({'gate', 'test_negative_comments_do_not_credit_the_unused_inspection_gate',
    'test_string_literals_cannot_supply_gate_calls', 'test_non_call_references_do_not_supply_a_gate',
    'test_longer_names_do_not_inherit_a_gate', 'test_method_name_does_not_credit_a_free_function_gate',
    'test_function_declaration_is_not_a_call', 'test_unused_comment_or_literal_cannot_reach_another_api_function',
    'test_following_impl_body_is_not_part_of_the_handler', 'test_real_scoped_gate_calls_retain_their_labels',
    'test_real_generic_gate_call_is_seen', 'test_literal_routes_and_modules_are_not_registered_source'})


def source_images(before, authored):
    """Select the original authored experiment, excluding four later controls."""
    old_tree, tree = ast.parse(before), ast.parse(authored)
    selected = [node for node in tree.body if isinstance(node, ast.ClassDef) and node.name == 'AdmissionMentionTests']
    anchors = [node for node in old_tree.body if isinstance(node, ast.ClassDef) and node.name == 'WriteModuleTests']
    if len(selected) != 1 or len(anchors) != 1 or any(
            isinstance(node, ast.ClassDef) and node.name == 'AdmissionMentionTests' for node in old_tree.body):
        raise ValueError('unique original and authored class boundaries required')
    if selected[0].decorator_list or anchors[0].decorator_list:
        raise ValueError('decorated historical classes require a source recipe')
    methods = [node for node in selected[0].body if isinstance(node, ast.FunctionDef)]
    names = [node.name for node in methods]
    if len(names) != len(set(names)) or not MEMBERS <= set(names):
        raise ValueError('complete unique original authored member selection required')
    lines = authored.decode().splitlines(keepends=True)
    block = lines[selected[0].lineno - 1]
    for method in methods:
        if method.name in MEMBERS:
            if method.decorator_list:
                raise ValueError('decorated historical member requires a source recipe')
            block += ''.join(lines[method.lineno - 1:method.end_lineno]) + '\n'
    block = block.rstrip('\n') + '\n'
    old_lines = before.decode().splitlines(keepends=True)
    offset = anchors[0].lineno - 1
    after = (''.join(old_lines[:offset]) + block + '\n\n' + ''.join(old_lines[offset:])).encode()
    ast.parse(after)
    return after


def verify_native(root, receipt, expected_count, *, red):
    text = (root / receipt['stderr']).read_text()
    counts = re.findall(r'^Ran (\d+) tests? in ', text, re.M)
    if counts != [str(expected_count)] or receipt['returncode'] != (1 if red else 0):
        raise ValueError('exact completed native unittest count/exit required')
    failures = re.findall(r'^FAIL: (.*)$', text, re.M)
    errors = re.findall(r'^ERROR: (.*)$', text, re.M)
    if red:
        if (len(failures) != 20 or len(errors) != 1 or 'FAILED (failures=20, errors=1)' not in text
                or any('AdmissionMentionTests.' not in name for name in failures + errors)
                or 'test_literal_routes_and_modules_are_not_registered_source' not in errors[0]):
            raise ValueError('original named twenty assertions and one literal-module error required')
    elif failures or errors or not text.rstrip().endswith('OK'):
        raise ValueError('unchanged original controls must all pass')
    return {'tests': expected_count, 'failures': failures, 'errors': errors}


def generate(root, destination, *, replay=False):
    output = output_path(root, destination)
    receipt_path = output.with_suffix('.json')
    if output.exists() or output.is_symlink() or receipt_path.exists() or receipt_path.is_symlink():
        raise ValueError('fresh patch and receipt destinations required')
    original_revision, authored_revision = resolve(root, ORIGINAL), resolve(root, CORRECTED)
    original, authored = GitSources(root, original_revision), GitSources(root, authored_revision)
    before = original.read(SOURCE)
    after = source_images(before, authored.read(SOURCE))
    work = Path(tempfile.mkdtemp(dir=output.parent, prefix='source-images-'))
    raw, published = support.patch_from_sources(work, SOURCE, before, after, blank_context=True)
    with output.open('xb') as stream:
        stream.write(published)
    (work / 'raw-canonical.patch').write_bytes(raw)
    receipt = {'original_revision': original_revision, 'authored_revision': authored_revision,
               'patch_bytes': len(published), 'patch_sha256': hashlib.sha256(published).hexdigest(),
               'raw_bytes': len(raw), 'raw_sha256': hashlib.sha256(raw).hexdigest(),
               'work': work.relative_to(root).as_posix(), 'replay_requested': replay, 'qualified': False,
               'scope': 'Source reconstruction and standalone mechanics; native Python controls only when requested. '
                        'No product/PG, worker, provider or runtime admission qualification.'}
    try:
        receipt['mechanics'] = support.apply_roundtrip(work, SOURCE, before, after, output)
        if replay:
            image = work / 'replay'
            for name, body in support.python_sources(original, SOURCE, file_roots=FILE_ROOTS).items():
                support.target_file(image, name).write_bytes(body)
            baseline = support.run_unittest(root, image, work / 'baseline')
            receipt['baseline'] = baseline
            receipt['baseline'].update(verify_native(root, baseline, 21, red=False))
            support.target_file(image, SOURCE).write_bytes(after)
            red = support.run_unittest(root, image, work / 'red')
            receipt['red'] = red
            receipt['red'].update(verify_native(root, red, 32, red=True))
        receipt['qualified'] = True
    except (OSError, ValueError, SyntaxError, subprocess.SubprocessError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        with receipt_path.open('x') as stream:
            json.dump(receipt, stream, indent=2)
            stream.write('\n')
    return receipt


def main():
    if len(sys.argv) not in (2, 3) or (len(sys.argv) == 3 and sys.argv[2] != '--replay'):
        print('usage: admission_baseline_recipe.py target/FRESH/baseline.patch [--replay]', file=sys.stderr)
        return 2
    try:
        receipt = generate(ROOT, Path(sys.argv[1]), replay=len(sys.argv) == 3)
        print('Admission baseline regenerated: ' + str({key: receipt[key] for key in ('patch_bytes', 'patch_sha256', 'qualified')}))
    except (OSError, ValueError, SyntaxError, subprocess.SubprocessError) as error:
        print(f'admission baseline regeneration refused: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
