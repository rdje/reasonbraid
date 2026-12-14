"""Current selective compiler cleanup; original predicates and fresh native scope.

Owner: GENERATED-ARTIFACTS.5.5.1 / REASONBRAID-CLEANUP-0022.
No historical output namespace or other checkout is writable through this recipe.
"""
from collections import Counter
from contextlib import contextmanager
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import unittest

ROOT=Path(__file__).resolve().parents[5]
BASE=ROOT/'docs/tasks/artifacts/peer-collab/cleanup_2026_11_05/operation.py'
OUT=ROOT/'target/cleanup_2026-11-24/compiler-sweep'
TEST=ROOT/'scripts/tests/test_compiler_cleanup_2026_11_24.py'
LIVE_CLI='target/debug/rb'
CANDIDATES=tuple(f'{parent}/{kind}' for parent in (
    'target/debug','target/cargo-build/debug','target/cargo-build/release')
    for kind in ('deps','incremental'))
CITATION=re.compile('(?:'+'|'.join(re.escape(p) for p in CANDIDATES)
                    +r')/[A-Za-z0-9_.+-]+(?:/[A-Za-z0-9_.+-]+)*')


def checked_output(out):
    relative=Path(out).relative_to(ROOT)
    assert relative.as_posix().startswith('target/cleanup_2026-11-24/')
    assert all(part not in ('','.','..') for part in relative.parts)
    current=ROOT
    device=ROOT.stat().st_dev
    for part in relative.parts:
        child=current/part
        try:
            metadata=child.lstat()
        except FileNotFoundError:
            break
        assert (stat.S_ISDIR(metadata.st_mode) and metadata.st_dev==device
                and metadata.st_uid==os.getuid()),str(relative)
        current=child
    top=subprocess.check_output(['git','-C',str(current),'rev-parse','--show-toplevel'],
        env=dict(os.environ,GIT_OPTIONAL_LOCKS='0'),text=True).strip()
    assert Path(top).resolve()==ROOT,'output crosses a repository boundary'
    return Path(out)


def active_handles(text, root=ROOT, protected_executables=()):
    """Native names only; prefix boundaries include both intermediate parents."""
    parents=tuple(str(root/p) for p in ('target/debug','target/cargo-build'))
    protected={str(root/name) for name in protected_executables}
    return [line[1:] for line in text.splitlines() if line.startswith('n') and line[1:] not in protected
            and any(line[1:]==p or line[1:].startswith(p+'/') for p in parents)]


def live_cli_identity(op):
    """Pin the known live executable, which is outside every candidate root."""
    assert not any(LIVE_CLI==path or LIVE_CLI.startswith(path+'/') for path in CANDIDATES)
    parent,name=LIVE_CLI.rsplit('/',1)
    try:
        with op.cache.directory(ROOT,parent) as directory:
            descriptor=os.open(name,os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK,dir_fd=directory)
            with os.fdopen(descriptor,'rb') as executable:
                before=os.fstat(executable.fileno())
                assert stat.S_ISREG(before.st_mode)
                assert before.st_dev==ROOT.stat().st_dev and before.st_uid==os.getuid()
                digest=hashlib.file_digest(executable,'sha256').hexdigest()
                identity=op.cache.identity(before)
                assert op.cache.identity(os.fstat(executable.fileno()))==identity
                assert op.cache.identity(os.stat(name,dir_fd=directory,follow_symlinks=False))==identity
                return dict(path=LIVE_CLI,identity=identity,sha256=digest)
    except FileNotFoundError:
        return None


def binding(op):
    command=['git','grep','-l','-F']
    for name in CANDIDATES:
        command.extend(('-e',name+'/'))
    result=subprocess.run(command,cwd=ROOT,capture_output=True,text=True)
    assert result.returncode in (0,1),result.stderr
    sources,references={},set()
    for name in result.stdout.splitlines():
        path=ROOT/name
        assert path.is_file() and not path.is_symlink(),name
        sources[name]=op.cache.digest(path)
        references.update(CITATION.findall(path.read_text(errors='replace')))
    producers=(Path(__file__),BASE,Path(op.cache.__file__),Path(op.controls.__file__),
               Path(op.protect.__file__),TEST)
    return dict(custody=str(op.PROOF.relative_to(ROOT)),
        head=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),
        candidates=list(CANDIDATES),
        live_cli=live_cli_identity(op),
        producers={str(p.relative_to(ROOT)):op.cache.digest(p) for p in producers},
        citation_sources=sources,
        references={name:os.path.lexists(ROOT/name) for name in sorted(references)})


