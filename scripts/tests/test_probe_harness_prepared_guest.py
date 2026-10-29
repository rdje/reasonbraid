import copy
from contextlib import ExitStack, nullcontext
import json
import os
from pathlib import Path
import sys
import tempfile
import threading
from types import SimpleNamespace
import unittest
from unittest import mock

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import probe_harness_prepared_guest as probe
import harness_private_store as store
from test_harness_guest_inference_probe import successful_report
from test_harness_monitored_worker import fixture
from project_env import local_directory


def report():
    value=successful_report()
    value.update(scope='actual-prepared-synthetic-guest-regression',host_private_canary_positive=True,
                 credential_created_after_artifacts=True,credential_absent_from_program_bodies=True,
                 all_threads_consumed=True,all_channel_fds_closed=True,production_profile_qualified=False,
                 launch_qualified=False,live_provider_calls=0)
    value['run']['observations'].update({key:True for key in probe.PHYSICAL_POSITIVES})
    child={'outcome':'completed','child_exit':0,'direct_child_reaped':True,'group_signals_confirmed':True,
           'output_complete':True,'final_cpu_observed':True,'strength':'monitored','accounting_scope':'trusted-direct-process',
           'hard_caps':False,'cpu_observed_seconds':1,'footprint_max_observed_bytes':100000000,
           'output_retained_bytes':4096,'peak_memory_bytes':None,'process_tree_cpu_seconds':None,'process_tree_memory_bytes':None}
    value['vm']={'child':child,'start_paused':False,'input_reverified':True,'image_qualified':False,'launch_qualified':False}
    child.update(launch_qualified=False,cpu_guard_seconds=probe.vm.CPU_SECONDS,
                 footprint_guard_bytes=probe.vm.FOOTPRINT_BYTES,sample_count=100)
    pins={'kernel':list(probe.vm.composite.PINS['kernel']),'drivers.squashfs':list(probe.vm.composite.PINS['drivers']),
          'initramfs.gz':[123,'a'*64]}
    value['vm'].update(scope='fixed-trusted-diagnostic-vm',profile=probe.program.PROFILE_ID,
        qemu_version=probe.vm.QEMU_VERSION,accelerator='hvf',boot_input_transport='private-bound-regular-files',
        artifact_qualification_sha256='b'*64,guest_memory_bytes=2*1024*1024*1024,guest_cpu_count=1,
        inherited_file_descriptors=3,inherited_directory_descriptors=0,console_limit_bytes=probe.vm.LOG_BYTES,
        wall_guard_seconds=probe.vm.WALL_SECONDS,immutable_input_pins=pins,
        inputs={'immutable_input_readbacks':{name:{'bytes':pin[0],'sha256':pin[1],'full_held_fd_pin_verified':True} for name,pin in pins.items()},
            'disk_logical_bytes':probe.vm.composite.DISK_BYTES,'source_artifact_disk_modified':False,
            'child_input_read_bytes':None,'disk_child_written_bytes':None,'image_qualified':False,'launch_qualified':False})
    value['vm'].update({key:False for key in ('guest_nic_configured','host_share_configured','monitor_configured','guest_agent_configured','semihosting_configured')})
    return value


