"""DOC0304: native cross-crate link loss and selected-directory control."""
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import urlsplit
import hashlib
import json
import os
import posixpath
import runpy
import subprocess

ROOT = Path(__file__).resolve().parents[4]
BASE = ROOT / 'target/peer_prune_window_r0758/confirmation/reference'
OUT = BASE / 'link_probe'
GRAPH = runpy.run_path(str(ROOT / 'docs/tasks/artifacts/dev-tooling/verify_documentation_artifact.py'))


def pin(data):
    return dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())


def references(files):
    return {name: Counter(GRAPH['Flat'](data.decode()).refs)
            for name, data in files.items() if name.endswith('.html')}


def local(page, reference):
    kind, raw = reference
    url = urlsplit(raw)
    if url.scheme or url.netloc or not url.path:
        return None
    return posixpath.normpath(posixpath.join(posixpath.dirname(page), url.path))


def population():
    old = GRAPH['manifest'](BASE / 'before/source')
    new = GRAPH['manifest'](BASE / 'artifact/api')
    new.pop('reasonbraid-api-owner.txt')
    # Publication's root backlink has no effect on individual library pages.
    before, after = references(old), references(new)
    removed, added = [], []
    for name in sorted(before.keys() & after.keys()):
        if name == 'index.html':
            continue
        for counter, rows in ((before[name] - after[name], removed),
                              (after[name] - before[name], added)):
            for reference, count in counter.items():
                target = local(name, reference)
                if target:
                    rows.append(dict(page=name, attribute=reference[0],
                                     url=reference[1], target=target, count=count,
                                     target_exists=target in new))
    report = dict(removed=removed, added=added,
                  removed_occurrences=sum(row['count'] for row in removed),
                  added_occurrences=sum(row['count'] for row in added),
                  before_manifest={n: pin(d) for n, d in old.items()},
                  after_manifest={n: pin(d) for n, d in new.items()})
    (OUT / 'population.json').write_text(json.dumps(report, indent=2) + '\n')
    return dict(removed_occurrences=report['removed_occurrences'],
                added_occurrences=report['added_occurrences'],
                pages=len({row['page'] for row in removed}),
                removed_target_roots=sorted({row['target'].split('/')[0] for row in removed}),
                all_removed_targets_exist=all(row['target_exists'] for row in removed))


def main():
    assert not OUT.exists(), 'retain any earlier probe'
    OUT.mkdir()
    native = json.loads((BASE / 'final_verified.json').read_text())
    assert native['returncode'] == 0
    environment = dict(os.environ, CARGO_NET_OFFLINE='true', CARGO_BUILD_JOBS='1', RUSTDOCFLAGS='-D warnings')
    environment.pop('CARGO_BUILD_TARGET', None)
    workspace = OUT / 'workspace'
    sources = {
        'Cargo.toml': '[workspace]\nmembers=["a-consumer","z-base"]\nresolver="2"\n',
        'a-consumer/Cargo.toml': '[package]\nname="a-consumer"\nversion="0.1.0"\nedition="2021"\n[dependencies]\nz-base={path="../z-base"}\n',
        'a-consumer/src/lib.rs': '//! Cross-crate link consumer.\npub fn accept(value: z_base::Token) -> z_base::Token { value }\n',
        'z-base/Cargo.toml': '[package]\nname="z-base"\nversion="0.1.0"\nedition="2021"\n',
        'z-base/src/lib.rs': '//! Cross-crate link provider.\npub struct Token;\n',
    }
    for name, data in sources.items():
        path = workspace / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(data)
    records = []

    def command(label, args):
        start = datetime.now(timezone.utc).isoformat()
        result = subprocess.run(args, cwd=workspace, env=environment, capture_output=True)
        raw = result.stdout + result.stderr
        (OUT / (label + '.log')).write_bytes(raw)
        record = dict(label=label, command=args, returncode=result.returncode,
                      started_at=start, raw=pin(raw))
        records.append(record)
        (OUT / 'commands.json').write_text(json.dumps(records, indent=2) + '\n')
        assert result.returncode == 0, raw.decode(errors='replace')

    command('lock', ['cargo', 'generate-lockfile', '--offline'])
    command('rustdoc_version', ['rustdoc', '--version'])
    population_report = population()
    cases = {}
    for label, seeded in [('unseeded', False), ('seeded', True)]:
        target = OUT / label
        if seeded:
            for crate in ('a_consumer', 'z_base'):
                (target / 'doc' / crate).mkdir(parents=True)
        relative_target = os.path.relpath(target, workspace)
        command(label, ['cargo', 'doc', '--locked', '--offline', '--no-deps', '--lib',
                        '--target-dir', relative_target, '--package', 'a-consumer', '--package', 'z-base'])
        files = GRAPH['manifest'](target / 'doc')
        page = files['a_consumer/fn.accept.html']
        anchors = GRAPH['Flat'](page.decode()).anchors
        expected = '../z_base/struct.Token.html'
        count = anchors.count(expected)
        cases[label] = dict(seed_directories=seeded, target_exists='z_base/struct.Token.html' in files,
                            token_links=count, page=pin(page),
                            signature_link_check=count == 2)
        (OUT / (label + '_manifest.json')).write_text(json.dumps({n: pin(d) for n, d in files.items()}, indent=2) + '\n')
    report = dict(returncode=0, population=population_report, cases=cases,
                  sources={n: pin(d.encode()) for n, d in sources.items()},
                  producer=pin(Path(__file__).read_bytes()),
                  original_final=pin((BASE / 'final_verified.json').read_bytes()),
                  source='https://doc.rust-lang.org/rustdoc/write-documentation/the-doc-attribute.html#html_root_url',
                  contract='rustdoc links locally when the external crate has local documentation; no html_root_url is added')
    (OUT / 'probe_result.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, indent=2))
    assert cases['unseeded']['target_exists'] and cases['seeded']['target_exists']
    assert not cases['unseeded']['signature_link_check'], 'hypothesis not reproduced; retain result'
    assert cases['seeded']['signature_link_check'], 'directory control did not restore links'


if __name__ == '__main__':
    main()
