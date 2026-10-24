"""Run fresh sequential focused Rust gates on the frozen R0757 inputs."""
from datetime import datetime,timezone
from pathlib import Path
import hashlib
import json
import os
import subprocess
import time

ROOT=Path(__file__).resolve().parents[4]
OUT=ROOT/'target/peer_prune_r0757/repair'
BANK=json.loads((OUT/'inputs.json').read_text())
def verify():
    for name,expected in BANK['inputs'].items():
        data=(ROOT/name).read_bytes()
        assert dict(bytes=len(data),sha256=hashlib.sha256(data).hexdigest())==expected,name
    for name,expected in BANK['historical_producers'].items():
        data=(ROOT/name).read_bytes()
        assert dict(bytes=len(data),sha256=hashlib.sha256(data).hexdigest())==expected,name

def save(value):
    (OUT/'rust_gates.json').write_text(json.dumps(value,indent=2)+'\n')

assert json.loads((OUT/'focused_verified.json').read_text())['actual_consumed_exit']==0
assert json.loads((OUT/'native/native_closed.json').read_text())['cluster_removed'] is True
commands=[
 ('strict_clippy',['cargo','clippy','--locked','-p','reasonbraid-server','--all-targets','--','-D','warnings']),
 ('library',['cargo','test','--locked','-p','reasonbraid-server','--lib']),
 ('fmt',['cargo','fmt','--all','--','--check']),
]
results=[]
for name,argv in commands:
    verify()
    row=dict(gate=name,argv=argv,started_at=datetime.now(timezone.utc).isoformat(),driver_pid=os.getpid(),state='running')
    results.append(row);save(results);start=time.monotonic()
    path=OUT/(name+'.log')
    with path.open('wb') as log:
        child=subprocess.Popen(argv,cwd=ROOT,stdout=log,stderr=subprocess.STDOUT)
        row['child_pid']=child.pid;save(results)
        code=child.wait()
    verify()
    data=path.read_bytes()
    row.update(state='completed',returncode=code,elapsed_seconds=time.monotonic()-start,finished_at=datetime.now(timezone.utc).isoformat(),output=dict(path=path.relative_to(ROOT).as_posix(),bytes=len(data),sha256=hashlib.sha256(data).hexdigest()))
    save(results)
    print(f'{name}: rc={code} elapsed={row["elapsed_seconds"]:.3f}s',flush=True)
    if code:raise SystemExit(code)
print('all three fresh Rust gates consumed rc=0',flush=True)
