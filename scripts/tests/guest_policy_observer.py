"""Selected native test only: count unchanged original policy/refusal work."""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import runpy
import sys
import threading
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'scripts'))
from harness_guest_broker_call import GuestBrokerCall
from harness_guest_broker_inputs import GuestBrokerInputs
from harness_guest_broker_turn import GuestBrokerTurn
from harness_guest_session import GuestSession
from harness_guest_request import GuestRequestInput
from harness_provider_credentials import ValidatedRequest
import harness_private_store as store
from harness_runtime_profile import relative_path


@contextmanager
def capacity_writes(state, owner, channel):
    if not owner._serial:
        yield
        return
    state.update(serial_capacity=owner._parent._startup.capacity,
                 retired=len(owner._parent._retired),
                 next_sequence=owner._parent.next_sequence,
                 new_json_reads=0)
    # Observe only successful bytes on this turn's actual denial FIFO.
    # Do not supply a frame, write result, parse result or clock to product.
    native_write, native_loads = os.write, json.loads
    expected = b'RBOUT1 403 37\n{"error":"source capacity exhausted"}'
    written = bytearray()

    def write(fd, data):
        count = native_write(fd, data)
        if fd == channel._write_fd and threading.current_thread() is owner._thread:
            if len(written)+count <= 16*len(expected):
                written.extend(data[:count])
            else:
                state['observer_errors'] += 1
        return count

    def loads(*args, **options):
        if threading.current_thread() is owner._thread:
            state['new_json_reads'] += 1
        return native_loads(*args, **options)

    try:
        with patch.object(os, 'write', write), patch.object(json, 'loads', loads):
            yield
    finally:
        state['fixed_write_bytes'] = len(written)
        state['fixed_write_matches'] = written == (expected*16)[:len(written)]


def main():
    invocation = sys.argv[2:]
    mains = tuple(str(ROOT/'scripts'/name) for name in (
        'harness_guest_source_broker_worker.py', 'harness_serial_broker_worker.py'))
    if (len(invocation) != 4 or invocation[:3] != ['-I', '-B', '-S']
            or invocation[3] not in mains
            or not sys.flags.isolated or not sys.flags.no_site
            or not sys.flags.ignore_environment or not sys.dont_write_bytecode):
        raise store.Refused('fixed isolated native policy observation required')
    script = Path(invocation[3])
    destination = sys.argv[1]
    relative_path(destination)
    parent, _, name = destination.rpartition('/')
    if not parent or name != 'policy-facts.json':
        raise store.Refused('fixed private native policy facts required')
    state = {'call_entries': 0, 'validated_requests': 0, 'staging_entries': 0,
             'publish_entries': 0, 'cap_refusals': 0, 'request_bytes': None,
             'output_tokens': None, 'maximum_request_bytes': None,
             'maximum_output_tokens': None, 'main_exit': None,
             'guest_entries': 0, 'validation_attempts': 0, 'typed_refusals': 0,
             'model_mismatches': 0, 'endpoint_refusals': 0, 'observer_errors': 0,
             'maximum_calls': None, 'exhaustion_entries': 0, 'first_frames': None,
             'first_responses': None, 'additional_frames': 0, 'fixed_refusals_written': 0,
             'new_calls': 0, 'new_validations': 0, 'new_staging': 0, 'new_publications': 0}
    native_call, native_validate = GuestBrokerCall.__init__, ValidatedRequest.__init__
    native_stage, native_publish = GuestRequestInput.__init__, GuestBrokerCall.publish
    native_inputs, native_guest = GuestBrokerInputs.__init__, GuestSession.__init__
    native_remaining = GuestBrokerTurn._refuse_remaining

    def remaining(owner):
        state['exhaustion_entries'] += 1
        try:
            channel = owner._inputs._reader
            frames, responses = channel._frames, channel._responses
            state['first_frames'], state['first_responses'] = frames, responses
            names = ('call_entries', 'validation_attempts', 'staging_entries', 'publish_entries')
            before = tuple(state[name] for name in names)
        except BaseException:
            state['observer_errors'] += 1
            return native_remaining(owner)
        try:
            with capacity_writes(state, owner, channel):
                return native_remaining(owner)
        finally:
            try:
                state['additional_frames'] += channel._frames-frames
                state['fixed_refusals_written'] += channel._responses-responses
                for field, name, original in zip(
                        ('new_calls', 'new_validations', 'new_staging', 'new_publications'),
                        names, before):
                    state[field] += state[name]-original
            except BaseException:
                state['observer_errors'] += 1

    def inputs(owner, *args, **kwargs):
        try:
            return native_inputs(owner, *args, **kwargs)
        except store.Refused as error:
            if str(error) == 'fixed synthetic provider profile required':
                state['endpoint_refusals'] += 1
            raise

    def guest(owner, *args, **kwargs):
        state['guest_entries'] += 1
        return native_guest(owner, *args, **kwargs)

    def call(owner, inputs, sequence):
        state['call_entries'] += 1
        maximum = inputs.offer.provider.maximum
        state['maximum_calls'] = maximum.calls
        state['maximum_request_bytes'] = maximum.request_bytes
        state['maximum_output_tokens'] = maximum.output_tokens
        try:
            return native_call(owner, inputs, sequence)
        except store.Refused as error:
            if str(error) == 'canonical request exceeds host call maximum':
                state['cap_refusals'] += 1
            raise

    def validate(owner, profile, frame):
        state['validation_attempts'] += 1
        try:
            if json.loads(frame)['body']['model'] != profile.settings.model:
                state['model_mismatches'] += 1
        except BaseException:
            state['observer_errors'] += 1
        try:
            result = native_validate(owner, profile, frame)
        except store.Refused as error:
            if str(error) == 'typed provider request refused':
                state['typed_refusals'] += 1
            raise
        state['validated_requests'] += 1
        state['request_bytes'] = len(owner.encoded)
        state['output_tokens'] = json.loads(owner.encoded)['max_output_tokens']
        return result

    def stage(owner, *args, **kwargs):
        state['staging_entries'] += 1
        return native_stage(owner, *args, **kwargs)

    def publish(owner):
        state['publish_entries'] += 1
        return native_publish(owner)

    sys.argv = [str(script)]
    try:
        with patch.object(GuestBrokerCall, '__init__', call), \
                patch.object(GuestBrokerInputs, '__init__', inputs), \
                patch.object(GuestSession, '__init__', guest), \
                patch.object(GuestBrokerTurn, '_refuse_remaining', remaining), \
                patch.object(ValidatedRequest, '__init__', validate), \
                patch.object(GuestRequestInput, '__init__', stage), \
                patch.object(GuestBrokerCall, 'publish', publish):
            runpy.run_path(str(script), run_name='__main__')
    except SystemExit as error:
        state['main_exit'] = error.code
        raise
    finally:
        with store.Directory.root() as root, root.walk(parent, private=True) as directory:
            directory.create_file(name, json.dumps(state).encode(), maximum=2048)


if __name__ == '__main__':
    main()
