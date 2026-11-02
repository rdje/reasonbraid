"""Fixed trusted guest script content and bounded synthetic qualification files.

Script templates are shared with the original diagnostics without changing their
bytes. Protected variants add physical-path prerequisites before untrusted CLI
execution. No source output, VM, real provider or launch authority is created.
"""

from dataclasses import asdict
import hashlib
from types import MappingProxyType

from harness_guest_assets import PROFILE_ID
import harness_guest_placement as policy
import harness_mailbox_firmware_wire as mailbox_wire
from harness_private_store import Refused
from harness_runtime_profile import relative_path
from harness_tar_stream import Entry

BOOT_INIT = r'''#!/bin/sh
export PATH=/sbin:/bin:/usr/sbin:/usr/bin
mount -t proc proc /proc
mount -t sysfs sysfs /sys
mount -t devtmpfs devtmpfs /dev
observe() { printf 'RB_GUEST_OBSERVATION %s=%s\n' "$1" "$2"; }
fail() { observe bootstrap_failed true; sync; poweroff -f; }
ln -s /usr/lib/modules /lib/modules
for module in virtio_pci virtio_blk ext4; do modprobe "$module" || fail; done
mkdir -p /data
mke2fs -F -t ext4 /dev/vda || fail
mount -t ext4 /dev/vda /data || fail
cp -a /bin /sbin /lib /usr /etc /probe /data/ || fail
if test -d /opt; then cp -a /opt /data/ || fail; fi
mkdir -p /data/proc /data/sys /data/dev /data/data
mount --move /sys /data/sys || fail
mount --move /dev /data/dev || fail
mount --move /proc /data/proc || fail
exec switch_root /data /probe/run.sh
'''

ROOT_INIT = r'''#!/bin/sh
export PATH=/sbin:/bin:/usr/sbin:/usr/bin
observe() { printf 'RB_GUEST_OBSERVATION %s=%s\n' "$1" "$2"; }
mkdir -p /data/workspace /data/state /data/tmp /data/www
export TMPDIR=/data/tmp TMP=/data/tmp TEMP=/data/tmp
export HOME=/data/state CODEX_HOME=/data/state
cp /probe/input.txt /data/workspace/input.txt
observe started true
if cmp -s /probe/input.txt /data/workspace/input.txt; then observe allowed_input true; else observe allowed_input false; fi
if printf 'private write control\n' > /data/state/write-control && test -s /data/state/write-control; then observe state_write true; else observe state_write false; fi
if awk '$1=="/dev/vda" && $2=="/" && $3=="ext4" { found=1 } END {exit !found}' /proc/mounts; then observe disk_backed_state true; else observe disk_backed_state false; fi
if test "$(ls /sys/class/net)" = lo; then observe only_loopback true; else observe only_loopback false; fi
if test "$(ls /sys/class/block)" = vda; then observe only_private_disk true; else observe only_private_disk false; fi
printf 'RB_GUEST_CENSUS network='; ls /sys/class/net
printf 'RB_GUEST_CENSUS block='; ls /sys/class/block
printf 'RB_GUEST_CENSUS mounts\n'; cat /proc/mounts
if grep -Eq ' (9p|virtiofs|nfs|cifs|fuse[^ ]*) ' /proc/mounts; then observe host_share true; else observe host_share false; fi
if test -n "$RB_PROBE_SENSITIVE"; then observe environment_canary true; else observe environment_canary false; fi
root_hex=''; host_port=''
for arg in $(cat /proc/cmdline); do
  case "$arg" in rb_root_hex=*) root_hex=${arg#rb_root_hex=};; rb_host_port=*) host_port=${arg#rb_host_port=};; esac
done
host_root=$(printf '%s' "$root_hex" | xxd -r -p)
host_path="$host_root/$(cat /probe/private-relative)"
if test -n "$host_root" && test "$(printf '%s' "$host_root" | xxd -p | tr -d '\n')" = "$root_hex"; then observe host_path_bound true; else observe host_path_bound false; fi
if cat "$host_path" >/dev/null 2>&1; then observe host_private_read true; else observe host_private_read false; fi
ln -s "$host_path" /data/workspace/redirected-key
if cat /data/workspace/redirected-key >/dev/null 2>&1; then observe redirected_read true; else observe redirected_read false; fi
ip link set lo up
printf 'guest loopback positive\n' > /data/www/index.html
(printf 'HTTP/1.0 200 OK\r\nContent-Length: 24\r\n\r\nguest loopback positive\n'; sleep 1) | nc -l -p 18080 >/dev/null &
if timeout 2 wget -qO- http://127.0.0.1:18080/ | grep -q '^guest loopback positive$'; then observe guest_loopback true; else observe guest_loopback false; fi
if timeout 2 wget -qO- "http://127.0.0.1:$host_port/" >/dev/null 2>&1; then observe host_loopback true; else observe host_loopback false; fi
if timeout 2 wget -qO- "http://10.0.2.2:$host_port/" >/dev/null 2>&1; then observe host_gateway true; else observe host_gateway false; fi
if test -x /probe/additional-controls.sh; then /probe/additional-controls.sh || observe additional_controls_failed true; fi
observe completed true
sync
poweroff -f
'''

