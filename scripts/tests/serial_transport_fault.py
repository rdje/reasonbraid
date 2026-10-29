"""Selected native fault: exit the fixed broker only after actual VM cleanup.

The original VM producer, source controller and all native transport remain real.
This observer writes bounded lifecycle data, never a grant or stopped-source proof.
"""
import json
import os
from pathlib import Path
import runpy
import sys
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
import harness_guest_vm as vm
import harness_private_store as store
from harness_runtime_profile import relative_path


def main():
    script = ROOT/'scripts/harness_serial_broker_worker.py'
    if (len(sys.argv) != 6 or sys.argv[2:] != ['-I', '-B', '-S', str(script)]
            or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        raise store.Refused('fixed isolated serial transport fault required')
    destination = sys.argv[1]
    relative_path(destination)
    parent, _, name = destination.rpartition('/')
    if not parent or name != 'transport-facts.json':
        raise store.Refused('fixed private native transport facts required')
    native_run = vm.run

    def run(*args, **options):
        stdout, stderr, report = native_run(*args, **options)
        child = report['child']
        if (child['outcome'] != 'completed' or child['child_exit'] != 0
                or any(child[key] is not True for key in (
                    'direct_child_reaped', 'group_signals_confirmed', 'output_complete'))
                or report['input_reverified'] is not True
                or report['original_deadline_applied'] is not True):
            raise store.Refused('actual completed and consumed VM required before fault')
        facts = {'actual_vm_returned': True, 'direct_child_reaped': True,
                 'group_signals_confirmed': True, 'output_complete': True,
                 'input_reverified': True, 'original_deadline_applied': True,
                 'child_exit': child['child_exit'], 'injected_broker_exit': 97}
        with store.Directory.root() as root, root.walk(parent, private=True) as directory:
            directory.create_file(name, json.dumps(facts).encode(), maximum=1024)
        # Deliberate process-crash fault, after the original VM wait/group cleanup.
        # No signal, stolen wait, descriptor-number close or synthetic receipt.
        os._exit(97)

    sys.argv = [str(script)]
    with patch.object(vm, 'run', run):
        runpy.run_path(str(script), run_name='__main__')


if __name__ == '__main__':
    main()