class PreparedGuestControls(unittest.TestCase):
    def test_fifo_borrow_survives_vm_error_join_interruption_and_uncertain_start(self):
        # Actual threads/FIFOs, with only VM/provider/host fixtures simulated.
        for fault in ('vm', 'join', 'start'):
            with self.subTest(fault=fault):
                parent = local_directory(store.ROOT, 'target/harness-gateway-probes/test-tmp')
                with tempfile.TemporaryDirectory(dir=parent) as temporary, ExitStack() as patches:
                    patches.enter_context(mock.patch.object(store, 'ROOT', Path(temporary)))
                    with store.Directory.root() as root, root.walk('artifacts',create=True,private=True) as artifacts:
                        artifacts.create_file('current-qualification.json',b'{"private_relative":"fixture/canary"}')
                    entered, release, done = threading.Event(), threading.Event(), threading.Event()
                    captured, failures = {}, []
                    vm_error = OSError('controlled diagnostic VM refusal')
                    join_error = InterruptedError('controlled Python join interruption')
                    start_error = InterruptedError('controlled start acknowledgement interruption')
                    gateway = SimpleNamespace(cancelled=threading.Event(), receipts=[], calls_used=0)

                    def serve(read_fd, write_fd, *_):
                        captured['thread'] = threading.current_thread()
                        captured['fds'] = (read_fd, write_fd)
                        captured['stamps'] = [(os.fstat(fd).st_dev,os.fstat(fd).st_ino) for fd in captured['fds']]
                        original_join = captured['thread'].join
                        if fault == 'join':
                            calls = []
                            def interrupted_join(*args, **kwargs):
                                if not calls:
                                    calls.append(True)
                                    raise join_error
                                return original_join(*args, **kwargs)
                            captured['thread'].join = interrupted_join
                        entered.set()
                        release.wait()

                    def run(*_, **__):
                        if not entered.wait(5):
                            raise AssertionError('actual FIFO borrower did not enter')
                        raise vm_error

                    original_start = probe._ThreadCustody.start
                    def interrupted_start(owner):
                        original_start(owner)
                        if not entered.wait(5):
                            raise AssertionError('actual FIFO borrower did not enter')
                        raise start_error

                    replacements = (
                        (probe.vm.artifacts,'qualifies',lambda _:True),
                        (probe.inference,'provider_fixture',lambda *_,**__:nullcontext(('http://127.0.0.1:9/v1/responses',[]))),
                        (probe.broker,'Broker',lambda *_:gateway),
                        (probe.guest,'host_control',lambda:nullcontext((9,[],True))),
                        (probe.guest,'parent_environment_canary',lambda:nullcontext(True)),
                        (probe,'Executable',lambda *_:nullcontext(object())),
                        (probe.vm,'Images',lambda *_,**__:nullcontext(object())),
                        (probe.vm,'run',run), (probe.inference,'serve_channel',serve))
                    for module,name,value in replacements:
                        patches.enter_context(mock.patch.object(module,name,value))
                    if fault == 'start':
                        patches.enter_context(mock.patch.object(probe._ThreadCustody,'start',interrupted_start))

                    def controller():
                        try:
                            probe.probe('artifacts')
                        except BaseException as error:
                            failures.append(error)
                        finally:
                            done.set()

                    owner = threading.Thread(target=controller)
                    owner.start()
                    try:
                        self.assertTrue(entered.wait(5))
                        self.assertFalse(done.wait(.15), 'diagnostic unwound under its FIFO borrower')
                        for fd,stamp in zip(captured['fds'],captured['stamps']):
                            stat = os.fstat(fd)
                            self.assertEqual((stat.st_dev,stat.st_ino),stamp)
                        self.assertTrue(captured['thread'].is_alive())
                    finally:
                        release.set()
                        owner.join()
                        if 'thread' in captured:
                            captured['thread'].join()
                    self.assertEqual(len(failures),1)
                    if fault == 'join':
                        self.assertIsInstance(failures[0],BaseExceptionGroup)
                        self.assertEqual(failures[0].exceptions,(vm_error,join_error))
                    else:
                        self.assertIs(failures[0],start_error if fault == 'start' else vm_error)
                    for fd in captured['fds']:
                        with self.assertRaises(OSError):
                            os.fstat(fd)

    def test_failed_start_and_joined_cleanup_are_consumed_once(self):
        owner = probe._ThreadCustody(target=lambda:None,args=())
        refusal = RuntimeError('controlled native start refusal')
        with mock.patch.object(owner.thread,'start',side_effect=refusal):
            with self.assertRaises(RuntimeError) as caught:
                owner.start()
        self.assertIs(caught.exception,refusal)
        self.assertEqual(owner.finish(),[])
        self.assertTrue(owner.start_failed)
        with self.assertRaises(RuntimeError):
            owner.start()
        joined = probe._ThreadCustody(target=lambda:None,args=())
        joined.start()
        self.assertEqual(joined.finish(),[])
        with mock.patch.object(joined.thread,'join',side_effect=AssertionError('second join')):
            self.assertEqual(joined.finish(),[])

    def test_full_judge_requires_every_physical_and_existing_inference_control(self):
        original=report();self.assertTrue(probe.qualifies(original))
        for key in probe.PHYSICAL_POSITIVES:
            forged=copy.deepcopy(original);forged['run']['observations'][key]=False
            self.assertFalse(probe.qualifies(forged),key)
        for key in ('bootstrap_failed','additional_controls_failed'):
            forged=copy.deepcopy(original);forged['run']['observations'][key]=False
            self.assertFalse(probe.qualifies(forged),key)
        forged=copy.deepcopy(original);forged['run']['observations']['codex_completion']=False
        self.assertFalse(probe.qualifies(forged))

    def test_full_judge_refuses_paused_cancelled_unconsumed_unknown_or_false_authority(self):
        original=report()
        for path,bad in ((('vm','start_paused'),True),(('vm','child','outcome'),'cancelled'),
                         (('vm','child','child_exit'),True),(('vm','child','final_cpu_observed'),False),
                         (('vm','child','group_signals_confirmed'),False),(('vm','child','hard_caps'),True),
                         (('vm','child','peak_memory_bytes'),100),(('vm','child','output_retained_bytes'),65537),
                         (('vm','input_reverified'),False),(('host_private_canary_positive',),False),
                         (('all_threads_consumed',),False),(('all_channel_fds_closed',),False),
                         (('production_profile_qualified',),True),(('live_provider_calls',),True)):
            forged=copy.deepcopy(original);target=forged
            for key in path[:-1]:target=target[key]
            target[path[-1]]=bad
            self.assertFalse(probe.qualifies(forged),path)

    def test_judge_refuses_changed_vm_exposure_dimensions_and_source_proofs(self):
        original=report()
        for path,bad in ((('vm','boot_input_transport'),'dev-fd'),(('vm','guest_nic_configured'),True),
                         (('vm','host_share_configured'),True),(('vm','inherited_file_descriptors'),5),
                         (('vm','guest_memory_bytes'),True),(('vm','guest_cpu_count'),2),
                         (('vm','inputs','immutable_input_readbacks','kernel','sha256'),'a'*64),
                         (('vm','inputs','disk_logical_bytes'),4096),(('vm','inputs','child_input_read_bytes'),100),
                         (('vm','child','sample_count'),1),(('vm','child','launch_qualified'),True)):
            forged=copy.deepcopy(original);target=forged
            for key in path[:-1]:target=target[key]
            target[path[-1]]=bad
            self.assertFalse(probe.qualifies(forged),path)

    def test_canary_is_exclusive_owned_reusable_and_marker_only_crash_recovers(self):
        with fixture() as work:
            value=probe.private_canary(work,'canary','target/private/canary')
            self.assertTrue(value.startswith(probe.CANARY_PREFIX))
            self.assertEqual(probe.private_canary(work,'canary','target/private/canary'),value)
            os.unlink('canary',dir_fd=work.fd)
            self.assertEqual(probe.private_canary(work,'canary','target/private/canary'),value)
            self.assertEqual(work.read_file('canary'),value)
            owner=json.loads(work.read_file('canary.owner.json'))
            self.assertEqual(bytes.fromhex(owner['value_hex']),value)

    def test_canary_never_overwrites_unowned_or_changed_or_wrong_marker_state(self):
        with fixture() as work:
            work.create_file('operator',b'operator data')
            with self.assertRaises(store.Refused):probe.private_canary(work,'operator','target/private/operator')
            self.assertEqual(work.read_file('operator'),b'operator data')
            self.assertFalse((store.ROOT/work.relative/'operator.owner.json').exists())
            value=probe.private_canary(work,'canary','target/private/canary')
            os.unlink('canary',dir_fd=work.fd);work.create_file('canary',b'changed')
            with self.assertRaises(store.Refused):probe.private_canary(work,'canary','target/private/canary')
            self.assertEqual(work.read_file('canary'),b'changed')
            with self.assertRaises(store.Refused):probe.private_canary(work,'canary','target/private/other')