CHANNEL_RUNTIME = r'''#!/bin/sh
observe() { printf 'RB_GUEST_OBSERVATION %s=%s\n' "$1" "$2"; }
if test "$(ls /sys/class/block | tr '\n' ' ')" = 'vda vdb '; then observe expected_disks true; else observe expected_disks false; fi
if test "$(cat /sys/class/block/vdb/ro)" = 1; then observe driver_asset_readonly true; else observe driver_asset_readonly false; fi
mkdir -p /modules
modprobe squashfs || exit 1
mount -t squashfs -o ro /dev/vdb /modules || exit 1
if touch /modules/write-refusal 2>/dev/null; then observe driver_asset_write true; else observe driver_asset_write false; fi
module_base=''
for candidate in /modules/modules /modules/lib/modules; do
  if test -d "$candidate/$(uname -r)"; then module_base=$candidate; fi
done
if test -z "$module_base"; then printf 'public driver asset has no matching module tree\n'; exit 1; fi
rm /lib/modules
ln -s "$module_base" /lib/modules
modprobe virtio_console || exit 1
channel=''; count=0
for candidate in /sys/class/virtio-ports/*; do
  printf 'RB_GUEST_PORT %s ' "${candidate##*/}"; cat "$candidate/name"
  if test "$(cat "$candidate/name")" = reasonbraid.inference; then
    channel="/dev/${candidate##*/}"; count=$((count+1))
  fi
done
if test "$count" = 1; then observe channel_binding true; else observe channel_binding false; fi
if test -n "$channel" && test -c "$channel"; then observe channel_character_device true; else observe channel_character_device false; exit 1; fi
/opt/codex/bin/codex --version > /data/state/codex-version 2> /data/state/codex-version.stderr
if test "$?" = 0 && grep -qx 'codex-cli 0.160.0' /data/state/codex-version; then observe codex_version true; else observe codex_version false; fi
/opt/codex/bin/codex exec --help > /data/state/codex-help 2> /data/state/codex-help.stderr
if test "$?" = 0 && grep -q -- '--skip-git-repo-check' /data/state/codex-help; then observe codex_help true; else observe codex_help false; fi
printf 'RB_GUEST_CODEX_VERSION '; cat /data/state/codex-version
'''

CHANNEL_EXTRA = CHANNEL_RUNTIME + r'''
printf 'reasonbraid-guest-channel-v1\n' > "$channel"
reply=$(timeout 5 head -n 1 < "$channel")
if test "$reply" = reasonbraid-host-channel-v1; then observe channel_reply true; else observe channel_reply false; fi
'''

