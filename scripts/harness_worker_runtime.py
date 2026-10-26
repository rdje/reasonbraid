"""Held current interpreter and one isolated public compatibility query.

Installed interpreter/libraries are required read-only OS/toolchain inputs.
Their administrators are trusted; this grants no worker/Node origin or spend.
"""

import time
import threading

from harness_inference_broker import strict_json
import harness_private_store as store
from harness_runtime_dependencies import Executable, admitted

PROBE = ("import json,sys; print(json.dumps({'implementation':sys.implementation.name,"
         "'version':list(sys.version_info[:3]),'isolated':bool(sys.flags.isolated),"
         "'no_site':bool(sys.flags.no_site),'ignore_environment':bool(sys.flags.ignore_environment),"
         "'no_bytecode':bool(sys.dont_write_bytecode)}))")
FIELDS = {'implementation', 'version', 'isolated', 'no_site', 'ignore_environment', 'no_bytecode'}


class WorkerPythonRuntime:
    """Hold current installed Python and its own consumed public query result.

    Python3.11+ is the project minimum. A reported compatible version/flags is
    not complete worker, module/import, library or actual launcher qualification.
    """

    def __init__(self, work, *, deadline, cancel=None):
        self._executable = None
        self._deadline, self._cancel = deadline, cancel
        try:
            self._admitted()
            self._executable = Executable('worker-python')
            raw = self._executable.query(['-I', '-B', '-S', '-c', PROBE], work,
                                          deadline=deadline, cancel=cancel)
            self._admitted()
            if type(raw) is not bytes or not 0 < len(raw) <= 1024:
                raise store.Refused('bounded isolated interpreter query required')
            value = strict_json(raw)
            if type(value) is not dict or set(value) != FIELDS:
                raise store.Refused('fixed isolated interpreter metadata required')
            version = value['version']
            if (value['implementation'] != 'cpython' or type(version) is not list or len(version) != 3
                    or any(type(part) is not int or not 0 <= part <= 65535 for part in version)
                    or version[0] != 3 or version[1] < 11
                    or any(value[name] is not True for name in FIELDS - {'implementation', 'version'})):
                raise store.Refused('compatible isolated interpreter required')
            self._version = tuple(version)
            self.check()
        except (store.Refused, OSError, TypeError, ValueError):
            self.close()
            raise store.Refused('protected worker interpreter refused') from None
        except BaseException:
            self.close()
            raise

    def _admitted(self):
        admitted(self._deadline, self._cancel)
        if (self._deadline - time.monotonic() > 5
                or (self._cancel is not None and type(self._cancel) is not threading.Event)):
            raise store.Refused('finite interpreter query admission required')

    def check(self):
        if self._executable is None:
            raise store.Refused('closed worker interpreter')
        self._executable.check()

    @property
    def path(self):
        self.check()
        return self._executable.path

    @property
    def version(self):
        return self._version

    def receipt(self):
        self.check()
        return {'scope': 'current-isolated-interpreter-query', 'version': list(self._version),
                'public_queries': 1, 'worker_starts': 0, 'provider_requests': 0,
                'launch_qualified': False, 'authorization_qualified': False}

    def close(self):
        if self._executable is not None:
            self._executable.close()
            self._executable = None

    def __repr__(self):
        return '<WorkerPythonRuntime held public query>'

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()
