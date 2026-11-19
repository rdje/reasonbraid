"""Capture the controlled blocked call and detach, without interpreting x0/x1."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import lldb

root = Path('target/peer_plain_replay_r0753/fcntl_reference')
ready = json.loads((root / 'ready.json').read_text())
preflight = json.loads((root / 'preflight.json').read_text())
process = lldb.debugger.GetSelectedTarget().GetProcess()
result = {'qualified': False, 'pid': ready['pid'], 'threads': []}
try:
    assert process.IsValid() and process.GetProcessID() == ready['pid']
    assert process.GetState() == lldb.eStateStopped
    row = subprocess.check_output(
        ['ps', '-p', str(ready['pid']), '-o', 'pid=,ppid=,lstart=,command='],
        text=True, env=dict(os.environ, LC_ALL='C'), timeout=5).strip().split(None, 7)
    assert ' '.join(row[2:7]) == preflight['start']
    assert hashlib.sha256(row[7].encode()).hexdigest() == preflight['argv_sha256']
    for thread in process:
        frame = thread.GetFrameAtIndex(0)
        if frame.GetFunctionName() == '__fcntl':
            registers = {}
            for name in ('x0', 'x1', 'x2'):
                value = frame.FindRegister(name)
                assert value.IsValid() and value.GetValue() is not None
                registers[name] = int(value.GetValue(), 0)
            result['threads'].append({'index': thread.GetIndexID(), 'registers': registers})
    result['qualified'] = len(result['threads']) == 1
except Exception as error:
    result['error'] = str(error)
finally:
    if process.IsValid() and process.GetState() == lldb.eStateStopped:
        detached = process.Detach()
        result['detached'] = detached.Success()
    else:
        result['detached'] = False
    result['qualified'] = result['qualified'] and result['detached']
    (root / 'observed.json').write_text(json.dumps(result, indent=2) + '\n')
    print('FCNTL_REFERENCE ' + json.dumps(result), flush=True)