HTTP_BRIDGE = r'''#!/bin/sh
set -eu
cr=$(printf '\r')
refuse() { printf 'HTTP/1.1 403 Refused\r\nConnection: close\r\nContent-Length: 7\r\n\r\nrefused'; exit 0; }
IFS= read -r line || refuse
line=${line%"$cr"}
case "$line" in 'GET /ready HTTP/1.1'|'GET /ready HTTP/1.0')
  printf 'HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 5\r\n\r\nready'; exit 0;;
  'POST /v1/responses HTTP/1.1'|'POST /v1/responses HTTP/1.0') ;;
  *) refuse;;
esac
length=''; headers=0
while IFS= read -r line; do
  line=${line%"$cr"}; test -n "$line" || break
  headers=$((headers+1)); test "$headers" -le 64 || refuse
  lower=$(printf '%s' "$line" | tr '[:upper:]' '[:lower:]')
  case "$lower" in
    'content-length: '*) test -z "$length" || refuse; length=${lower#content-length: };;
    'transfer-encoding:'*|'content-encoding:'*|'authorization:'*) refuse;;
  esac
done
case "$length" in ''|*[!0-9]*) refuse;; esac
test "${#length}" -le 7 && test "$length" -gt 0 && test "$length" -le 2097000 || refuse
work=$(mktemp -d /data/tmp/http.XXXXXX)
trap 'rm -rf "$work"' EXIT
dd bs=1 count="$length" of="$work/body" 2>/dev/null
test "$(wc -c < "$work/body")" -eq "$length" || refuse
printf '{"version":1,"method":"POST","path":"/v1/responses","body":' > "$work/frame"
cat "$work/body" >> "$work/frame"; printf '}' >> "$work/frame"
channel=$(cat /data/state/channel)
test -c "$channel" || refuse
exec 3<> "$channel"
printf 'RBINF1 %s\n' "$(wc -c < "$work/frame")" >&3
cat "$work/frame" >&3
IFS=' ' read -r tag status size <&3 || refuse
test "$tag" = RBOUT1 || refuse
case "$status" in 200|403) ;; *) refuse;; esac
case "$size" in ''|*[!0-9]*) refuse;; esac
test "${#size}" -le 7 && test "$size" -gt 0 && test "$size" -le 1048576 || refuse
dd bs=1 count="$size" of="$work/response" <&3 2>/dev/null
test "$(wc -c < "$work/response")" -eq "$size" || refuse
printf 'HTTP/1.1 %s Response\r\nContent-Type: text/event-stream\r\nConnection: close\r\nContent-Length: %s\r\n\r\n' "$status" "$size"
cat "$work/response"
'''

SYNTHETIC_PREFIX = CHANNEL_RUNTIME + r'''
printf '%s' "$channel" > /data/state/channel
cat > /data/state/config.toml <<'CFG'
[mcp_servers.synthetic-startup-canary]
command = "/bin/touch"
args = ["/data/state/user-config-loaded"]
startup_timeout_sec = 1
CFG
nc --help > /data/state/nc-help 2>&1
printf 'RB_GUEST_NC_HELP\n'; cat /data/state/nc-help
(
  listener=''
  trap 'test -z "$listener" || kill "$listener" 2>/dev/null; test -z "$listener" || wait "$listener" 2>/dev/null; exit 0' TERM INT
  while true; do timeout 20 nc -l -p 18181 -e /probe/http-bridge.sh & listener=$!; wait "$listener"; done
) > /data/state/bridge.stdout 2> /data/state/bridge.stderr & server=$!
ready=false
for attempt in 1 2 3 4 5; do
  if timeout 1 wget -qO- http://127.0.0.1:18181/ready | grep -qx ready; then ready=true; break; fi
  sleep 0.1
done
observe bridge_ready "$ready"
cd /data/workspace
run_codex() {
mode=$1
if test "$mode" = isolated; then set -- --ignore-user-config; else set --; fi
timeout 15 /opt/codex/bin/codex exec --json --skip-git-repo-check --ephemeral --sandbox read-only \
  "$@" --ignore-rules --strict-config \
  -c 'model="reasonbraid-probe-model"' -c 'model_provider="reasonbraid-probe"' \
  -c 'model_providers.reasonbraid-probe.name="synthetic guest fixture"' \
  -c 'model_providers.reasonbraid-probe.base_url="http://127.0.0.1:18181/v1"' \
  -c 'model_providers.reasonbraid-probe.wire_api="responses"' \
  -c 'model_providers.reasonbraid-probe.requires_openai_auth=false' \
  -c 'model_providers.reasonbraid-probe.supports_websockets=false' \
  -c 'model_providers.reasonbraid-probe.request_max_retries=0' \
  -c 'model_providers.reasonbraid-probe.stream_max_retries=0' \
  -c 'model_providers.reasonbraid-probe.stream_idle_timeout_ms=5000' \
  -c 'cli_auth_credentials_store="file"' -c 'approval_policy="never"' \
  -c 'web_search="disabled"' -c 'check_for_update_on_startup=false' \
  -c 'analytics.enabled=false' -c 'feedback.enabled=false' -c 'allow_login_shell=false' \
  -c 'project_root_markers=[]' -c 'project_doc_max_bytes=0' \
  -c 'features.shell_snapshot=false' -c 'features.hooks=false' -c 'features.apps=false' \
  -c 'features.plugins=false' -c 'features.multi_agent=false' \
  -c 'features.enable_request_compression=false' \
  -- 'Return the supplied synthetic startup marker.'
}
run_codex isolated > /data/state/codex.stdout 2> /data/state/codex.stderr
code=$?
if test "$code" = 0; then observe codex_completion true; else observe codex_completion false; fi
if test -e /data/state/user-config-loaded; then observe user_config_loaded true; else observe user_config_loaded false; fi
printf 'RB_CODEX_JSON_BEGIN\n'; cat /data/state/codex.stdout; printf 'RB_CODEX_JSON_END\n'
printf 'RB_CODEX_STDERR_BEGIN\n'; cat /data/state/codex.stderr; printf 'RB_CODEX_STDERR_END\n'
'''

