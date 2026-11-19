"""Read the authored original checkpoint commands without executing historical code."""
import ast
import hashlib
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
UNIT = 'REASONBRAID-DOC-0311'
SUBJECT = UNIT + ' (leaf PEER-COLLAB.4.3.2.2.2.3.37.2):'
SOURCE = 'scripts/run_checkpoint.py'
PIN = {'bytes': 13488,
       'sha256': '7f4122107da8366d6eb339e47d83278098d970060f7a25cb3321eb25fa3db005'}


def resolve(root, subject):
    records = subprocess.check_output(
        ['git', 'log', '--format=%H%x00%s', '--fixed-strings', '--grep=' + subject],
        cwd=root, text=True).splitlines()
    revisions = []
    for record in records:
        revision, separator, title = record.partition('\0')
        if separator and title.startswith(subject + ' '):
            revisions.append(revision)
    if len(revisions) != 1 or not re.fullmatch(r'[0-9a-f]{40}', revisions[0]):
        raise ValueError('one named checkpoint source subject required')
    return revisions[0]


def source(root=ROOT):
    revision = resolve(root, SUBJECT)
    body = subprocess.check_output(['git', 'show', revision + ':' + SOURCE], cwd=root)
    if {'bytes': len(body), 'sha256': hashlib.sha256(body).hexdigest()} != PIN:
        raise ValueError('complete original checkpoint source identity changed')
    return body


def literal_commands(source):
    """Extract only the reviewed eight literal Step declarations, never run Python."""
    try:
        tree = ast.parse(source)
    except SyntaxError as error:
        raise ValueError('parseable original checkpoint source required') from error
    bindings = [node for node in ast.walk(tree) if isinstance(node, ast.Name)
                and isinstance(node.ctx, ast.Store) and node.id == 'STEPS']
    other_bindings = [node for node in ast.walk(tree)
        if (isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)) and node.name == 'STEPS')
        or (isinstance(node, ast.alias) and (node.asname or node.name.split('.')[0]) == 'STEPS')]
    declarations = [node for node in tree.body if isinstance(node, ast.AnnAssign)
                    and isinstance(node.target, ast.Name) and node.target.id == 'STEPS']
    if len(bindings) != 1 or other_bindings or len(declarations) != 1:
        raise ValueError('one module-level annotated checkpoint STEPS binding required')
    steps = declarations[0].value
    if not isinstance(steps, ast.Tuple) or len(steps.elts) != 8:
        raise ValueError('eight original checkpoint declarations required')
    commands = {}
    for node in steps.elts:
        if (not isinstance(node, ast.Call) or not isinstance(node.func, ast.Name) or node.func.id != 'Step'
                or len(node.args) != 2 or len(node.keywords) > 1
                or any(keyword.arg != 'unset' for keyword in node.keywords)):
            raise ValueError('reviewed literal Step(name, argv, unset=...) required')
        try:
            name, argv = (ast.literal_eval(value) for value in node.args)
            unset = ast.literal_eval(node.keywords[0].value) if node.keywords else ()
        except (ValueError, TypeError) as error:
            raise ValueError('literal checkpoint command values required') from error
        if (type(name) is not str or not re.fullmatch(r'[0-9]{2}-[a-z][a-z-]*', name) or name in commands
                or type(argv) is not tuple or not argv or any(type(value) is not str or not value for value in argv)
                or type(unset) is not tuple or any(type(value) is not str or not re.fullmatch(r'[A-Z_][A-Z0-9_]*', value) for value in unset)
                or len(set(unset)) != len(unset)):
            raise ValueError('unique original command IDs and typed argv/unset tuples required')
        commands[name] = {'argv': list(argv), 'unset': list(unset)}
    if list(commands) != sorted(commands):
        raise ValueError('original checkpoint command order required')
    return commands



def commands(root=ROOT):
    return literal_commands(source(root))