@contextmanager
def operation(out=OUT):
    out=checked_output(out)
    spec=importlib.util.spec_from_file_location('_current_compiler_cleanup_base',BASE)
    op=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(op)
    op.OUT=out
    op.PROOF=out/'compiler-1'
    op.CANDIDATES=CANDIDATES
    op.CITATION=CITATION
    op.binding=lambda:binding(op)
    previous_out=op.cache.OUT
    previous_native=op.cache.native_guard
    op.cache.OUT=out
    def native_guard(output,label):
        frozen=json.loads((output/'binding.json').read_text())['live_cli']
        assert live_cli_identity(op)==frozen,'protected live executable changed'
        protected=(LIVE_CLI,) if frozen is not None else ()
        result=previous_native(output,label,protected_executables=protected)
        raw=json.loads((output/(label+'.json')).read_text())
        active=active_handles(raw['handles'],protected_executables=protected)
        assert not active,('compiler-cache handles alive',active)
        return dict(result,candidate_handles=0,candidates=list(CANDIDATES),protected_executables=list(protected))
    op.cache.native_guard=native_guard
    try:
        yield op
    finally:
        op.cache.native_guard=previous_native
        op.cache.OUT=previous_out


def review(op):
    meta=json.loads((op.PROOF/'manifest.json').read_text())
    assert meta['candidates']==list(CANDIDATES)
    assert meta['manifest_sha256']==op.cache.digest(op.PROOF/'manifest.jsonl.gz')
    counts,sizes,keeps=Counter(),Counter(),Counter()
    roots={p:{'files':0,'logical_bytes':0,'retained_entries':0} for p in CANDIDATES}
    for row in op.cache.records(op.PROOF):
        path=Path(row['path'])
        root=next(p for p in CANDIDATES if row['path']==p or row['path'].startswith(p+'/'))
        if row['keep']:
            keeps[root]+=1
            roots[root]['retained_entries']+=1
        elif not row['directory']:
            assert row['identity']['links']==1
            kind=path.suffix or 'executable-name'
            counts[kind]+=1
            sizes[kind]+=row['identity']['bytes']
            roots[root]['files']+=1
            roots[root]['logical_bytes']+=row['identity']['bytes']
    result=dict(selected_files=sum(counts.values()),selected_logical_bytes=sum(sizes.values()),
        retained_entries=sum(keeps.values()),roots=roots,
        kinds={k:dict(files=counts[k],logical_bytes=sizes[k]) for k in sorted(counts)},
        scope='frozen selective single-link compiler metadata; not exclusive APFS recovery')
    op.cache.save(op.PROOF/'selection-review.json',result)
    print(json.dumps(result,indent=2),flush=True)


def control_action(op,attempt):
    sys.path.insert(0,str(ROOT/'scripts/tests'))
    from test_compiler_cleanup_2026_11_24 import CurrentCleanupControls
    # The unchanged historical assertions deliberately describe two fixture
    # roots. Qualify those original premises, then the six-root extension.
    current_candidates=op.CANDIDATES
    try:
        op.CANDIDATES=('target/debug/deps','target/debug/incremental')
        suite=unittest.TestSuite(unittest.defaultTestLoader.loadTestsFromTestCase(cls) for cls in (
            op.controls.CacheControls,op.BindingControls,op.SelectiveControls))
        original=unittest.TextTestRunner(verbosity=2).run(suite)
    finally:
        op.CANDIDATES=current_candidates
    current=unittest.TextTestRunner(verbosity=2).run(
        unittest.defaultTestLoader.loadTestsFromTestCase(CurrentCleanupControls))
    passed=original.wasSuccessful() and current.wasSuccessful()
    path=op.controls_record(op.OUT,attempt)
    path.parent.mkdir(exist_ok=True)
    op.cache.save(path,dict(exit_code=0 if passed else 1,tests=original.testsRun+current.testsRun,
        binding=op.binding(),finished_at=op.cache.now()))
    return 0 if passed else 1


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action',choices=('controls','freeze','review','protect-before','retire',
                                        'residue','protect-after','qualify'))
    parser.add_argument('--attempt',type=int,default=1)
    parser.add_argument('--confirm',action='store_true')
    args=parser.parse_args()
    assert args.attempt>0
    with operation() as op:
        op.OUT.mkdir(parents=True,exist_ok=True)
        op.PROOF=op.OUT/f'compiler-{args.attempt}'
        if args.action=='controls':
            return control_action(op,args.attempt)
        if args.action=='review':
            review(op)
            return 0
        if args.action in ('protect-after','qualify'):
            frozen=json.loads((op.PROOF/'binding.json').read_text())['live_cli']
            assert live_cli_identity(op)==frozen,'protected live executable changed'
        # The unchanged published main owns locking, binding, complete validation,
        # no-follow/identity unlinks, native guard, protection and exact residue.
        sys.argv=[str(Path(__file__).relative_to(ROOT)),args.action,'--attempt',str(args.attempt)]
        if args.confirm:
            sys.argv.append('--confirm')
        return op.main()


if __name__=='__main__':
    raise SystemExit(main())
