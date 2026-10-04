import copy
import json
from pathlib import Path
import sys
import threading
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import probe_harness_guest_lifecycle as probe
import probe_harness_prepared_guest as prepared
import probe_harness_guest_inference as inference
import harness_inference_broker as broker
from test_probe_harness_prepared_guest import report as completed_report
from test_harness_guest_inference_probe import frame
from test_harness_monitored_worker import fixture


def cancelled_report():
    value=completed_report();value.update(mode='cancel-at-provider',artifact_work='target/private/artifacts',
        cancellation={'provider_arrived_before_cancel':True,'response_released_before_cancel':False},
        provider_gate_expired=False,guest_regression_qualified=False,codex_events=[],
        broker_channel={'exchanges':[],'stopped':'cancelled'},
        broker_receipts=[{'attempts_used':1,'outcome':'refused','reason':'cancelled or deadline'}])
    value['vm']['child'].update(outcome='cancelled',final_cpu_observed=False,output_complete=False)
    value['run']['observations'].pop('completed')
    for key in ('codex_completion','user_config_loaded','exhausted_refused','wrong_route_refused','user_config_positive'):
        value['run']['observations'].pop(key)
    return value


def lifecycle_report():
    cancelled=cancelled_report()
    inputs=copy.deepcopy(cancelled['vm']['inputs']);inputs['disk_allocated_file_blocks_bytes']=0
    startup={'scope':'native-fixed-diagnostic-pre-child-refusals','artifact_work':cancelled['artifact_work'],
             'cases':[{'case':name,'refusal':kind,'before_vm_child':True} for name,kind in (
                ('missing-channel','FileNotFoundError'),('channel-mode','Refused'),('cancelled-admission','Refused'))],
             'vm_children':0,'provider_calls':0,'all_image_fds_closed':True,'lifecycle_receipt_created':False,
             'launch_qualified':False,'inputs':inputs}
    return {'scope':'prepared-guest-active-cancellation-and-startup-refusals','startup':startup,
            'cancelled':cancelled,'launch_qualified':False}


class GuestLifecycleControls(unittest.TestCase):
    def test_actual_delayed_provider_cancellation_retains_charge_and_consumes_transport(self):
        import time
        with fixture() as work:
            gate=inference.ProviderGate();credential='synthetic-control-credential'
            with inference.provider_fixture(prepared.store.ROOT/work.relative,credential,'synthetic answer',gate=gate) as (endpoint,requests):
                gateway=broker.Broker(broker.Policy(endpoint,inference.MODEL,time.monotonic()+3),credential)
                result={}
                def transfer():result['reply']=gateway.handle(frame().partition(b'\n')[2])
                thread=threading.Thread(target=transfer);thread.start()
                try:
                    self.assertTrue(gate.arrived.wait(2));self.assertFalse(gate.release.is_set())
                    self.assertTrue(thread.is_alive());gateway.cancelled.set();thread.join(timeout=2)
                    self.assertFalse(thread.is_alive());self.assertEqual(result['reply'][0],403)
                    self.assertEqual(gateway.calls_used,1);self.assertEqual(len(requests),1)
                    self.assertEqual(gateway.receipts,[{'attempts_used':1,'outcome':'refused','reason':'cancelled or deadline'}])
                    self.assertFalse(gate.expired.is_set())
                finally:
                    gateway.cancelled.set();gate.release.set();thread.join(timeout=2)
                    if thread.is_alive():raise AssertionError('cancelled provider transport remains owned')

    def test_provider_gate_refuses_untyped_input_before_server(self):
        with fixture() as work:
            with self.assertRaises(ValueError):
                with inference.provider_fixture(prepared.store.ROOT/work.relative,'synthetic','answer',gate=object()):pass

    def test_observer_waits_for_actual_arrival_and_consumes_stop_without_cancelling(self):
        gate=inference.ProviderGate();cancel=threading.Event();stop=threading.Event();evidence={}
        thread=threading.Thread(target=prepared.cancel_after_arrival,args=(gate,cancel,stop,evidence));thread.start()
        try:
            self.assertFalse(cancel.wait(0.03));gate.arrived.set();thread.join(timeout=1)
            self.assertFalse(thread.is_alive());self.assertTrue(cancel.is_set())
            self.assertEqual(evidence,{'provider_arrived_before_cancel':True,'response_released_before_cancel':False})
        finally:stop.set();thread.join(timeout=1)
        gate=inference.ProviderGate();cancel=threading.Event();stop=threading.Event();stop.set()
        prepared.cancel_after_arrival(gate,cancel,stop,{})
        self.assertFalse(cancel.is_set())

    def test_cancellation_judge_refuses_false_success_charge_and_lost_evidence(self):
        original=cancelled_report();self.assertTrue(probe.cancellation_qualifies(original))
        self.assertFalse(prepared.qualifies(original))
        for path,bad in ((('vm','start_paused'),True),(('vm','child','outcome'),'completed'),
                         (('vm','child','final_cpu_observed'),True),(('vm','child','output_complete'),True),
                         (('vm','child','group_signals_confirmed'),False),(('vm','child','output_retained_bytes'),0),
                         (('calls_used',),0),(('provider_gate_expired',),True),
                         (('cancellation','response_released_before_cancel'),True),(('cancellation','provider_arrived_before_cancel'),False),
                         (('all_threads_consumed',),False),(('all_channel_fds_closed',),False),
                         (('production_profile_qualified',),True),(('live_provider_calls',),1)):
            forged=copy.deepcopy(original);target=forged
            for key in path[:-1]:target=target[key]
            target[path[-1]]=bad
            self.assertFalse(probe.cancellation_qualifies(forged),path)
        for key in probe.ACTIVE_POSITIVES:
            forged=copy.deepcopy(original);forged['run']['observations'].pop(key)
            self.assertFalse(probe.cancellation_qualifies(forged),key)
        forged=copy.deepcopy(original);forged['run']['observations']['completed']=False
        self.assertFalse(probe.cancellation_qualifies(forged))
        forged=copy.deepcopy(original);forged['broker_receipts']=[{'attempt':1,'outcome':'response'}]
        self.assertFalse(probe.cancellation_qualifies(forged))

    def test_aggregate_binds_current_refusals_same_artifacts_and_full_source_proofs(self):
        original=lifecycle_report();self.assertTrue(probe.qualifies(original))
        for path,bad in ((('startup','vm_children'),1),(('startup','provider_calls'),True),
                         (('startup','all_image_fds_closed'),False),(('startup','lifecycle_receipt_created'),True),
                         (('startup','artifact_work'),'other'),(('startup','cases'),[]),
                         (('startup','inputs','immutable_input_readbacks','kernel','sha256'),'a'*64),
                         (('startup','inputs','disk_logical_bytes'),4096)):
            forged=copy.deepcopy(original);target=forged
            for key in path[:-1]:target=target[key]
            target[path[-1]]=bad
            self.assertFalse(probe.qualifies(forged),path)
