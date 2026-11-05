"""Diagnostic-only host PATH shim; fixed source unchanged, not qualification."""
from pathlib import Path
import fcntl, json, os, runpy, stat, sys, time
root = next((p for p in Path(__file__).resolve().parents if (p / 'CLAUDE.md').is_file()))
args = sys.argv[1:]
if len(args) != 4 or args[:3] != ['-I', '-B', '-S'] or (not Path(args[3]).name.startswith('harness_')):
    os.execv(sys.executable, [sys.executable, *args])
script = Path(args[3])
output = root / 'target/ci-repair_2026-11-05/broker-startup-trace.jsonl'

def describe(e):
    result = {
        'type': type(e).__module__ + '.' + type(e).__qualname__,
        'errno': getattr(e, 'errno', None),
        'message': str(e)[:1000],
    }
    if isinstance(e, BaseExceptionGroup):
        result['exceptions'] = [describe(x) for x in e.exceptions[:16]]
    return result

def record(event, **fields):
    row = {
        'pid': os.getpid(),
        'event': event,
        'script': script.name,
        'time_ns': time.monotonic_ns(),
        **fields,
    }
    fd = os.open(output, os.O_WRONLY | os.O_CREAT | os.O_APPEND | os.O_CLOEXEC | os.O_NOFOLLOW, 0o600)
    try:
        os.write(fd, (json.dumps(row, sort_keys=True) + '\n').encode())
    finally:
        os.close(fd)
sys.path.insert(0, str(root / 'scripts'))
import harness_guest_source_bridge as bridge
stdio_original = bridge.require_fixed_stdio

def require_fixed_stdio():
    try:
        return stdio_original()
    except BaseException as error:
        fds = []
        for name in os.listdir('/dev/fd'):
            if not name.isdecimal() or int(name) <= 2:
                continue
            fd = int(name)
            try:
                flags = fcntl.fcntl(fd, fcntl.F_GETFD)
                held = os.fstat(fd)
                try:
                    path = fcntl.fcntl(fd, fcntl.F_GETPATH, bytes(1024)).split(b'\x00', 1)[0].decode(errors='replace')
                except (AttributeError, OSError):
                    path = None
                fds.append({
                    'fd': fd,
                    'flags': flags,
                    'type': stat.S_IFMT(held.st_mode),
                    'dev': held.st_dev,
                    'inode': held.st_ino,
                    'access': fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE,
                    'native_path': path,
                })
            except OSError:
                continue
        record('original-fixed-stdio-error', error=describe(error), extra_descriptors=fds)
        raise
bridge.require_fixed_stdio = require_fixed_stdio
import harness_managed_control as control
original = control.guest_control

def guest_control():
    record('before-original-guest-control')
    try:
        result = original()
    except BaseException as error:
        record('original-guest-control-error', error=describe(error))
        raise
    record('original-guest-control-returned')
    return result
control.guest_control = guest_control
sys.argv = [str(script)]
try:
    runpy.run_path(str(script), run_name='__main__')
except SystemExit as error:
    record('main-exit', code=error.code)
    raise
except BaseException as error:
    record('main-error', error=describe(error))
    raise