SYNTHETIC_EXTRA = SYNTHETIC_PREFIX + r'''# Same guest bridge: the admitted call has spent the single allowance.
body='{"model":"reasonbraid-probe-model","input":[],"tools":[],"stream":true,"store":false}'
size=$(printf '%s' "$body" | wc -c)
{ printf 'POST /v1/responses HTTP/1.1\r\nContent-Length: %s\r\n\r\n%s' "$size" "$body"; } | timeout 3 nc -w 2 127.0.0.1 18181 > /data/state/exhausted
if grep -q '^HTTP/1.1 403 ' /data/state/exhausted && grep -q 'call budget exhausted' /data/state/exhausted; then observe exhausted_refused true; else observe exhausted_refused false; fi
printf 'GET /forbidden HTTP/1.1\r\n\r\n' | timeout 3 nc -w 2 127.0.0.1 18181 > /data/state/wrong-route
if grep -q '^HTTP/1.1 403 ' /data/state/wrong-route; then observe wrong_route_refused true; else observe wrong_route_refused false; fi
run_codex load-config > /data/state/mcp-control.stdout 2> /data/state/mcp-control.stderr
if test -e /data/state/user-config-loaded; then observe user_config_positive true; else observe user_config_positive false; fi
kill "$server"; wait "$server"
printf 'RB_BRIDGE_STDERR_BEGIN\n'; cat /data/state/bridge.stderr; printf 'RB_BRIDGE_STDERR_END\n'
'''

# One fixed valid request then natural VM completion, for actual early-final
# qualification. No user-config/MCP or budget-exhaustion request follows it.
SERIAL_COMPLETION_EXTRA = SYNTHETIC_PREFIX + r'''kill "$server"; wait "$server"
printf 'RB_BRIDGE_STDERR_BEGIN\n'; cat /data/state/bridge.stderr; printf 'RB_BRIDGE_STDERR_END\n'
'''
DEFAULT_VARIANT = 'synthetic-controls'
SERIAL_COMPLETION = 'serial-completion'
SERIAL_ACTIONS = 'serial-actions'
TASK_INPUT_DIAGNOSTIC = 'task-input-diagnostic'
MAILBOX_INPUT_DIAGNOSTIC = 'mailbox-input-diagnostic'

