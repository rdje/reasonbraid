import hashlib
import json
from pathlib import Path
import subprocess
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import harness_guest_program as program
import harness_mailbox_input as mailbox_input
import harness_mailbox_firmware_wire as wire
import harness_guest_placement as placement
import probe_harness_guest_program as diagnostic
from harness_private_store import Refused
import probe_harness_guest as guest
import probe_harness_guest_channel as channel
import probe_harness_guest_inference as inference
from test_harness_guest_placement import fixture,pins,overlays


class GuestProgramControls(unittest.TestCase):
    def build(self,input_data=b'permitted input',private_relative='target/private/key',profile=program.PROFILE_ID):
        return program.Program(input_data,private_relative,profile=profile)

    def test_nine_fixed_entries_bind_bridge_bodies_modes_ownership_and_no_authority(self):
        result=self.build();receipt=result.receipt()
        self.assertEqual(tuple(entry.name for entry in result.entries),tuple(placement.GENERATED_RULES))
        self.assertEqual(receipt['generated_entries'],9)
        self.assertEqual(result.bodies['probe/http-bridge.sh'],program.HTTP_BRIDGE.encode('ascii'))
        for entry in result.entries:
            self.assertEqual((entry.uid,entry.gid,entry.mtime_ns,entry.target),(0,0,0,''))
            body=result.bodies.get(entry.name,b'')
            self.assertEqual(entry.size,len(body))
            row=next(row for row in receipt['files'] if row['name']==entry.name)
            self.assertEqual(row['body_sha256'],hashlib.sha256(body).hexdigest())
        for key in ('request_interpolated_into_shell','private_path_interpolated_into_shell',
                    'physical_prerequisites_verified','production_program_qualified','artifact_qualified',
                    'image_qualified','launch_qualified'):
            self.assertIs(receipt[key],False)
        self.assertEqual((receipt['output_files_created'],receipt['vm_children'],receipt['provider_calls']),(0,0,0))

    def test_serial_completion_is_fixed_valid_only_and_preserves_qualified_default_bytes(self):
        default = self.build()
        # R0965 preserves the already-qualified default additional-controls body.
        self.assertEqual(default.hashes['probe/additional-controls.sh'],
                         '193dc2c547b727ca43ec3cde840051682fbbe711ded8b22364fe852c14d6ba78')
        self.assertNotIn('program_variant', default.receipt())
        serial = program.Program(b'permitted input', 'target/private/key',
                                 profile=program.PROFILE_ID, variant=program.SERIAL_COMPLETION)
        self.assertEqual(serial.receipt()['program_variant'], 'serial-completion')
        self.assertEqual([entry.name for entry in serial.entries], [entry.name for entry in default.entries])
        self.assertEqual(len(serial.entries), 9)
        for name in default.bodies:
            if name != 'probe/additional-controls.sh':
                self.assertEqual(serial.bodies[name], default.bodies[name])
        extra = serial.bodies['probe/additional-controls.sh']
        self.assertEqual(extra.count(b'run_codex isolated >'), 1)
        self.assertNotIn(b'run_codex load-config >', extra)
        self.assertNotIn(b'/data/state/exhausted', extra)
        self.assertIn(b'--ignore-user-config', extra)
        self.assertIn(b'kill "$server"; wait "$server"', extra)
        parsed = subprocess.run(['/bin/sh', '-n'], input=extra, capture_output=True, timeout=5)
        self.assertEqual(parsed.returncode, 0, parsed.stderr)
        for invalid in ('other', '', None, True, [], b'serial-completion'):
            with self.subTest(invalid=invalid), self.assertRaises(Refused):
                program.Program(b'input', 'target/private/key', profile=program.PROFILE_ID, variant=invalid)

    def test_actions_variant_uses_packaged_bwrap_without_bypassing_sandbox(self):
        value = program.Program(b'permitted input', 'target/private/key',
                                profile=program.PROFILE_ID, variant=program.SERIAL_ACTIONS)
        self.assertEqual(value.receipt()['program_variant'], 'serial-actions')
        extra = value.bodies['probe/additional-controls.sh']
        self.assertIn(b'export PATH=/opt/codex/codex-resources:$PATH', extra)
        self.assertIn(b'/opt/codex/codex-resources/bwrap --version', extra)
        self.assertIn(b'--sandbox read-only', extra)
        self.assertIn(b'mkdir -m 1777 /tmp', extra)
        self.assertIn(b'1777:0:0', extra)
        self.assertNotIn(b'dangerously-bypass', extra)
        self.assertNotIn(b'run_codex load-config >', extra)
        self.assertLess(extra.index(b'bwrap --version'), extra.index(b'run_codex isolated >'))
        parsed = subprocess.run(['/bin/sh', '-n'], input=extra, capture_output=True, timeout=5)
        self.assertEqual(parsed.returncode, 0, parsed.stderr)
        original = self.build()
        for name in original.bodies:
            if name != 'probe/additional-controls.sh':
                self.assertEqual(value.bodies[name], original.bodies[name])

    def test_prompt_is_literal_binary_body_and_never_a_shell_interpolation(self):
        payload=b'$(touch sentinel) `command` \x00\xff\n'
        result=self.build(payload)
        self.assertEqual(result.bodies['probe/input.txt'],payload)
        for name,body in result.bodies.items():
            if name.endswith('.sh') or name=='init':self.assertNotIn(payload,body)
        self.assertEqual(result.bodies['probe/private-relative'],b'target/private/key')
        self.assertNotIn(b'target/private/key',result.bodies['probe/run.sh'])

    def test_task_input_diagnostic_uses_fixed_firmware_and_cli_stdin(self):
        value = program.Program(b'permitted input','target/private/key',profile=program.PROFILE_ID,
                                variant=program.TASK_INPUT_DIAGNOSTIC)
        extra = value.bodies['probe/additional-controls.sh']
        self.assertIn(b'modprobe qemu_fw_cfg',extra)
        self.assertIn(b'/sys/firmware/qemu_fw_cfg/by_key/*',extra)
        self.assertIn(b'opt/reasonbraid/task-v1',extra)
        self.assertIn(b'head -c 32769',extra)
        self.assertIn(b'-- - < /data/state/task-input.json',extra)
        self.assertNotIn(b'Return the supplied synthetic startup marker.',extra)
        self.assertLess(extra.index(b'firmware_task_read'),extra.index(b'run_codex isolated >'))
        self.assertIn(b'--sandbox read-only',extra)
        self.assertIn(b'--ignore-user-config',extra)
        self.assertEqual(subprocess.run(['/bin/sh','-n'],input=extra,capture_output=True).returncode,0)
        original = self.build()
        for name in original.bodies:
            if name != 'probe/additional-controls.sh':
                self.assertEqual(value.bodies[name],original.bodies[name])

    def test_mailbox_program_has_distinct_full_firmware_stdin_and_refuses_generation_drift(self):
        payload = b'$(touch /data/workspace/mailbox-evaluated) `literal` \0\xff\n'
        value = program.Program(payload, 'target/private/key', profile=program.PROFILE_ID,
                                variant=program.MAILBOX_INPUT_DIAGNOSTIC)
        extra = value.bodies['probe/additional-controls.sh']
        self.assertEqual(value.receipt()['program_variant'], 'mailbox-input-diagnostic')
        self.assertEqual(value.bodies['probe/input.txt'], payload)
        self.assertIn(mailbox_input.FIRMWARE_NAME.encode('ascii'), extra)
        self.assertIn(b'test "$mailbox_manifest_count" = 1 || exit 1', extra)
        self.assertIn(b'"${#mailbox_size}" -le 6', extra)
        self.assertIn(f'"$mailbox_size" -le {mailbox_input.MAX_MAILBOX_BYTES}'.encode(), extra)
        self.assertIn(f'head -c {wire.MAX_MANIFEST_BYTES+1}'.encode(), extra)
        self.assertIn(f'"$mailbox_part_size" -le {wire.PART_BYTES}'.encode(),extra)
        self.assertIn(f'"$mailbox_parts" -le {wire.MAX_PARTS}'.encode(),extra)
        self.assertIn(b'sha256sum /data/state/mailbox-input.json',extra)
        self.assertIn(b'firmware_mailbox_manifest',extra)
        self.assertIn(b'wc -c < /data/state/mailbox-input.json', extra)
        self.assertIn(b'-- - < /data/state/mailbox-input.json', extra)
        self.assertNotIn(b'opt/reasonbraid/task-v1', extra)
        self.assertNotIn(b'Return the supplied synthetic startup marker.', extra)
        self.assertLess(extra.index(b'firmware_mailbox_read'), extra.index(b'run_codex isolated >'))
        self.assertEqual(extra.count(b'run_codex isolated >'), 1)
        self.assertIn(b'--sandbox read-only', extra)
        self.assertIn(b'--ignore-user-config', extra)
        self.assertIn(b'mailbox_shell_marker_absent', extra)
        for name, body in value.bodies.items():
            if name.endswith('.sh') or name == 'init':
                self.assertNotIn(payload, body)
                parsed = subprocess.run(['/bin/sh', '-n'], input=body, capture_output=True, timeout=5)
                self.assertEqual(parsed.returncode, 0, parsed.stderr)
        bridge = value.bodies['probe/http-bridge.sh']
        self.assertEqual(bridge, program.HTTP_BRIDGE.replace('"$size" -le 1048576',
                         '"$size" -le 2097152').encode('ascii'))
        self.assertIn(b'"$length" -le 2097000', bridge)
        original = self.build(payload)
        for name in original.bodies:
            if name not in ('probe/additional-controls.sh','probe/http-bridge.sh'):
                self.assertEqual(value.bodies[name], original.bodies[name])
        with patch.object(program,'HTTP_BRIDGE',program.HTTP_BRIDGE+'\n'+program.HTTP_BRIDGE), self.assertRaises(Refused):
            program.Program(payload,'target/private/key',profile=program.PROFILE_ID,
                            variant=program.MAILBOX_INPUT_DIAGNOSTIC)
        self.assertFalse(value.receipt()['image_qualified'])
        self.assertFalse(value.receipt()['launch_qualified'])
        for changed in (program.SERIAL_COMPLETION_EXTRA.replace(
                            "  -- 'Return the supplied synthetic startup marker.'", 'missing'),
                        program.SERIAL_COMPLETION_EXTRA + '\nkill "$server"; wait "$server"'):
            with patch.object(program, 'SERIAL_COMPLETION_EXTRA', changed), self.assertRaises(Refused):
                program.Program(b'probe', 'target/private/key', profile=program.PROFILE_ID,
                                variant=program.MAILBOX_INPUT_DIAGNOSTIC)

    def test_typed_input_path_profile_bounds_refuse_before_program(self):
        for value in (b'',b'x'*65537,'text',bytearray(b'input'),None):
            with self.assertRaises(Refused):self.build(value)
        for value in ('/absolute','../escape','target/.git/key','target/$(command)','target/space path','x'*1025,True,None):
            with self.assertRaises(Refused):self.build(private_relative=value)
        for value in ('other',True,None):
            with self.assertRaises(Refused):self.build(profile=value)
        self.assertEqual(self.build(b'x'*65536).entries[3].size,65536)

    def test_bodies_and_entries_are_immutable_and_oversized_template_refuses(self):
        result=self.build()
        with self.assertRaises(TypeError):result.bodies['init']=b'replaced'
        with self.assertRaises(TypeError):result.hashes['init']='a'*64
        with patch.object(program,'PROTECTED_BOOT','x'*65537),self.assertRaises(Refused):self.build()

    def test_original_probe_templates_remain_identical_shared_objects(self):
        self.assertIs(guest.BOOT_INIT,program.BOOT_INIT);self.assertIs(guest.ROOT_INIT,program.ROOT_INIT)
        self.assertIs(channel.RUNTIME,program.CHANNEL_RUNTIME);self.assertIs(channel.EXTRA,program.CHANNEL_EXTRA)
        self.assertIs(inference.BRIDGE,program.HTTP_BRIDGE);self.assertIs(inference.EXTRA,program.SYNTHETIC_EXTRA)
        self.assertEqual(channel.EXTRA,channel.RUNTIME+channel.EXTRA[len(channel.RUNTIME):])
        self.assertTrue(inference.EXTRA.startswith(channel.RUNTIME))

    def test_physical_prerequisites_precede_untrusted_cli_and_protected_failure_exits(self):
        boot=program.PROTECTED_BOOT;root=program.PROTECTED_ROOT;extra=program.PROTECTED_EXTRA
        self.assertIn('set -eu',boot);self.assertIn('poweroff -f; exit 1;',boot)
        self.assertLess(boot.index('fail()'),boot.index('mount -t proc'))
        self.assertIn('mount -t proc proc /proc || fail',boot)
        self.assertIn('test ! -L "/$path"',root);self.assertIn('755:0:0',root)
        self.assertIn('virtual_proc_mount',root);self.assertIn('cmp -s /etc/mtab /proc/mounts',root)
        self.assertLess(root.index('virtual_proc_mount'),root.index('/probe/additional-controls.sh'))
        self.assertLess(extra.index('755:1001:1001'),extra.index('/opt/codex/bin/codex --version'))
        for flag in ('--ignore-user-config','--ignore-rules','--strict-config','--sandbox read-only','--ephemeral'):
            self.assertIn(flag,extra)
        self.assertIn('reasonbraid.inference',extra)
        self.assertIn('reasonbraid-probe-model',extra)

    def test_fixed_content_fits_conditional_placement_and_required_bridge_is_planned(self):
        layers=fixture();generated=self.build()
        with patch.object(placement,'METADATA_PINS',pins(layers)),patch.object(placement,'KNOWN_OVERLAYS',overlays(layers)):
            planned=placement.Placement(layers,generated.entries,profile=program.PROFILE_ID)
        self.assertEqual(planned.receipt()['generated_entries'],9)
        self.assertIn('probe/http-bridge.sh',[record.entry.name for record in planned.plans['generated-controls'].records])

    def test_diagnostic_binds_real_program_metadata_without_any_artifact_or_launch(self):
        layers=fixture()
        with patch.object(diagnostic,'load_layers',return_value=(layers,[])), \
             patch.object(placement,'METADATA_PINS',pins(layers)),patch.object(placement,'KNOWN_OVERLAYS',overlays(layers)):
            receipt=diagnostic.probe('base','tar','apk','target/private/key')
        self.assertEqual(receipt['program']['generated_entries'],9)
        self.assertEqual(receipt['placement']['generated_entries'],9)
        self.assertEqual(receipt['output_files_created'],0)
        self.assertIs(receipt['launch_qualified'],False)

    def test_all_fixed_and_protected_scripts_pass_public_shell_syntax_without_execution(self):
        scripts=(program.BOOT_INIT,program.ROOT_INIT,program.CHANNEL_RUNTIME,program.CHANNEL_EXTRA,
                 program.HTTP_BRIDGE,program.SYNTHETIC_EXTRA,program.PROTECTED_BOOT,program.PROTECTED_ROOT,program.PROTECTED_EXTRA)
        for text in scripts:
            result=subprocess.run(['/bin/sh','-n'],input=text.encode('ascii'),capture_output=True,timeout=5)
            self.assertEqual(result.returncode,0,result.stderr.decode())


if __name__=='__main__':unittest.main()
