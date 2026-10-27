"""Observe native reply rights in a fresh isolated child; this is not a gate.

Only controlled socket/pipe descriptors are transferred. The child limits and
examines its own FD table and drains received duplicates before exit. Results
describe the selected runtime, never certify another platform or Node/VM path.
"""
import json
from pathlib import Path
import subprocess
import sys


SOURCE = r'''
import array,json,os,resource,socket,sys
resource.setrlimit(resource.RLIMIT_NOFILE,(128,128))
def live():
    result={}
    for fd in range(128):
        try: held=os.fstat(fd)
        except OSError: continue
        result[fd]=((held.st_dev,held.st_ino),os.get_inheritable(fd))
    return result
observations=[]
for mode in ('recv','recvmsg-zero','recvmsg-rights','pipe'):
    imported={}
    if mode=='pipe':
        reader,writer=os.pipe()
        sockets=()
    else:
        sender,receiver=socket.socketpair()
        sockets=(sender,receiver)
    try:
        baseline=live()
        if mode=='pipe':
            expected={baseline[reader][0],baseline[writer][0]}
            os.write(writer,b'x')
        else:
            expected={baseline[sender.fileno()][0],baseline[receiver.fileno()][0]}
            sender.sendmsg([b'x'],[(socket.SOL_SOCKET,socket.SCM_RIGHTS,
                array.array('i',[sender.fileno(),receiver.fileno()]))])
        after_send=live()
        ancillary=[];flags=None
        if mode=='pipe': data=os.read(reader,1)
        elif mode=='recv': data=receiver.recv(1)
        else:
            size=0 if mode=='recvmsg-zero' else socket.CMSG_SPACE(8)
            data,ancillary,flags,_=receiver.recvmsg(1,size)
        after=live()
        imported={fd:value for fd,value in after.items() if fd not in baseline}
        if any(value[0] not in expected for value in imported.values()):
            raise AssertionError('unowned native FD identity')
        reported=[]
        for level,kind,body in ancillary:
            if (level,kind)!=(socket.SOL_SOCKET,socket.SCM_RIGHTS):
                raise AssertionError('unexpected native ancillary type')
            rights=array.array('i');rights.frombytes(body)
            reported.extend(rights)
        if not set(reported)<=set(imported):
            raise AssertionError('reported rights are not new owned descriptors')
        row={'mode':mode,'data_matches':data==b'x','flags':flags,
             'new_before_receive':len(set(after_send)-set(baseline)),
             'new_after_receive':len(imported),'reported_rights':len(reported),
             'inheritable_received':sum(value[1] for value in imported.values()),
             'originals_unchanged':all(after.get(fd)==value for fd,value in baseline.items())}
        for fd in imported: os.close(fd)
        remaining=live()
        row['received_drained']=not any(fd in remaining for fd in imported)
        imported={}
        observations.append(row)
    finally:
        for fd in imported: os.close(fd)
        if mode=='pipe': os.close(reader);os.close(writer)
        else:
            for owned in sockets: owned.close()
print(json.dumps({'protocol':1,'platform':sys.platform,'python':sys.version.split()[0],
                  'os_release':os.uname().release,'machine':os.uname().machine,
                  'observations':observations}))
'''


def observe():
    """Return actual observations; successful probing does not mean safe recv."""
    result = subprocess.run([sys.executable,'-I','-B','-S','-c',SOURCE],
        cwd=Path(__file__).resolve().parents[1],capture_output=True,timeout=5,check=True)
    return json.loads(result.stdout)


def main():
    print(json.dumps(observe(),indent=2))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