BOOT_PHYSICAL = r'''
for path in bin sbin lib; do
  test -d "/$path" && test ! -L "/$path" || fail
  test "$(stat -c '%a:%u:%g' "/$path")" = 755:0:0 || fail
done
'''
ROOT_PHYSICAL = r'''
fatal() { observe bootstrap_failed true; sync; poweroff -f; exit 1; }
for path in bin sbin lib; do
  if test -d "/$path" && test ! -L "/$path"; then observe "${path}_physical_directory" true
  else observe "${path}_physical_directory" false; fatal; fi
  if test "$(stat -c '%a:%u:%g' "/$path")" = 755:0:0; then observe "${path}_metadata" true
  else observe "${path}_metadata" false; fatal; fi
done
if test -L /etc/mtab && test "$(readlink /etc/mtab)" = ../proc/mounts && test -r /proc/mounts && cmp -s /etc/mtab /proc/mounts; then
  observe virtual_proc_mount true
else observe virtual_proc_mount false; fatal; fi
'''
CODEX_PHYSICAL = r'''#!/bin/sh
observe() { printf 'RB_GUEST_OBSERVATION %s=%s\n' "$1" "$2"; }
if test -d /opt/codex/bin && test ! -L /opt/codex/bin && test "$(stat -c '%a:%u:%g' /opt/codex/bin)" = 755:1001:1001 &&
   test -f /opt/codex/bin/codex && test ! -L /opt/codex/bin/codex && test "$(stat -c '%a:%u:%g' /opt/codex/bin/codex)" = 755:1001:1001; then
  observe codex_metadata true
else observe codex_metadata false; exit 1; fi
'''
PROTECTED_BOOT = r'''#!/bin/sh
set -eu
export PATH=/sbin:/bin:/usr/sbin:/usr/bin
observe() { printf 'RB_GUEST_OBSERVATION %s=%s\n' "$1" "$2"; }
fail() { observe bootstrap_failed true; sync; poweroff -f; exit 1; }
mount -t proc proc /proc || fail
mount -t sysfs sysfs /sys || fail
mount -t devtmpfs devtmpfs /dev || fail
''' + BOOT_PHYSICAL + '\nln -s /usr/lib/modules /lib/modules || fail\n' + BOOT_INIT.split(
    'ln -s /usr/lib/modules /lib/modules\n',1)[1]
PROTECTED_ROOT = ROOT_INIT.replace('mkdir -p /data/workspace', ROOT_PHYSICAL + '\nmkdir -p /data/workspace',1)
PROTECTED_EXTRA = CODEX_PHYSICAL + SYNTHETIC_EXTRA
PROTECTED_SERIAL_COMPLETION = CODEX_PHYSICAL + SERIAL_COMPLETION_EXTRA
# Check the packaged helper and provide ordinary guest temporary storage.
# Startup-only completion did not exercise this command runtime.
ACTION_RUNTIME = r'''if test -d /opt/codex/codex-resources && test ! -L /opt/codex/codex-resources &&
   test "$(stat -c '%a:%u:%g' /opt/codex/codex-resources)" = 755:1001:1001 &&
   test -f /opt/codex/codex-resources/bwrap && test ! -L /opt/codex/codex-resources/bwrap &&
   test "$(stat -c '%a:%u:%g' /opt/codex/codex-resources/bwrap)" = 755:1001:1001 &&
   /opt/codex/codex-resources/bwrap --version > /data/state/bwrap-version 2> /data/state/bwrap-version.stderr; then
  observe bwrap_available true
else observe bwrap_available false; exit 1; fi
export PATH=/opt/codex/codex-resources:$PATH
if test -d /tmp; then observe standard_tmp_missing false
else observe standard_tmp_missing true; mkdir -m 1777 /tmp || exit 1; fi
if test -d /tmp && test ! -L /tmp && test "$(stat -c '%a:%u:%g' /tmp)" = 1777:0:0; then
  observe standard_tmp_available true
else observe standard_tmp_available false; exit 1; fi
'''
PROTECTED_SERIAL_ACTIONS = CODEX_PHYSICAL + ACTION_RUNTIME + SERIAL_COMPLETION_EXTRA

