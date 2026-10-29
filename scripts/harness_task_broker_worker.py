"""Fixed task-input serial worker; accepts no selector arguments.

Original startup input and exact protected task-image preparation precede Ready.
Actual Node source selection/admission and original execution grant stay separate.
"""
from pathlib import Path
import sys

sys.path.insert(0,str(Path(__file__).resolve().parent))
from harness_serial_broker_worker import main

if __name__ == '__main__':
    raise SystemExit(main(require_task_input=True))
