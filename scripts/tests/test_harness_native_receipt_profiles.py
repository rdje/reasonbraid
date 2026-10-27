"""Actual diagnostic header construction; abort before file/child work."""
import importlib
from contextlib import ExitStack
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness_monitored_worker as monitor
import harness_private_store as store

# These are fixed diagnostic entrypoints, not a plugin/command registry.
CASES = {
    'apk_contract': ('target/input',), 'apk_framing': ('target/input',),
    'apk_stream': ('target/input', 'target/reference'),
    'apk_to_newc': ('target/input', 'target/reference'),
    'codex_to_newc': ('target/reference',),
    'guest_composite': ([f'target/input{index}' for index in range(9)],),
    'guest_sources': ('target/iso', 'target/codex'), 'guest_vm': ('target/artifacts',),
    'gzip_encoder': ('target/input',), 'gzip_stream': (),
    'initramfs_contract': ('target/input',), 'iso_stream': (),
    'tar_contract': (), 'tar_stream': (), 'tar_to_newc': (),
}

class HeaderCaptured(Exception):
    pass


class NativeReceiptProfileControls(unittest.TestCase):
    def construct(self, name, arguments, version):
        module = importlib.import_module('probe_harness_'+name)
        captured = []
        def observe(frame, event, _argument):
            if frame.f_code is module.probe.__code__ and event == 'line' and 'result' in frame.f_locals:
                captured.append(dict(frame.f_locals['result']))
                raise HeaderCaptured
            return observe

        with ExitStack() as stack:
            stack.enter_context(patch.object(monitor.platform, 'mac_ver', return_value=(version, (), '')))
            stack.enter_context(patch.object(monitor.platform, 'machine', return_value='arm64'))
            stack.enter_context(patch.object(monitor.sys, 'platform', 'darwin'))
            if hasattr(module, 'shutil'):
                stack.enter_context(patch.object(module.shutil, 'which', return_value='/usr/bin/tar'))
            # Composite's prerequisite metadata/geometry is controlled. Nothing
            # here claims real archives, artifact validity or a native workload.
            if name == 'guest_composite':
                stack.enter_context(patch.object(module, 'load_layers', return_value=([], {})))
                stack.enter_context(patch.object(module.composite, 'geometry'))
            root = stack.enter_context(patch.object(store.Directory, 'root', side_effect=AssertionError('unexpected input I/O')))
            child = stack.enter_context(patch.object(monitor.subprocess, 'Popen', side_effect=AssertionError('unexpected child')))
            previous = sys.gettrace()
            try:
                sys.settrace(observe)
                with self.assertRaises(HeaderCaptured if version in ('27.0', '27.0.1') else store.Refused):
                    module.probe(*arguments)
            finally:
                sys.settrace(previous)
            root.assert_not_called()
            child.assert_not_called()
        return captured

    def test_all_fixed_publishers_construct_exact_historical_and_current_headers(self):
        for name, arguments in CASES.items():
            for version in ('27.0', '27.0.1'):
                with self.subTest(name=name, version=version):
                    captured = self.construct(name, arguments, version)
                    self.assertEqual(len(captured), 1)
                    self.assertEqual(captured[0]['host_profile'], f'darwin-{version}-arm64')
                    self.assertIs(captured[0]['launch_qualified'], False)

    def test_unsupported_patch_refuses_all_publishers_before_input_or_child(self):
        for name, arguments in CASES.items():
            with self.subTest(name=name):
                self.assertEqual(self.construct(name, arguments, '27.0.2'), [])


if __name__ == '__main__':
    unittest.main()