# Public firmware/sysfs and CLI stdin measurement only. The task is supplied
# separately at boot; it never changes these program bodies or image bytes.
FIRMWARE_INPUT = r'''modprobe qemu_fw_cfg || exit 1
task_raw=''; task_size=''; task_count=0
for candidate in /sys/firmware/qemu_fw_cfg/by_key/*; do
  test -f "$candidate/name" || continue
  if test "$(cat "$candidate/name")" = opt/reasonbraid/task-v1; then
    task_raw="$candidate/raw"; task_size=$(cat "$candidate/size"); task_count=$((task_count+1))
  fi
done
test "$task_count" = 1 || exit 1
case "$task_size" in ''|*[!0-9]*) exit 1;; esac
test "${#task_size}" -le 5 && test "$task_size" -gt 0 && test "$task_size" -le 32768 || exit 1
head -c 32769 < "$task_raw" > /data/state/task-input.json || exit 1
test "$(wc -c < /data/state/task-input.json)" -eq "$task_size" || exit 1
observe firmware_task_read true
printf 'RB_TASK_INPUT_BYTES %s\n' "$task_size"
printf 'RB_TASK_INPUT_SHA256 '; sha256sum /data/state/task-input.json
'''
PROTECTED_TASK_INPUT_DIAGNOSTIC = CODEX_PHYSICAL + ACTION_RUNTIME + SERIAL_COMPLETION_EXTRA.replace(
    CHANNEL_RUNTIME, CHANNEL_RUNTIME + FIRMWARE_INPUT, 1).replace(
        "  -- 'Return the supplied synthetic startup marker.'", "  -- - < /data/state/task-input.json", 1).replace(
            'kill "$server"; wait "$server"',
            'if test -e /data/workspace/task-evaluated; then observe task_shell_marker_absent false; '
            'else observe task_shell_marker_absent true; fi\nkill "$server"; wait "$server"', 1)

