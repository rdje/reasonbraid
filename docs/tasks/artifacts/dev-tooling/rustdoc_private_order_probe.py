from pathlib import Path
import subprocess, json, time, hashlib
ROOT = Path.cwd()
OUT = ROOT / 'target/dev_tooling/docs_confirmation/order_probe_private'
OUT.mkdir()
history = []
for name in ('alpha', 'beta'):
    (OUT / (name + '.rs')).write_text(f'//! Public {name} search probe.\npub struct {name.title()};\npub fn {name}(value: Vec<u8>) -> Vec<u8> {{ value }}\n')
(OUT / 'alpha.rs').write_text('//! Private-type signature metadata probe.\nmod hidden { pub struct Hidden; }\npub struct Holder { pub value: hidden::Hidden }\npub fn opaque(_: hidden::Hidden) -> bool { true }\n')
for order in [('alpha', 'beta'), ('beta', 'alpha')]:
    group = '-'.join(order)
    doc = OUT / group
    doc.mkdir()
    for name in order:
        command = ['python3', '-B', 'scripts/project_env.py', 'rustdoc', '--edition=2021', '--crate-name', name, '--deny', 'warnings', str((OUT / (name + '.rs')).relative_to(ROOT)), '--out-dir', str(doc.relative_to(ROOT))]
        start = time.monotonic()
        with (OUT / (group + '_' + name + '.log')).open('wb') as log:
            r = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT)
        row = dict(group=group, crate=name, command=command, returncode=r.returncode, elapsed=time.monotonic() - start)
        history.append(row)
        (OUT / 'results.json').write_text(json.dumps(history, indent=2) + '\n')
        print(json.dumps(row), flush=True)
        assert r.returncode == 0
files = lambda root: {p.relative_to(root).as_posix(): p.read_bytes() for p in root.rglob('*') if p.is_file()}
a = files(OUT / 'alpha-beta')
b = files(OUT / 'beta-alpha')
result = dict(returncode=0, scope='native documented rustdoc order control, not project tests', added=sorted(b.keys() - a.keys()), removed=sorted(a.keys() - b.keys()), changed=sorted((k for k in a.keys() & b.keys() if a[k] != b[k])), counts=[len(a), len(b)])
(OUT / 'difference.json').write_text(json.dumps(result, indent=2) + '\n')
print(json.dumps(result, indent=2))
