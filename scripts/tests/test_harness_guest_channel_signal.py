"""Actual SIGINT at the duplicate/assignment boundary must not strand a FIFO FD."""

import dis
import os
from pathlib import Path
import signal
import sys
import threading
import unittest
import warnings

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_guest_channel as channel
from test_harness_guest_session import inputs, prepare


def fifo_duplicates(owner, before):
    held = [os.fstat(fd) for fd in owner._fifos.values()]
    found = []
    for fd in range(512):
        if fd in before:
            continue
        try:
            current = os.fstat(fd)
        except OSError:
            continue
        if any(os.path.samestat(current, original) for original in held):
            found.append(fd)
    return found


class ChannelSignalControls(unittest.TestCase):
    def test_actual_interrupt_before_duplicate_assignment_drains_original_fifo_copy(self):
        for role in ('_file', '_fd', '_write_file', '_write_fd'):
            with self.subTest(role=role):
                self.interrupt_at_assignment(role)

    def test_interrupt_delivered_to_another_thread_cannot_strand_a_fifo_copy(self):
        finished = threading.Event()
        thread = threading.Thread(target=finished.wait, name='fifo-signal-peer')
        thread.start()
        try:
            for role in ('_file', '_fd', '_write_file', '_write_fd'):
                with self.subTest(role=role):
                    self.interrupt_at_assignment(role, signal_thread=thread.ident)
        finally:
            finished.set()
            thread.join()

    def interrupt_at_assignment(self, role, *, signal_thread=None):
        code = channel.GuestInferenceChannel.__init__.__code__
        stores = [instruction.offset for instruction in dis.get_instructions(code)
                  if instruction.opname == 'STORE_ATTR' and instruction.argval == role]
        self.assertTrue(stores)
        target = stores[-1]  # actual FIFO duplicate, after initial -1 assignment
        with inputs() as (profile, artifacts, _), prepare(profile, artifacts) as owner:
            before = set()
            for fd in range(512):
                try:
                    os.fstat(fd)
                except OSError:
                    continue
                before.add(fd)
            reached = []
            saved_trace = sys.gettrace()
            trace_frame = sys._getframe()
            saved_opcodes = trace_frame.f_trace_opcodes
            saved_handler = signal.signal(signal.SIGINT, signal.default_int_handler)

            def trace(frame, event, _):
                if frame.f_code is not code:
                    return None
                frame.f_trace_opcodes = True
                if event == 'opcode' and frame.f_lasti == target:
                    reached.append(True)
                    sys.settrace(None)
                    if signal_thread is None:
                        os.kill(os.getpid(), signal.SIGINT)
                    else:
                        signal.pthread_kill(signal_thread, signal.SIGINT)
                        # Release the GIL so the selected native thread handles
                        # SIGINT while the main thread's OS mask remains blocked.
                        threading.Event().wait(0.05)
                return trace

            leaked = []
            try:
                # Python3.12 requires an opcode-enabled frame before settrace.
                trace_frame.f_trace_opcodes = True
                sys.settrace(trace)
                with warnings.catch_warnings(record=True) as diagnostics:
                    warnings.simplefilter('always', ResourceWarning)
                    with self.assertRaises(KeyboardInterrupt):
                        owner.prepare_inference_channel(4096)
                self.assertTrue(all(item.category is ResourceWarning for item in diagnostics))
                self.assertEqual(len(diagnostics), int(role in ('_file', '_write_file')))
                leaked = fifo_duplicates(owner, before)
                self.assertEqual(reached, [True])
                self.assertEqual(leaked, [], 'untracked original FIFO duplicate after SIGINT')
            finally:
                sys.settrace(saved_trace)
                trace_frame.f_trace_opcodes = saved_opcodes
                del trace_frame
                signal.signal(signal.SIGINT, saved_handler)
                # Drain only new descriptors matching this still-held original
                # FIFO pair, even on the failing baseline. No foreign FD is closed.
                for fd in fifo_duplicates(owner, before):
                    os.close(fd)


if __name__ == '__main__':
    unittest.main()