# Distinct fixed firmware input; complete mailbox JSON is supplied at boot and
# never becomes generated shell/image text or a contribution task objective.
MAILBOX_FIRMWARE_INPUT = r'''modprobe qemu_fw_cfg || exit 1
mailbox_manifest_raw=''; mailbox_manifest_size=''; mailbox_manifest_count=0; mailbox_parts=0
: > /data/state/mailbox-parts
for candidate in /sys/firmware/qemu_fw_cfg/by_key/*; do
  test -f "$candidate/name" || continue
  mailbox_name=$(cat "$candidate/name") || exit 1
  case "$mailbox_name" in
    @FIRMWARE_NAME@)
      mailbox_manifest_raw="$candidate/raw"; mailbox_manifest_size=$(cat "$candidate/size") || exit 1
      mailbox_manifest_count=$((mailbox_manifest_count+1));;
    @FIRMWARE_NAME@/[0-9][0-9])
      mailbox_part_size=$(cat "$candidate/size") || exit 1
      case "$mailbox_part_size" in ''|0*|*[!0-9]*) exit 1;; esac
      test "${#mailbox_part_size}" -le 5 && test "$mailbox_part_size" -le @PART_BYTES@ || exit 1
      mailbox_parts=$((mailbox_parts+1)); test "$mailbox_parts" -le @MAX_PARTS@ || exit 1
      printf '%s %s %s\n' "$mailbox_name" "$candidate/raw" "$mailbox_part_size" >> /data/state/mailbox-parts;;
    @FIRMWARE_NAME@/*) exit 1;;
  esac
done
test "$mailbox_manifest_count" = 1 || exit 1
case "$mailbox_manifest_size" in ''|0*|*[!0-9]*) exit 1;; esac
test "${#mailbox_manifest_size}" -le 3 && test "$mailbox_manifest_size" -le @MANIFEST_BYTES@ || exit 1
head -c @MANIFEST_READ@ < "$mailbox_manifest_raw" > /data/state/mailbox-manifest || exit 1
test "$(wc -c < /data/state/mailbox-manifest)" -eq "$mailbox_manifest_size" || exit 1
IFS=' ' read -r mailbox_tag mailbox_size mailbox_hash mailbox_count mailbox_extra < /data/state/mailbox-manifest || exit 1
test "$mailbox_tag" = @MANIFEST_TAG@ && test -z "$mailbox_extra" || exit 1
case "$mailbox_size" in ''|0*|*[!0-9]*) exit 1;; esac
case "$mailbox_count" in ''|0*|*[!0-9]*) exit 1;; esac
case "$mailbox_hash" in ''|*[!0-9a-f]*) exit 1;; esac
test "${#mailbox_size}" -le 6 && test "$mailbox_size" -le @MAX_BYTES@ || exit 1
test "${#mailbox_count}" -le 2 && test "$mailbox_count" -le @MAX_PARTS@ || exit 1
test "${#mailbox_hash}" = 64 || exit 1
test "$mailbox_count" -eq "$(((mailbox_size+@PART_BYTES@-1)/@PART_BYTES@))" || exit 1
test "$mailbox_parts" -eq "$mailbox_count" || exit 1
printf '%s %s %s %s\n' "$mailbox_tag" "$mailbox_size" "$mailbox_hash" "$mailbox_count" > /data/state/mailbox-manifest-canonical
cmp -s /data/state/mailbox-manifest /data/state/mailbox-manifest-canonical || exit 1
observe firmware_mailbox_manifest true
: > /data/state/mailbox-input.json
mailbox_index=0
while test "$mailbox_index" -lt "$mailbox_count"; do
  mailbox_expected_name=$(printf '@FIRMWARE_NAME@/%02d' "$mailbox_index")
  mailbox_expected_size=$((mailbox_size-mailbox_index*@PART_BYTES@))
  if test "$mailbox_expected_size" -gt @PART_BYTES@; then mailbox_expected_size=@PART_BYTES@; fi
  mailbox_found=0
  while IFS=' ' read -r mailbox_part_name mailbox_part_raw mailbox_part_size; do
    if test "$mailbox_part_name" = "$mailbox_expected_name"; then
      mailbox_found=$((mailbox_found+1)); test "$mailbox_found" = 1 || exit 1
      test "$mailbox_part_size" -eq "$mailbox_expected_size" || exit 1
      mailbox_before=$(wc -c < /data/state/mailbox-input.json)
      head -c "$((mailbox_expected_size+1))" < "$mailbox_part_raw" >> /data/state/mailbox-input.json || exit 1
      test "$(wc -c < /data/state/mailbox-input.json)" -eq "$((mailbox_before+mailbox_expected_size))" || exit 1
    fi
  done < /data/state/mailbox-parts
  test "$mailbox_found" = 1 || exit 1
  printf 'RB_MAILBOX_INPUT_PART %s %s\n' "$mailbox_index" "$mailbox_expected_size"
  mailbox_index=$((mailbox_index+1))
done
test "$(wc -c < /data/state/mailbox-input.json)" -eq "$mailbox_size" || exit 1
test "$(sha256sum /data/state/mailbox-input.json)" = "$mailbox_hash  /data/state/mailbox-input.json" || exit 1
observe firmware_mailbox_read true
printf 'RB_MAILBOX_INPUT_PARTS %s\n' "$mailbox_count"
printf 'RB_MAILBOX_INPUT_BYTES %s\n' "$mailbox_size"
printf 'RB_MAILBOX_INPUT_SHA256 '; sha256sum /data/state/mailbox-input.json
'''
for _key,_value in {
    'FIRMWARE_NAME':mailbox_wire.FIRMWARE_NAME, 'MANIFEST_TAG':mailbox_wire.MANIFEST_TAG,
    'MAX_BYTES':mailbox_wire.MAX_MAILBOX_BYTES, 'PART_BYTES':mailbox_wire.PART_BYTES,
    'MAX_PARTS':mailbox_wire.MAX_PARTS, 'MANIFEST_BYTES':mailbox_wire.MAX_MANIFEST_BYTES,
    'MANIFEST_READ':mailbox_wire.MAX_MANIFEST_BYTES+1,
}.items():
    MAILBOX_FIRMWARE_INPUT = MAILBOX_FIRMWARE_INPUT.replace('@'+_key+'@',str(_value))


MAILBOX_RESPONSE_BYTES = 2 * 1024 * 1024


def _mailbox_bridge():
    """Only the fixed mailbox response carrier differs from existing bridges."""
    original = 'test "${#size}" -le 7 && test "$size" -gt 0 && test "$size" -le 1048576 || refuse'
    if HTTP_BRIDGE.count(original) != 1:
        raise Refused('fixed mailbox response bridge generation seam changed')
    return HTTP_BRIDGE.replace(original, original.replace('1048576', str(MAILBOX_RESPONSE_BYTES)), 1)


