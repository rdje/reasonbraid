"""Known public fcntl call, blocked by the owned controller's record lock."""
import fcntl
import json
import os
from pathlib import Path
import struct

root = Path('target/peer_plain_replay_r0753/fcntl_reference')
opened = os.open(root / 'lock', os.O_RDWR | os.O_NOFOLLOW)
if opened != 9:
    os.dup2(opened, 9, inheritable=False)
    os.close(opened)
arguments = struct.pack('@qqihh', 0, 0, 0, fcntl.F_WRLCK, os.SEEK_SET)
assert len(arguments) == 24 and fcntl.F_SETLKW == 9
metadata = os.fstat(9)
ready = {'pid': os.getpid(), 'fd': 9, 'command': fcntl.F_SETLKW,
         'device': metadata.st_dev, 'inode': metadata.st_ino,
         'argument_bytes': arguments.hex()}
(root / 'ready.next').write_text(json.dumps(ready))
os.replace(root / 'ready.next', root / 'ready.json')
result = fcntl.fcntl(9, fcntl.F_SETLKW, arguments)
assert isinstance(result, bytes) and len(result) == 24
(root / 'done.json').write_text(json.dumps({'completed': True, 'result_bytes': len(result)}))
os.close(9)