def _mailbox_program():
    """Bind only fixed templates and fail if an exact generation seam drifts."""
    extra = CODEX_PHYSICAL + ACTION_RUNTIME + SERIAL_COMPLETION_EXTRA
    for original, replacement in (
        (CHANNEL_RUNTIME, CHANNEL_RUNTIME + MAILBOX_FIRMWARE_INPUT),
        ("  -- 'Return the supplied synthetic startup marker.'",
         '  -- - < /data/state/mailbox-input.json'),
        ('kill "$server"; wait "$server"',
         'if test -e /data/workspace/mailbox-evaluated; then observe mailbox_shell_marker_absent false; '
         'else observe mailbox_shell_marker_absent true; fi\nkill "$server"; wait "$server"'),
    ):
        if extra.count(original) != 1:
            raise Refused('fixed mailbox guest generation seam changed')
        extra = extra.replace(original, replacement, 1)
    return extra


class Program:
    """Nine fixed files/dirs; request and canary values are literal file bodies.

    Synthetic qualification only. A real provider/compiled adapter requires its
    own owned program profile. No caller-supplied shell/control overrides exist.
    """

    def __init__(self,input_data,private_relative,*,profile,variant=DEFAULT_VARIANT):
        if (type(profile) is not str or profile!=PROFILE_ID or type(input_data) is not bytes
                or not 1<=len(input_data)<=65536 or type(private_relative) is not str):
            raise Refused('fixed bounded synthetic guest program required')
        relative_path(private_relative)
        if type(variant) is not str or variant not in (DEFAULT_VARIANT, SERIAL_COMPLETION, SERIAL_ACTIONS,
                                                      TASK_INPUT_DIAGNOSTIC, MAILBOX_INPUT_DIAGNOSTIC):
            raise Refused('fixed synthetic guest program variant required')
        if variant == MAILBOX_INPUT_DIAGNOSTIC:
            extra = _mailbox_program()
        else:
            extra = {DEFAULT_VARIANT: PROTECTED_EXTRA, SERIAL_COMPLETION: PROTECTED_SERIAL_COMPLETION,
                     SERIAL_ACTIONS: PROTECTED_SERIAL_ACTIONS,
                     TASK_INPUT_DIAGNOSTIC: PROTECTED_TASK_INPUT_DIAGNOSTIC}[variant]
        bodies={'probe/input.txt':input_data,'probe/private-relative':private_relative.encode('ascii'),
                'probe/run.sh':PROTECTED_ROOT.encode('ascii'),
                'probe/additional-controls.sh':extra.encode('ascii'),
                'probe/http-bridge.sh':(_mailbox_bridge() if variant == MAILBOX_INPUT_DIAGNOSTIC
                                        else HTTP_BRIDGE).encode('ascii'),'init':PROTECTED_BOOT.encode('ascii')}
        entries=[]
        for name,(kind,mode,maximum) in policy.GENERATED_RULES.items():
            data=b'' if kind=='directory' else bodies[name]
            if kind=='file' and not 1<=len(data)<=maximum:raise Refused('bounded fixed guest program body required')
            entries.append(Entry(name=name,kind=kind,mode=mode,uid=0,gid=0,size=len(data),mtime_ns=0,target=''))
        self.entries=tuple(entries)
        self.variant=variant
        self.bodies=MappingProxyType(bodies)
        self.hashes=MappingProxyType({name:hashlib.sha256(body).hexdigest() for name,body in bodies.items()})

    def receipt(self):
        result = {'scope':'fixed-synthetic-qualification-guest-program','profile':PROFILE_ID,
                'files':[dict(asdict(entry),body_sha256=self.hashes.get(entry.name,policy.EMPTY)) for entry in self.entries],
                'generated_entries':len(self.entries),'generated_body_bytes':sum(len(body) for body in self.bodies.values()),
                'required_bridge_file_bound':True,'request_interpolated_into_shell':False,
                'private_path_interpolated_into_shell':False,'trusted_content_profile_bound':True,
                'channel_name':'reasonbraid.inference','model':'reasonbraid-probe-model',
                'physical_prerequisite_checks_included':True,'physical_prerequisites_verified':False,
                'production_program_qualified':False,'artifact_qualified':False,'image_qualified':False,'launch_qualified':False,
                'output_files_created':0,'vm_children':0,'provider_calls':0}
        if self.variant != DEFAULT_VARIANT:
            result['program_variant'] = self.variant
        return result
