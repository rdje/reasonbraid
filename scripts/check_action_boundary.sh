#!/usr/bin/env bash
# ACTION-BOUNDARY pins reviewed source premises, not runtime confinement.
# Selected synthetic action evidence: PEER-COLLAB.4.3.2.3. Real-node B3 gates
# remain before opt-in; this static check neither executes nor qualifies them. CLI
# declarations do not disable internal commands or prevent private host reads.
# Count declarations across project-owned tracked src, including the fixed node
# fixture and task adapters. Its strict request/capability scope and absence from ordinary
# node dispatch remain pinned. The fixed owning task library flow is reviewed
# separately, including explicit typed Worker and configured CLI selection;
# selected startup/native evidence grants no operator end-to-end/live/full
# qualification.
# No submodule implementation is read. The census is textual, not a full Rust
# type/dataflow analysis; unsupported alias/derive forms fail for review.
# Legacy CLI/payload premises: SIGNOFF-REPAIR.13.1 and .10.1.1.
# Self-test: scripts/check_action_boundary.sh --self-test
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel)"; cd "$ROOT"

python3 -B - "${1:-}" <<'PY'
import subprocess, sys, pathlib, re, hashlib

SELF_TEST = (sys.argv[1] if len(sys.argv) > 1 else "") == "--self-test"

CLAUDE = "crates/reasonbraid-adapter/src/claude.rs"
CODEX = "crates/reasonbraid-adapter/src/codex.rs"
THREADS = "crates/reasonbraid-server/src/threads.rs"
WORK = "crates/reasonbraid-core/src/work.rs"
GUEST_DATA = "crates/reasonbraid-node/src/guest_adapter.rs"
GUEST_SDK = "crates/reasonbraid-node/src/guest_adapter/sdk.rs"
TASK_DATA = "crates/reasonbraid-node/src/guest_task.rs"
TASK_CONTEXT_DATA = "crates/reasonbraid-node/src/guest_task/context.rs"
TASK_SDK = "crates/reasonbraid-node/src/guest_adapter/task_sdk.rs"
SYSTEM_TASK_SDK = "crates/reasonbraid-node/src/guest_adapter/system_task_sdk.rs"
SYSTEM_TASK_COMPLETION = "crates/reasonbraid-node/src/guest_adapter/system_task_serial/completion.rs"
SYSTEM_TASK_WORK = "crates/reasonbraid-node/src/guest_adapter/task_work/system.rs"
SYSTEM_CONTEXT_WORK = "crates/reasonbraid-node/src/guest_adapter/task_work/system/context.rs"
SYSTEM_TASK_CONFIG = "crates/reasonbraid-node/src/guest_adapter/task_config/system.rs"
TASK_START = "crates/reasonbraid-node/src/node/host_admission/task_start.rs"
TASK_SUPERVISOR = "crates/reasonbraid-node/src/supervisor.rs"
TASK_WORK = "crates/reasonbraid-node/src/guest_adapter/task_work.rs"
TASK_CONTEXT_WORK = "crates/reasonbraid-node/src/guest_adapter/task_work/context.rs"
TASK_CONFIG = "crates/reasonbraid-node/src/guest_adapter/task_config.rs"
TASK_CONTEXT_CONFIG = "crates/reasonbraid-node/src/guest_adapter/task_config/context.rs"
TASK_WORKER = "crates/reasonbraid-node/src/worker.rs"
TASK_REGISTRY = "crates/reasonbraid-node/src/worker/task.rs"
SYSTEM_TASK_REGISTRY = "crates/reasonbraid-node/src/worker/task/system.rs"
TASK_CLI = "crates/reasonbraid-node/src/bin/rb-node.rs"
PINNED_IMPLEMENTERS = {
    ("crates/reasonbraid-adapter/src/claude.rs", "ClaudeCliAdapter"),
    ("crates/reasonbraid-adapter/src/codex.rs", "CodexCliAdapter"),
    ("crates/reasonbraid-adapter/src/fake.rs", "FakeAdapter"),
    ("crates/reasonbraid-adapter/src/bench/scripted.rs", "ScriptedAgent"),
    (GUEST_SDK, "GuestFixtureAdapter"),
    (TASK_SDK, "GuestTaskAdapter"),
    (SYSTEM_TASK_SDK, "GuestSystemTaskAdapter"),
}
GUEST_CALLER_FILES = {
    GUEST_DATA, GUEST_SDK, "crates/reasonbraid-node/src/lib.rs",
    "crates/reasonbraid-node/src/supervisor.rs",
}

TASK_CALLER_FILES = GUEST_CALLER_FILES | {TASK_DATA, TASK_SDK, TASK_WORK, TASK_CONTEXT_WORK, TASK_WORKER, TASK_REGISTRY, TASK_CLI}
# R1606: separate original system SDK library; no Worker/CLI opt-in.
SYSTEM_TASK_CALLER_FILES = {GUEST_DATA, SYSTEM_TASK_SDK, SYSTEM_TASK_WORK, SYSTEM_CONTEXT_WORK, TASK_SUPERVISOR, "crates/reasonbraid-node/src/lib.rs"}
SYSTEM_WORK_CALLER_FILES = {SYSTEM_TASK_WORK, SYSTEM_CONTEXT_WORK, SYSTEM_TASK_REGISTRY, TASK_WORK, GUEST_DATA, "crates/reasonbraid-node/src/lib.rs"}

# The payload keys the dispatch is allowed to carry. A NEW key is the breach:
# it is how "acquired bytes" or "evidence" would first reach a run.
PINNED_PAYLOAD_KEYS = {
    "kind", "agent_role", "subject", "objective",
    "reservation", "reservation_reason", "allow_possible_duplicate",
    "target_event_id",
}
PINNED_ADAPTER_IMPLS = len(PINNED_IMPLEMENTERS)
# Files that construct an AdapterCapabilities and must declare no tool support.
TOOL_DECL_FILES = [
    "crates/reasonbraid-adapter/src/claude.rs",
    "crates/reasonbraid-adapter/src/codex.rs",
    "crates/reasonbraid-adapter/src/bench/scripted.rs",
    "crates/reasonbraid-adapter/src/contract.rs",
    "crates/reasonbraid-node/src/bin/rb-node.rs",
    GUEST_DATA, TASK_DATA,
]


def exec_args(src, marker="const EXEC_ARGS"):
    """The string literals of the EXEC_ARGS const array, in order."""
    i = src.find(marker)
    if i < 0:
        return None
    j = src.find("];", i)
    if j < 0:
        return None
    return re.findall(r'"((?:[^"\\]|\\.)*)"', src[i:j])


def braced(src, start):
    """The text from the first `{` at or after `start` to its matching `}`."""
    open_i = src.find("{", start)
    if open_i < 0:
        return None
    depth, j = 0, open_i
    while j < len(src):
        if src[j] == "{":
            depth += 1
        elif src[j] == "}":
            depth -= 1
            if depth == 0:
                return src[open_i:j + 1]
        j += 1
    return None



# R1615: exact explicit system Task/context Worker impl only; CLI stays closed.
SYSTEM_WORKER_MARKER = "impl Worker<crate::GuestSystemTaskAdapter>"
PINNED_SYSTEM_WORKER_IMPL = "d8344df6c3e6c779811a21db7a211f35fa86340b62bd95310eadbda9f4f0a478"
PINNED_SYSTEM_TASK_REGISTRY = "5c44947c6ce06931b8d07f6b6545906576866721693cbaadabffe820d7773322"

# R1610 original context Work stays exact; R1615 admits its pinned registry only.
PINNED_SYSTEM_CONTEXT_WORK = "6bec0828425b6aa2e21584e42853e912771b357fdfae6a77e02fefb6bd354b9b"
PINNED_SYSTEM_CONTEXT_HANDOFF = "e95f2f3278a88c05fa4a6166d538f12dd6d7a0fda70f9edd8bf090a560c067bd"
SYSTEM_CONTEXT_CALLER_FILES = {SYSTEM_CONTEXT_WORK, SYSTEM_TASK_WORK, TASK_WORK, GUEST_DATA, "crates/reasonbraid-node/src/lib.rs", SYSTEM_TASK_REGISTRY}

# Exact reviewed request-parser bytes, including literal values. Scope moves
# require explicit review; this fingerprint is not a confinement proof.
PINNED_GUEST_REQUEST = "44204fad4cd972831df615a482c6db98a63c9000b6fa2ac4d826ef06382a81cf"
PINNED_GUEST_CAPABILITIES = "b6ae8140f3bfdbfa1da22feaf0239a63f103c320b44db527f399883a270a7e7d"
PINNED_GUEST_INVOKE = "1a5d41c93dcfaf79fad17fff453f4d143b3104247a073125d4483da22a19e735"

# R1554: reviewed v2 DATA only; legacy runtime still rejects it. The exact
# module may reference the fixed task label, never an adapter/factory/owner.
PINNED_TASK_CONTEXT_DATA = "ea9b21f76ecf480c059bc16ed6c451cd1a4990152fc862405ca45583b37c9ee1"
PINNED_TASK_REQUEST = "0590f321927d2abc7c3bff55258292193deeef42baf72b0cf7f9e5d5ebf6798c"
PINNED_TASK_CAPABILITIES = "b6ae8140f3bfdbfa1da22feaf0239a63f103c320b44db527f399883a270a7e7d"
PINNED_TASK_INVOKE = "76165eafbb1bb92d15b4feb8f06c7080c6168dd60e37f28e8a27892342a749f3"
# R1606: reviewed seventh Adapter, original system owners and joined proof.
# Authored source-review expectations; no runtime/provider qualification.
PINNED_SYSTEM_TASK_INVOKE = "fa9585f30ffe0278b8107641b994685ff5167f071151f6ca5b6d37fb0d5b1b73"
PINNED_SYSTEM_TASK_JOIN = "b42e6a8c0cac1fb011376f22f8960d11381499b51d88b9f5347f1b8bd8a9f677"
PINNED_SYSTEM_TASK_BIND = "22ea9f66785e4bead8875976b50c73394174d4c228ef5603673638b411e0ee45"
PINNED_SYSTEM_TASK_FACTORY = "36a785196227ced08f9ed32d26ac8da832ef91d3586a6059cca27c982b6ae8e3"
PINNED_SYSTEM_CONTEXT_FACTORY = "e726da4d876a6fb3bedee3f190103ecc8972f510fe56b6d473d86235d0e7ec7f"
PINNED_SYSTEM_TASK_COMPLETION = "596b26713cea2aac3e5851d78c8b0c57215515433dfec269b1418634f21e3c67"

# R1607: original settings3 Work owner only; Worker/CLI remain unselected.
PINNED_SYSTEM_WORK_SPAWN = "13c71cab28f3b7e63542ef31c46dd40204b58fb257c68eb4b49fd49689283007"
PINNED_SYSTEM_WORK_ADMISSION = "0ebbd261ab261f33c5c00ada5e0e34cce94eed60cb8cd101cf5e358567ab3cd7"
PINNED_SYSTEM_WORK_BOUND = "ffaa409a2affea5d3ceb3d28291d507bf00a67c941896205bc9a583231e9f73b"

# R1558: only an actual active context owner enters the fixed SDK. DATA
# comparison is consistency only; parser1/ack/join/Worker/CLI guards remain.
PINNED_TASK_CONTEXT_REQUEST_DATA = "3c3b72ca7a39ccf8fe486684bb84e9788cbdc437277c8ea0ec2e1f6aec12bafd"
PINNED_TASK_CONTEXT_VERSION = "8bacc0e0982d947a0ec95e184f6bb25e706ee9acafba8e9710d19845a464cf77"
PINNED_TASK_CONTEXT_ATTACHMENT = "244ac46efd6d67e4e5053d7b4867c652dd56c9ca04d701f0b0073e7049ad0500"
PINNED_TASK_CONTEXT_FACTORY = "c7ae7e6fea09ae39fa70965dfdc225cce1a9646ac771eb86138cec4492a6dd22"
# Reviewed original issuer→separate actual join→private proof→frozen finishing.
# R1561: legacy admission delegates only after actual binding. Its extracted
# SDK/join/private finishing tail is byte-identical and pinned separately. The
# one additive fixed context owner is reviewed whole, before admission/capture;
# copied DATA cannot enter it. Worker/CLI selection remains separately pending.
PINNED_TASK_WORK_FLOW = "8c5b19b02478e8fedfcc7585a08cc7975f96b6452b509c12c12a4a4570243bcf"
PINNED_TASK_WORK_BOUND = "677b2b3b2193ac2947ddffd1b72fac84c8cc2a5323486712d4fc1eb04fe69fb8"
PINNED_TASK_CONTEXT_WORK = "8dc8e692e63ccd8352e012b35205e58e08e43ef5576b06b231a8beffe70c3f81"
# Explicit typed Worker/registry scope; actual native success and Drop controls.
# R1517: mailbox-disabled task ctor and optional tick prefix reviewed; selected
# original Native frozen-terminal tick passes. All other task premises unchanged.
PINNED_TASK_WORKER_CTOR = "ca8d1b0b3376d1a339f408ad99bde0f70f5f261e607c172f63dc9fdfae4204dc"
PINNED_TASK_WORKER_PROCESS = "4fa52ddc36c96a2bd03793878b40b23a6f948b61a05d6bac26eb5e9992350a40"
PINNED_TASK_WORKER_TICK = "b09774fe2173b4a57ac6c02b319e7c781e664092664829b0aad05cfa3731b0d6"
PINNED_TASK_REGISTRY_START = "b144b8919168566ba8339611b45ab3845eefafadd00022843a4f78365bfca5bc"
PINNED_TASK_REGISTRY_POLL = "24729ae3029a2baf19a67d7aea264ace65a8900611862a3d59ba6a7185aa6a88"
PINNED_TASK_REGISTRY_DROP = "cd3ae4f0a4064cd048c87aff7efa084100f5db443c1c918e18e3214424f29dda"
PINNED_TASK_REGISTRY_JOIN = "75627aa2ba7fd572d59ba9652162f3e205a0d0b9113a5773a3e3e4efc5774768"
# R1562: separate typed config2 and explicit library constructor only. Registry
# retains actual legacy/context results, registers before start and delivers only
# actual settled original finishers. CLI remains exact version1/pinned unchanged.
# New metadata selects fixed routing, never original context/producer authority.
PINNED_TASK_WORKER_CONTEXT_CTOR = "3ae2bacd4e32a4b890a4d1a9576aa7c241b55ac96e3a9aaa2af2c621688aad40"
PINNED_TASK_REGISTRY_WHOLE = "acc0394a6f3ec71a68d2be17f9695a6432d1f7633af538c7e97712508c7090ed"
PINNED_TASK_CONFIG_LEGACY = "90213a29401c167a14a24ab9cda3d3b954a9c20641ca636724a845ab51e30606"
PINNED_TASK_CONFIG_BOUNDS = "cecb6ed634bb0b909fac335f53a81668a19a9ae8177bd8fc8d3f382c924e4df9"
PINNED_TASK_CONFIG_CONTEXT = "9aa3483858d1fcbf1917e011f8262078c1400857cec76abbd10e4ce5a8b08831"
# R1550: explicit protected Task resume reuses the current declaration API.
# Reviewed Args/selection/facts/main retain fresh Task enrollment, finite/platform
# checks, exact declared metadata and original Worker; mailbox resume is disjoint.
# Only resume retains/rechecks protected settings after both startup waits.
# Owning teardown/fatal-loop/Worker markers and all refusal controls stay intact.
# Static review only; focused CLI/service checks are separate and grant no Task
# execution/Native recovery, operator/live/full or runtime confinement claim.
# R1563: separate explicit fresh/resume context flags and held settings, fixed
# configured-only synthetic requirements, original signed9 declaration compare
# after reconcile and source checks after waits. Fresh enrollment preserves a
# local resumable journal before source refusal, before reconcile/Worker.
# No grant or model attestation.
# Legacy startup and actual owning teardown/fatal loop remain unchanged.
PINNED_TASK_CLI_ARGS = "35eb7bcb82c059a084ef81c99d8833ba920fde1fe910e16227f687fb4b54757c"
PINNED_TASK_CLI_MODE = "a0d3969bb46aae348ff30469ba2720d84a8314663d9de2dcf43a1acf714632f3"
PINNED_TASK_CLI_SELECT = "cb16bb278411745f1a1774081d9413103cfbc29c148fbb0312eda55f2f49762f"
PINNED_TASK_CLI_SOURCE = "e5913ae8e5dabdd553b8df1c62ab5542a156693e103b2f55a98e26d91d59394f"
PINNED_TASK_CLI_FACTS = "cd418899cafe4c737888950136b15be1fc5a42c7d8bd2fc84a947565950c36d6"
PINNED_TASK_CLI_MAIN = "9e24ba7b8a7f60df5cb6111c062c57e840be0f2d464518dfe137d0916b1a1988"
PINNED_TASK_CLI_OWNER = "673b3a4ac29983e46750c8af4245d142bf4c6b7c62cc4ec15359a17c155c3b12"
PINNED_TASK_CLI_LOOP = "112c24f393b07f82a5ae7eb55bb7b7dfd640f6e7e002816dd52128f691c64c5a"
# R1565: context-only fixed Unix INT/TERM registered before work polling;
# common heartbeat abort/join and actual Worker Drop consume original custody.
PINNED_TASK_CLI_SIGNAL = "1cee47d725d436fd16079ed1050e155bca376b0c93d99091842185867772e068"
# R1567: ordinary stop only ends scheduling; the original active tick is
# awaited before heartbeat join/owning Drop. No adapter/SDK permission change.
PINNED_TASK_CLI_ORDINARY_SIGNAL = "20d9697065f6a2815062157b6a40a5eee581c4daf2c1447202b9d2281c54e696"
PINNED_TASK_CLI_ORDINARY_LOOP = "cfd2867bfd1ec4361b2412654b80b82057a6b21dde5339a39016762b97e04cbf"



def production_sources():
    paths = subprocess.run(
        ["git", "-c", "submodule.recurse=false", "ls-files", "--", "crates/*/src/**"],
        check=True, capture_output=True, text=True).stdout.splitlines()
    sources = {}
    for name in paths:
        path = pathlib.Path(name)
        if path.suffix != ".rs" or "tests" in path.parts or path.name == "tests.rs" or path.name.endswith("_tests.rs"):
            continue
        if path.is_symlink():
            raise RuntimeError(f"production source symlink requires boundary review: {name}")
        sources[name] = path.read_text(encoding="utf-8") if path.is_file() else ""
    return sources


def adapter_implementers(sources):
    # Each match is a declaration, not a matching-file count. Current direct
    # and qualified trait paths, multiline/generic impl headers are supported.
    pattern = r"(?m)^\s*impl(?:\s*<[^;{}]*>)?\s+(?:[A-Za-z_]\w*\s*::\s*)*Adapter\s+for\s+([A-Za-z_]\w*)"
    return sorted((path, match.group(1)) for path, src in sources.items()
                  for match in re.finditer(pattern, src))


def census_breaches(sources):
    records = adapter_implementers(sources)
    breaches = []
    if records != sorted(PINNED_IMPLEMENTERS):
        breaches.append(f"production Adapter declarations moved: observed={records}; expected={sorted(PINNED_IMPLEMENTERS)}")
    for path, src in sources.items():
        if re.search(r"\bAdapter\s+as\s+[A-Za-z_]", src) or re.search(r"#\[derive\([^]]*\bAdapter\b", src):
            breaches.append(f"{path}: Adapter alias/derive is outside this textual census; review B3")
    return breaches


def guest_scope_breaches(sources):
    breaches = []
    data = sources.get(GUEST_DATA, "")
    marker = "impl TryFrom<&RunRequest> for GuestFixtureRun"
    start = data.find(marker)
    request = braced(data, start) if start >= 0 else None
    if request is None or hashlib.sha256(request.encode()).hexdigest() != PINNED_GUEST_REQUEST:
        breaches.append(f"{GUEST_DATA}: reviewed fixed request parser changed; guest action qualification remains DUE")
    profile = re.search(r'pub const GUEST_FIXTURE_PROFILE:\s*&str\s*=\s*"([^"]+)"', data)
    if profile is None or profile.group(1) != "darwin_arm64_serial_fixture":
        breaches.append(f"{GUEST_DATA}: fixed fixture profile label changed")
    start = data.find("pub fn capabilities()")
    capability_source = braced(data, start) if start >= 0 else None
    if capability_source is None or hashlib.sha256(capability_source.encode()).hexdigest() != PINNED_GUEST_CAPABILITIES:
        breaches.append(f"{GUEST_DATA}: reviewed fixture capability source changed")
    sdk = sources.get(GUEST_SDK, "")
    start = sdk.find("async fn invoke(&self")
    invocation = braced(sdk, start) if start >= 0 else None
    if invocation is None or hashlib.sha256(invocation.encode()).hexdigest() != PINNED_GUEST_INVOKE:
        breaches.append(f"{GUEST_SDK}: reviewed fixed invocation scope changed")
    start = sdk.find("fn capabilities(&self)")
    capability = braced(sdk, start) if start >= 0 else None
    if capability is None or re.sub(r"\s+", "", capability) != "{GuestFixtureRun::capabilities()}":
        breaches.append(f"{GUEST_SDK}: reviewed capability delegate changed")
    task = sources.get(TASK_DATA, "")
    task_sdk = sources.get(TASK_SDK, "")
    for path, source, marker, pin, label in (
        (TASK_DATA, task, "impl TryFrom<&RunRequest> for GuestTaskRun", PINNED_TASK_REQUEST, "request parser"),
        (TASK_DATA, task, "pub fn capabilities()", PINNED_TASK_CAPABILITIES, "capability source"),
        (TASK_SDK, task_sdk, "async fn invoke(&self", PINNED_TASK_INVOKE, "invocation binding"),
        (TASK_DATA, task, "pub(crate) fn matches_context_request_data(", PINNED_TASK_CONTEXT_REQUEST_DATA, "context request DATA consistency"),
        (TASK_DATA, task, "pub(crate) fn is_context_data(", PINNED_TASK_CONTEXT_VERSION, "context DATA selector"),
        (TASK_START, sources.get(TASK_START, ""), "pub(crate) fn from_context(", PINNED_TASK_CONTEXT_ATTACHMENT, "actual active context attachment"),
        (TASK_SUPERVISOR, sources.get(TASK_SUPERVISOR, ""), "pub fn prepare_guest_context_task_sdk(", PINNED_TASK_CONTEXT_FACTORY, "actual context SDK factory"),
        (TASK_WORK, sources.get(TASK_WORK, ""), "async fn run_admitted(", PINNED_TASK_WORK_FLOW, "original owning work flow"),
        (TASK_WORK, sources.get(TASK_WORK, ""), "async fn run_bound(", PINNED_TASK_WORK_BOUND, "original shared SDK join and private finishing"),
        (TASK_WORKER, sources.get(TASK_WORKER, ""), "pub fn new_guest_task(", PINNED_TASK_WORKER_CTOR, "pinned_task_worker_ctor"),
        (TASK_WORKER, sources.get(TASK_WORKER, ""), "pub fn new_guest_context_task(", PINNED_TASK_WORKER_CONTEXT_CTOR, "explicit context Worker constructor"),
        (TASK_CONFIG, sources.get(TASK_CONFIG, ""), "pub fn parse(", PINNED_TASK_CONFIG_LEGACY, "exact legacy configuration version"),
        (TASK_CONFIG, sources.get(TASK_CONFIG, ""), "fn parse_version(", PINNED_TASK_CONFIG_BOUNDS, "shared closed configuration bounds"),
        (TASK_CONTEXT_CONFIG, sources.get(TASK_CONTEXT_CONFIG, ""), "pub fn parse(", PINNED_TASK_CONFIG_CONTEXT, "exact context configuration version"),
        (TASK_WORKER, sources.get(TASK_WORKER, ""), "pub async fn process(&self", PINNED_TASK_WORKER_PROCESS, "pinned_task_worker_process"),
        (TASK_WORKER, sources.get(TASK_WORKER, ""), "pub async fn tick(&self", PINNED_TASK_WORKER_TICK, "pinned_task_worker_tick"),
        (TASK_REGISTRY, sources.get(TASK_REGISTRY, ""), "pub(super) fn start(", PINNED_TASK_REGISTRY_START, "pinned_task_registry_start"),
        (TASK_REGISTRY, sources.get(TASK_REGISTRY, ""), "pub(super) async fn process_existing(", PINNED_TASK_REGISTRY_POLL, "pinned_task_registry_poll"),
        (TASK_REGISTRY, sources.get(TASK_REGISTRY, ""), "impl Drop for Slot", PINNED_TASK_REGISTRY_DROP, "pinned_task_registry_drop"),
        (TASK_REGISTRY, sources.get(TASK_REGISTRY, ""), "fn consume_join(", PINNED_TASK_REGISTRY_JOIN, "pinned_task_registry_join"),
        (TASK_CLI, sources.get(TASK_CLI, ""), "struct Args", PINNED_TASK_CLI_ARGS, "CLI mode arguments"),
        (TASK_CLI, sources.get(TASK_CLI, ""), "enum SelectedMode", PINNED_TASK_CLI_MODE, "CLI actual typed mode storage"),
        (TASK_CLI, sources.get(TASK_CLI, ""), "fn from_args(", PINNED_TASK_CLI_SELECT, "CLI bounded mode selection"),
        (TASK_CLI, sources.get(TASK_CLI, ""), "fn check_startup_source(", PINNED_TASK_CLI_SOURCE, "CLI held original source checks"),
        (TASK_CLI, sources.get(TASK_CLI, ""), "fn enrollment_facts(", PINNED_TASK_CLI_FACTS, "CLI configured synthetic facts"),
        (TASK_CLI, sources.get(TASK_CLI, ""), "async fn main(", PINNED_TASK_CLI_MAIN, "CLI original Worker routing"),
        (TASK_CLI, sources.get(TASK_CLI, ""), "async fn run_worker", PINNED_TASK_CLI_OWNER, "CLI owning teardown"),
        (TASK_CLI, sources.get(TASK_CLI, ""), "async fn context_shutdown_signal(", PINNED_TASK_CLI_SIGNAL, "CLI fixed context operator signals"),
        (TASK_CLI, sources.get(TASK_CLI, ""), "async fn work_loop", PINNED_TASK_CLI_LOOP, "CLI fatal return"),
        (TASK_CLI, sources.get(TASK_CLI, ""), "async fn ordinary_shutdown_signal(", PINNED_TASK_CLI_ORDINARY_SIGNAL, "CLI fixed ordinary operator signals"),
        (TASK_CLI, sources.get(TASK_CLI, ""), "async fn ordinary_work_loop", PINNED_TASK_CLI_ORDINARY_LOOP, "CLI original ordinary tick drain"),
    ):
        start = source.find(marker)
        body = braced(source, start) if start >= 0 else None
        if body is None or hashlib.sha256(body.encode()).hexdigest() != pin:
            breaches.append(f"{path}: reviewed task {label} changed; task qualification remains DUE")
    profile = re.search(r'pub const GUEST_TASK_PROFILE:\s*&str\s*=\s*"([^\"]+)"', task)
    if profile is None or profile.group(1) != "darwin_arm64_serial_task":
        breaches.append(f"{TASK_DATA}: fixed task profile label changed")
    start = task_sdk.find("fn capabilities(&self)")
    capability = braced(task_sdk, start) if start >= 0 else None
    if capability is None or re.sub(r"\s+", "", capability) != "{GuestTaskRun::capabilities()}":
        breaches.append(f"{TASK_SDK}: reviewed task capability delegate changed")
    system_sdk = sources.get(SYSTEM_TASK_SDK, "")
    for path, source, marker, pin, label in (
        (TASK_WORKER, sources.get(TASK_WORKER, ""), SYSTEM_WORKER_MARKER, PINNED_SYSTEM_WORKER_IMPL, "explicit bounded Worker implementation"),
        (SYSTEM_TASK_CONFIG, sources.get(SYSTEM_TASK_CONFIG, ""), "pub(crate) fn into_work_config(", PINNED_SYSTEM_CONTEXT_HANDOFF, "private original bounded settings DATA handoff"),
        (SYSTEM_TASK_WORK, sources.get(SYSTEM_TASK_WORK, ""), "pub fn spawn(", PINNED_SYSTEM_WORK_SPAWN, "original work bounded constructor"),
        (SYSTEM_TASK_WORK, sources.get(SYSTEM_TASK_WORK, ""), "async fn run_admitted(", PINNED_SYSTEM_WORK_ADMISSION, "original Node issuance and binding"),
        (SYSTEM_TASK_WORK, sources.get(SYSTEM_TASK_WORK, ""), "async fn run_bound(", PINNED_SYSTEM_WORK_BOUND, "independent join/private proof/frozen terminal recovery"),
        (SYSTEM_TASK_SDK, system_sdk, "async fn invoke(&self", PINNED_SYSTEM_TASK_INVOKE, "exact invocation/known-source acknowledgement"),
        (SYSTEM_TASK_SDK, system_sdk, "pub fn join(&mut self)", PINNED_SYSTEM_TASK_JOIN, "actual join/full completion delegate"),
        (SYSTEM_TASK_SDK, system_sdk, "pub fn bind(", PINNED_SYSTEM_TASK_BIND, "actual original execution binding"),
        (TASK_SUPERVISOR, sources.get(TASK_SUPERVISOR, ""), "pub fn prepare_guest_system_task_sdk(", PINNED_SYSTEM_TASK_FACTORY, "original prepared Task factory"),
        (TASK_SUPERVISOR, sources.get(TASK_SUPERVISOR, ""), "pub fn prepare_guest_system_context_task_sdk(", PINNED_SYSTEM_CONTEXT_FACTORY, "actual active context factory"),
        (SYSTEM_TASK_COMPLETION, sources.get(SYSTEM_TASK_COMPLETION, ""), "pub(crate) fn completed_original_task(", PINNED_SYSTEM_TASK_COMPLETION, "private complete original joined result"),
    ):
        start = source.find(marker)
        selected = braced(source, start) if start >= 0 else None
        if selected is None or hashlib.sha256(selected.encode()).hexdigest() != pin:
            breaches.append(f"{path}: reviewed system Task {label} changed; qualification remains DUE")
    start = system_sdk.find("fn capabilities(&self)")
    delegate = braced(system_sdk, start) if start >= 0 else None
    if delegate is None or re.sub(r"\s+", "", delegate) != "{GuestTaskRun::capabilities()}":
        breaches.append(f"{SYSTEM_TASK_SDK}: reviewed system Task capability delegate changed")
    system_references = r"\b(?:GuestSystemTaskAdapter|GuestSystemTaskSdkExecution|prepare_guest_system_task_sdk|prepare_guest_system_context_task_sdk)\b"
    for path, source in sources.items():
        if path == TASK_WORKER:
            start = source.find(SYSTEM_WORKER_MARKER)
            body = braced(source, start) if start >= 0 else None
            if body is not None and hashlib.sha256(body.encode()).hexdigest() == PINNED_SYSTEM_WORKER_IMPL:
                end = source.find("{", start) + len(body)
                source = source[:start] + source[end:]
        if path not in SYSTEM_TASK_CALLER_FILES and re.search(system_references, source):
            breaches.append(f"{path}: system Task SDK reached unreviewed production source; Worker/CLI opt-in remains DUE")
    work_references = r"\b(?:GuestSystemTaskWorkExecution|GuestSystemTaskWorkCustody|GuestSystemTaskWorkResult)\b"
    for path, source in sources.items():
        if path not in SYSTEM_WORK_CALLER_FILES and re.search(work_references, source):
            breaches.append(f"{path}: system Task Work reached unreviewed production source; registry/CLI opt-in remains DUE")
    if hashlib.sha256(sources.get(SYSTEM_TASK_REGISTRY, "").encode()).hexdigest() != PINNED_SYSTEM_TASK_REGISTRY:
        breaches.append(f"{SYSTEM_TASK_REGISTRY}: reviewed original system registry/custody changed; scoped review required")
    if hashlib.sha256(sources.get(SYSTEM_CONTEXT_WORK, "").encode()).hexdigest() != PINNED_SYSTEM_CONTEXT_WORK:
        breaches.append(f"{SYSTEM_CONTEXT_WORK}: reviewed original context admission/capture/fence/SDK/finish changed; scoped review required")
    context_work_references = r"\b(?:GuestSystemContextTaskWorkExecution|GuestSystemContextTaskWorkCustody|GuestSystemContextTaskWorkResult)\b"
    for path, source in sources.items():
        if path not in SYSTEM_CONTEXT_CALLER_FILES and re.search(context_work_references, source):
            breaches.append(f"{path}: system context Work reached unreviewed source; context Worker/CLI integration remains DUE")
    system_routes = r"\b(?:new_guest_system_task|new_guest_system_context_task|SystemTaskRuntime)\b"
    for path, source in sources.items():
        if path not in {TASK_WORKER, TASK_REGISTRY, SYSTEM_TASK_REGISTRY} and re.search(system_routes, source):
            breaches.append(f"{path}: system Worker route reached unreviewed source; CLI/context integration remains DUE")
    context_data = sources.get(TASK_CONTEXT_DATA, "")
    context_pinned = hashlib.sha256(context_data.encode()).hexdigest() == PINNED_TASK_CONTEXT_DATA
    if not context_pinned:
        breaches.append(f"{TASK_CONTEXT_DATA}: reviewed context DATA changed or disappeared; scoped review required")
    if hashlib.sha256(sources.get(TASK_CONTEXT_WORK, "").encode()).hexdigest() != PINNED_TASK_CONTEXT_WORK:
        breaches.append(f"{TASK_CONTEXT_WORK}: reviewed fixed original context work changed or disappeared; scoped review required")
    if hashlib.sha256(sources.get(TASK_REGISTRY, "").encode()).hexdigest() != PINNED_TASK_REGISTRY_WHOLE:
        breaches.append(f"{TASK_REGISTRY}: reviewed original legacy/context result custody changed; scoped review required")
    task_references = r"\b(GuestTaskAdapter|prepare_guest_task_sdk|prepare_guest_context_task_sdk|GUEST_TASK_PROFILE|GuestTaskWorkExecution|GuestContextTaskWorkExecution|new_guest_task|new_guest_context_task)\b"
    for path, src in sources.items():
        if path not in GUEST_CALLER_FILES and re.search(r"\b(?:GuestFixtureAdapter|prepare_guest_fixture_sdk|prepare_guest_actions_fixture_sdk|GUEST_FIXTURE_PROFILE)\b", src):
            breaches.append(f"{path}: guest fixture reached another production source; qualify B3 before node opt-in")
        references = set(re.findall(task_references, src))
        data_label_only = (path == TASK_CONTEXT_DATA and context_pinned
                           and references == {"GUEST_TASK_PROFILE"})
        if path not in TASK_CALLER_FILES and references and not data_label_only:
            breaches.append(f"{path}: task adapter reached another production source; qualify before node opt-in")
    # Worker enters the reviewed original registry only; direct SDK/work-scope
    # construction elsewhere in this source would bypass its retained owner.
    if re.search(r"\b(?:prepare_guest_task_sdk|prepare_guest_context_task_sdk|GuestTaskWorkExecution|GuestContextTaskWorkExecution|GUEST_TASK_PROFILE)\b", sources.get(TASK_WORKER, "")):
        breaches.append(f"{TASK_WORKER}: direct task construction bypasses reviewed registry")
    cli = sources.get(TASK_CLI, "")
    if re.search(r"\b(?:prepare_guest_task_sdk|prepare_guest_context_task_sdk|GuestTaskWorkExecution|GuestContextTaskWorkExecution)\b", cli):
        breaches.append(f"{TASK_CLI}: direct task construction bypasses reviewed Worker")
    if re.search(r"\bprocess\s*::\s*exit\s*\(", cli):
        breaches.append(f"{TASK_CLI}: process exit bypasses owning teardown")
    return breaches

def struct_keys(src, name):
    """The wire keys of `pub struct <name>`: each `pub` field's name, or the
    `rename` its serde attribute gives it. A `flatten`ed field carries keys this
    cannot see, so it is reported as the key `<flatten>`, which no pin admits."""
    i = src.find(f"pub struct {name} ")
    if i < 0:
        i = src.find(f"pub struct {name}{{")
    if i < 0:
        return None
    body = braced(src, i)
    if body is None:
        return None
    keys, pending = set(), None
    for line in body.splitlines():
        line = line.strip()
        if line.startswith("#[serde(") and "flatten" in line:
            pending = "<flatten>"
        elif line.startswith("#[serde(") and "rename" in line:
            m = re.search(r'rename\s*=\s*"([^"]+)"', line)
            pending = m.group(1) if m else pending
        m = re.match(r"pub\s+([a-z_][a-z0-9_]*)\s*:", line)
        if m:
            keys.add(pending or m.group(1))
            pending = None
    return keys


def payload_keys(src, work_src=""):
    """The JSON keys `work_payload` writes: the json! block plus any
    payload["..."] assignment inside the function.

    ⛔ The body is delimited by BRACE MATCHING from the function's opening
    brace, not by scanning for the next item. The first draft of this gate used
    `src.find("\\npub ", i)` as the terminator; the next item is
    `pub(crate) async fn`, which does not match, so the slice ran to the end of a
    5,000-line file and the gate reported 26 phantom "new fields" from unrelated
    functions. A terminator that depends on how the NEXT declaration happens to be
    spelled is not a delimiter.

    When the function builds a `WorkItem` (`PHASE-8.6.5.2`), that struct's keys
    are what it dispatches, so they are read from `work_src`."""
    i = src.find("pub fn work_payload")
    if i < 0:
        return None
    open_i = src.find("{", i)
    if open_i < 0:
        return None
    depth, j = 0, open_i
    while j < len(src):
        if src[j] == "{":
            depth += 1
        elif src[j] == "}":
            depth -= 1
            if depth == 0:
                break
        j += 1
    body = src[open_i:j + 1]
    keys = set(re.findall(r'"([a-z_]+)"\s*:', body))
    keys |= set(re.findall(r'payload\[\s*"([a-z_]+)"\s*\]', body))
    if "WorkItem" in body:
        fields = struct_keys(work_src, "WorkItem")
        if fields is None:
            return None
        keys |= fields
    return keys


def tool_declarations(sources):
    """{path: [each `tool_support: <value>` it declares]}."""
    return {p: re.findall(r"tool_support:\s*(true|false)", src)
            for p, src in sources.items()}


def audit(claude_args, codex_args, keys, impls, decls=None):
    """Pure: every input is passed in, so the self-test drives the same
    function the real run does."""
    b = []
    DUE = ("— ACTION-BOUNDARY premise changed; B3 action qualification remains "
           "DUE under PEER-COLLAB.4.3.2.3 before node opt-in")

    if claude_args is None:
        b.append(f"{CLAUDE}: no EXEC_ARGS const array found {DUE}")
    else:
        if "--restricted" not in claude_args:
            b.append(f"{CLAUDE}: EXEC_ARGS no longer passes --restricted {DUE}")
        if "--tools" not in claude_args:
            b.append(f"{CLAUDE}: EXEC_ARGS no longer passes --tools {DUE}")
        else:
            k = claude_args.index("--tools")
            if k + 1 >= len(claude_args) or claude_args[k + 1] != "":
                got = claude_args[k + 1] if k + 1 < len(claude_args) else "<nothing>"
                b.append(f"{CLAUDE}: --tools is followed by {got!r}, not the "
                         f"empty tool set {DUE}")

    if codex_args is None:
        b.append(f"{CODEX}: no EXEC_ARGS const array found {DUE}")
    elif "--sandbox" not in codex_args:
        b.append(f"{CODEX}: EXEC_ARGS no longer passes --sandbox {DUE}")
    else:
        k = codex_args.index("--sandbox")
        got = codex_args[k + 1] if k + 1 < len(codex_args) else "<nothing>"
        if got != "read-only":
            b.append(f"{CODEX}: --sandbox is {got!r}, not read-only {DUE}")

    # `SIGNOFF-REPAIR.10.1.1`: the prompt follows `--`, for BOTH adapters, and
    # `--` appears EXACTLY ONCE. ⛔ "Ends with `--`" alone was measured too weak
    # by a hand mutant: a SECOND `--` inserted after `exec` keeps the prompt
    # safe but turns `--sandbox read-only` into positional text, so the sandbox
    # flag stops applying while every presence check above still passes.
    for path, args in ((CLAUDE, claude_args), (CODEX, codex_args)):
        if args is None:
            continue
        if not args or args[-1] != "--":
            b.append(f"{path}: EXEC_ARGS does not end with `--`, so a prompt "
                     f"beginning with `-` reaches the CLI's option parser {DUE}")
        if args.count("--") > 1:
            b.append(f"{path}: EXEC_ARGS carries `--` more than once, so every "
                     f"flag after the first is positional text, not a flag {DUE}")

    if keys is None:
        b.append(f"{THREADS}: work_payload not found {DUE}")
    else:
        new = sorted(keys - PINNED_PAYLOAD_KEYS)
        if new:
            b.append(f"{THREADS}: work_payload dispatches new field(s) "
                     f"{', '.join(new)} {DUE}. If the field carries acquired "
                     f"bytes, evidence or a derivation, model output can now "
                     f"reach a run. If it does not, widen PINNED_PAYLOAD_KEYS "
                     f"in this gate and say why in the leaf")
        gone = sorted(PINNED_PAYLOAD_KEYS - keys - {"target_event_id"})
        if gone:
            b.append(f"{THREADS}: work_payload no longer carries "
                     f"{', '.join(gone)} — this gate's pin is stale and is "
                     f"describing a function that changed under it")

    for path, values in sorted((decls or {}).items()):
        if not values:
            b.append(f"{path}: declares no tool_support at all — this gate can no "
                     f"longer see the declaration it depends on {DUE}")
        for v in values:
            if v != "false":
                b.append(f"{path}: declares tool_support: {v} {DUE}. ⛔ Nothing "
                         f"refuses this at runtime — verify_ladder has no production "
                         f"caller and the dev ceiling permits it (SIGNOFF-REPAIR.13.1.1)")

    if impls != PINNED_ADAPTER_IMPLS:
        b.append(f"owned production src: {impls} declarations implement Adapter, pinned at "
                 f"{PINNED_ADAPTER_IMPLS}. A new adapter is how this gate is "
                 f"bypassed — confirm its sandbox/tool posture, then re-pin {DUE}")
    return b


if SELF_TEST:
    OK_CLAUDE = ["-p", "--output-format", "stream-json", "--restricted",
                 "--tools", "", "--verbose", "--"]
    OK_CODEX = ["exec", "--json", "--skip-git-repo-check", "--ephemeral",
                "--sandbox", "read-only", "--"]
    OK_KEYS = set(PINNED_PAYLOAD_KEYS)

    OK_DECLS = {"crates/x.rs": ["false"], "crates/y.rs": ["false", "false"]}

    cases = [
        ("today's boundary", OK_CLAUDE, OK_CODEX, OK_KEYS, PINNED_ADAPTER_IMPLS, False),
        ("an adapter declares tool support",
         OK_CLAUDE, OK_CODEX, OK_KEYS, PINNED_ADAPTER_IMPLS, True,
         {"crates/x.rs": ["false"], "crates/y.rs": ["true"]}),
        ("a file stops declaring tool_support at all",
         OK_CLAUDE, OK_CODEX, OK_KEYS, PINNED_ADAPTER_IMPLS, True, {"crates/x.rs": []}),
        ("claude drops --restricted",
         [a for a in OK_CLAUDE if a != "--restricted"], OK_CODEX, OK_KEYS, PINNED_ADAPTER_IMPLS, True),
        ("claude's --tools gains a tool",
         ["-p", "--restricted", "--tools", "Bash", "--"], OK_CODEX, OK_KEYS, PINNED_ADAPTER_IMPLS, True),
        ("claude drops --tools entirely",
         ["-p", "--restricted", "--"], OK_CODEX, OK_KEYS, PINNED_ADAPTER_IMPLS, True),
        ("--tools is last, with nothing after it",
         ["-p", "--restricted", "--tools"], OK_CODEX, OK_KEYS, PINNED_ADAPTER_IMPLS, True),
        ("codex sandbox widened to workspace-write",
         OK_CLAUDE, ["exec", "--sandbox", "workspace-write"], OK_KEYS, PINNED_ADAPTER_IMPLS, True),
        ("codex drops --sandbox", OK_CLAUDE, ["exec", "--json"], OK_KEYS, PINNED_ADAPTER_IMPLS, True),
        ("codex drops the `--` before the prompt",
         OK_CLAUDE, OK_CODEX[:-1], OK_KEYS, PINNED_ADAPTER_IMPLS, True),
        ("claude drops the `--` before the prompt",
         OK_CLAUDE[:-1], OK_CODEX, OK_KEYS, PINNED_ADAPTER_IMPLS, True),
        ("codex puts a flag after `--`",
         OK_CLAUDE, OK_CODEX + ["--json"], OK_KEYS, PINNED_ADAPTER_IMPLS, True),
        ("codex gains a second `--` before its flags",
         OK_CLAUDE, ["exec", "--"] + OK_CODEX[1:], OK_KEYS, PINNED_ADAPTER_IMPLS, True),
        ("claude gains a second `--` before its flags",
         ["-p", "--"] + OK_CLAUDE[1:], OK_CODEX, OK_KEYS, PINNED_ADAPTER_IMPLS, True),
        ("EXEC_ARGS const removed", None, OK_CODEX, OK_KEYS, PINNED_ADAPTER_IMPLS, True),
        ("work_payload gains an evidence field",
         OK_CLAUDE, OK_CODEX, OK_KEYS | {"acquired_evidence"}, PINNED_ADAPTER_IMPLS, True),
        ("work_payload loses a pinned field",
         OK_CLAUDE, OK_CODEX, OK_KEYS - {"reservation"}, PINNED_ADAPTER_IMPLS, True),
        # target_event_id is conditional, so its absence must NOT fire
        ("optional target_event_id absent",
         OK_CLAUDE, OK_CODEX, OK_KEYS - {"target_event_id"}, PINNED_ADAPTER_IMPLS, False),
        ("a new unregistered Adapter implementer appears",
         OK_CLAUDE, OK_CODEX, OK_KEYS, PINNED_ADAPTER_IMPLS + 1, True),
        ("work_payload not found", OK_CLAUDE, OK_CODEX, None, PINNED_ADAPTER_IMPLS, True),
    ]
    fails = 0
    for case in cases:
        label, ca, co, k, n, want = case[:6]
        decls = case[6] if len(case) > 6 else OK_DECLS
        got = bool(audit(ca, co, k, n, decls))
        if got != want:
            print(f"SELF-TEST: {label!r} -> breach={got}, expected {want}",
                  file=sys.stderr)
            fails += 1

    # The parsers must survive the real files, not just literal lists.
    for path, fn, label in ((CLAUDE, exec_args, "claude EXEC_ARGS"),
                            (CODEX, exec_args, "codex EXEC_ARGS")):
        p = pathlib.Path(path)
        if not p.is_file():
            print(f"SELF-TEST: {path} absent", file=sys.stderr); fails += 1; continue
        if not fn(p.read_text()):
            print(f"SELF-TEST: {label} parsed empty from the real file",
                  file=sys.stderr)
            fails += 1
    # ⛔ The real-file probe asserts the EXACT key set, not merely a non-empty
    # one. "Parsed something" is what let the brace-matching bug above ship: the
    # broken parser returned 30-odd keys and passed a non-empty check happily.
    tp = pathlib.Path(THREADS)
    if tp.is_file():
        got = payload_keys(tp.read_text(), pathlib.Path(WORK).read_text())
        if got is None:
            print("SELF-TEST: work_payload not found in the real file",
                  file=sys.stderr)
            fails += 1
        elif got != PINNED_PAYLOAD_KEYS:
            extra = sorted(got - PINNED_PAYLOAD_KEYS)
            missing = sorted(PINNED_PAYLOAD_KEYS - got)
            print(f"SELF-TEST: work_payload parsed {len(got)} keys from the real "
                  f"file, expected {len(PINNED_PAYLOAD_KEYS)}; extra={extra} "
                  f"missing={missing}. If the function genuinely changed, this is "
                  f"the real run's job to report — but a parse that drifts is "
                  f"this probe's.", file=sys.stderr)
            fails += 1

    # `PHASE-8.6.5.2`: the dispatch is a struct now. Its keys are its fields,
    # under a rename; a flattened field is a key no pin admits; and a field
    # planted in the REAL `WorkItem` is seen, so the struct parse can say no.
    fixture = ('pub struct WorkItem {\n    pub kind: WorkKind,\n'
               '    #[serde(rename = "evidence")]\n    pub bytes: Vec<u8>,\n'
               '    #[serde(flatten)]\n    pub more: Value,\n}\n')
    got = struct_keys(fixture, "WorkItem")
    if got != {"kind", "evidence", "<flatten>"}:
        print(f"SELF-TEST: struct keys: {got}", file=sys.stderr); fails += 1
    wp = pathlib.Path(WORK)
    if tp.is_file() and wp.is_file():
        work = wp.read_text()
        planted = work.replace("pub struct WorkItem {", "pub struct WorkItem {\n    pub evidence: Vec<u8>,", 1)
        got = payload_keys(tp.read_text(), planted) or set()
        if planted == work or "evidence" not in got:
            print("SELF-TEST: a field planted in the real WorkItem was not seen",
                  file=sys.stderr)
            fails += 1

    # Drive the actual census and scope evaluators, including both omissions
    # in the old git-grep matching-file count.
    actual = production_sources()
    if census_breaches(actual) or guest_scope_breaches(actual):
        print("SELF-TEST: current production census/scope fails", file=sys.stderr)
        fails += 1
    census_cases = []
    changed = dict(actual)
    changed[CODEX] += "\nimpl Adapter for SameFileExtra {}\n"
    census_cases.append(("same-file additional declaration", changed))
    changed = dict(actual)
    changed["crates/future/src/new.rs"] = "impl reasonbraid_adapter::Adapter for OutsideAdapter {}"
    census_cases.append(("outside old adapter crate", changed))
    changed = dict(actual)
    changed.pop(SYSTEM_TASK_SDK)
    census_cases.append(("system implementation disappears", changed))
    changed = dict(actual)
    changed.pop(GUEST_SDK)
    census_cases.append(("node implementation disappears", changed))
    changed = dict(actual)
    changed[CODEX] += "\nuse reasonbraid_adapter::Adapter as Hidden;"
    census_cases.append(("unsupported alias", changed))
    changed = dict(actual)
    changed[CODEX] += "\n#[derive(Adapter)] struct Hidden;"
    census_cases.append(("unsupported derive", changed))
    for label, changed in census_cases:
        if not census_breaches(changed):
            print(f"SELF-TEST: census missed {label}", file=sys.stderr); fails += 1
    sample = {"crates/extra/src/lib.rs": "impl<T> Adapter for Generic<T> {}\nimpl reasonbraid_adapter::Adapter for Qualified {}\nimpl reasonbraid_adapter :: Adapter\n for Spaced {}"}
    if [name for _, name in adapter_implementers(sample)] != ["Generic", "Qualified", "Spaced"]:
        print("SELF-TEST: generic/qualified declarations missed", file=sys.stderr); fails += 1
    scope_cases = []
    changed = dict(actual)
    changed[GUEST_DATA] = changed[GUEST_DATA].replace("payload.len() != 3", "payload.len() < 3", 1)
    scope_cases.append(("request widens", changed))
    changed = dict(actual)
    changed[GUEST_DATA] = changed[GUEST_DATA].replace('"darwin_arm64_serial_fixture"', '"other-profile"', 1)
    scope_cases.append(("profile changes", changed))
    changed = dict(actual)
    changed[GUEST_SDK] = changed[GUEST_SDK].replace("GuestFixtureRun::capabilities()", "other_capabilities()", 1)
    scope_cases.append(("capability delegate changes", changed))
    changed = dict(actual)
    changed[GUEST_DATA] = changed[GUEST_DATA].replace("tool_support: false", "tool_support: true", 1)
    scope_cases.append(("capability source changes", changed))
    changed = dict(actual)
    changed[GUEST_SDK] = changed[GUEST_SDK].replace("operation_id != self.operation", "false", 1)
    scope_cases.append(("invocation binding widens", changed))
    changed = dict(actual)
    changed["crates/reasonbraid-node/src/worker.rs"] += "\n// prepare_guest_fixture_sdk selected here\n"
    scope_cases.append(("ordinary node selection appears", changed))
    changed = dict(actual)
    changed["crates/reasonbraid-node/src/worker.rs"] += "\n// prepare_guest_actions_fixture_sdk selected here\n"
    scope_cases.append(("ordinary action factory selection appears", changed))
    for label, path, old, new in (
        ("system context cut widened", SYSTEM_CONTEXT_WORK, "value > config.lifetime()", "false"),
        ("system context issuer replaced", SYSTEM_CONTEXT_WORK, ".prepare_host_work(", ".prepare_host_turn("),
        ("system context original deadline replaced", SYSTEM_CONTEXT_WORK, "input.deadline", "chrono::Utc::now()"),
        ("system context actual preparation lost", SYSTEM_CONTEXT_WORK, "prepared.prepare_context_task()", "copied_context_data()"),
        ("system context capture lost", SYSTEM_CONTEXT_WORK, "context.capture_context().await", "other_context.capture_context().await"),
        ("system context original start lost", SYSTEM_CONTEXT_WORK, "attached.begin().await", "other_attachment.begin().await"),
        ("system context actual binder lost", SYSTEM_CONTEXT_WORK, "prepare_guest_system_context_task_sdk(", "prepare_guest_system_task_sdk("),
        ("system context original config handoff lost", SYSTEM_CONTEXT_WORK, "self.config.into_work_config()", "other_config()"),
        ("system context config DATA replaced", SYSTEM_TASK_CONFIG, "self.0\n", "other_settings\n"),
        ("system registry loses registration", SYSTEM_TASK_REGISTRY, "slots.insert(operation.into(), slot.clone());", "slots.clear();"),
        ("system registry replaces actual work", SYSTEM_TASK_REGISTRY, "let execution = GuestSystemTaskWorkExecution::spawn(", "let execution = copied_owner("),
        ("system registry replaces actual context Work", SYSTEM_TASK_REGISTRY, "let execution = GuestSystemContextTaskWorkExecution::spawn(", "let execution = copied_context_owner("),
        ("system registry erases actual context result", SYSTEM_TASK_REGISTRY, "OriginalResult::Context(Box::new(result))", "OriginalResult::Task(Box::new(result))"),
        ("system registry selects Task settings for context", SYSTEM_TASK_REGISTRY, "config: SystemConfig::Context(config),", "config: SystemConfig::Task(config),"),
        ("system Worker renews context deadline", TASK_WORKER, "ChronoDuration::from_std(task.lifetime())", "ChronoDuration::seconds(3600)"),
        ("system registry skips local settlement", SYSTEM_TASK_REGISTRY, "finisher.locally_settled()", "true"),
        ("system registry skips actual joined custody", SYSTEM_TASK_REGISTRY, "*state = State::Joined(joined);", "drop(joined);"),
        ("system registry Drop loses actual join", SYSTEM_TASK_REGISTRY, "let result = consume_join(handle);", "return;"),
        ("system registry pending join panics", SYSTEM_TASK_REGISTRY, "thread::park()", "panic!(\"join skipped\")"),
        ("system registry replaces original event", SYSTEM_TASK_REGISTRY, "&receipt.event().event_id", "&new_event_id"),
        ("system registry loses exact slot", SYSTEM_TASK_REGISTRY, "Arc::ptr_eq(held, &slot)", "true"),
        ("system work cut widened", SYSTEM_TASK_WORK, "remaining > config.lifetime()", "false"),
        ("system work issuer replaced", SYSTEM_TASK_WORK, ".prepare_host_work(", ".prepare_host_turn("),
        ("system work original deadline replaced", SYSTEM_TASK_WORK, "input.run.deadline()", "chrono::Utc::now()"),
        ("system work actual join skipped", SYSTEM_TASK_WORK, "spawn_blocking(move || execution.into_result())", "spawn_blocking(move || execution.joined_result())"),
        ("system work private finish skipped", SYSTEM_TASK_WORK, "result.prepare_finish()", "result.into_parts()"),
        ("system work terminal write bypassed", SYSTEM_TASK_WORK, "finisher.finish().await", "other_finisher.finish().await"),
        ("system work frozen retry bypassed", SYSTEM_TASK_WORK, "input.retry.try_recv().is_ok()", "true"),
        ("system capability delegate changes", SYSTEM_TASK_SDK, "GuestTaskRun::capabilities()", "other_capabilities()"),
        ("system operation widens", SYSTEM_TASK_SDK, "operation_id != self.operation", "false"),
        ("system request binding widens", SYSTEM_TASK_SDK, "Some(&self.run)", "None"),
        ("system context comparison lost", SYSTEM_TASK_SDK, "self.run.matches_context_request_data(request)", "true"),
        ("system ack moves to Ready", SYSTEM_TASK_SDK, "GuestSystemTaskSerialObservation::SourceReady { count: 1 }", "GuestSystemTaskSerialObservation::Ready"),
        ("system actual join lost", SYSTEM_TASK_SDK, "let result = self.execution.join();", "let result = self.execution.joined_result().unwrap();"),
        ("system completion bypassed", SYSTEM_TASK_SDK, ".is_ok_and(GuestSystemTaskSerialResult::completed_original_task)", ".is_ok_and(|_| true)"),
        ("system error-free result bypassed", SYSTEM_TASK_COMPLETION, "self.errors.is_empty()", "true"),
        ("system cleanup flags bypassed", SYSTEM_TASK_COMPLETION, "observed.direct_child_reaped()", "true"),
        ("system attachment replaced", TASK_SUPERVISOR, "GuestSystemTaskAdapter::bind(attachment, guest, policy)", "GuestSystemTaskAdapter::bind(other_attachment, guest, policy)"),
        ("task request widens", TASK_DATA, "root.len() != 4", "root.len() < 4"),
        ("task profile changes", TASK_DATA, '"darwin_arm64_serial_task"', '"other-task-profile"'),
        ("task capability source changes", TASK_DATA, "tool_support: false", "tool_support: true"),
        ("task capability delegate changes", TASK_SDK, "GuestTaskRun::capabilities()", "other_capabilities()"),
        ("task operation binding widens", TASK_SDK, "operation_id != self.operation", "false"),
        ("task request binding widens", TASK_SDK, "Some(&self.run)", "None"),
        ("context data binding bypassed", TASK_SDK, "self.run.matches_context_request_data(request)", "true"),
        ("context DATA selector widens", TASK_DATA, 'self.payload["version"] == 2', "true"),
        ("context deadline widens", TASK_DATA, "request.deadline == Some(self.deadline)", "true"),
        ("context budget hint accepted", TASK_DATA, "request.budget_hint.is_none()", "true"),
        ("context input comparison lost", TASK_DATA, "request.payload == self.payload", "true"),
        ("context DATA version lost", TASK_DATA, "self.is_context_data()\n            && request.deadline", "true\n            && request.deadline"),
        ("context attachment loses origin", TASK_START, "let ActiveGuestTask { turn, origin } = TaskOrigin::from_context(task);", "let ActiveGuestTask { turn, origin } = other_owner();"),
        ("context attachment renews clock", TASK_START, "let started = turn.started;", "let started = Instant::now();"),
        ("context factory loses actual owner", TASK_SUPERVISOR, "crate::GuestTaskAttachment::from_context(active)", "copied_context_data"),
        ("task acknowledgement moves to Ready", TASK_SDK, "GuestTaskSerialObservation::SourceReady { count: 1 }", "GuestTaskSerialObservation::Ready"),
        ("owning work replaces atomic issuer", TASK_WORK, ".prepare_host_work(", ".prepare_host_turn("),
        ("owning work replaces original cut", TASK_WORK, "input.run.deadline()", "chrono::Utc::now()"),
        ("owning work loses actual join", TASK_WORK, "spawn_blocking(move || execution.into_result())", "spawn_blocking(move || execution.joined_result())"),
        ("owning work bypasses private host proof", TASK_WORK, "result.prepare_finish()", "result.into_parts()"),
        ("context owner admission replaced", TASK_CONTEXT_WORK, ".prepare_host_work(", ".prepare_host_turn("),
        ("context owner cut renewed", TASK_CONTEXT_WORK, "input.deadline,", "chrono::Utc::now(),"),
        ("context capture bypassed", TASK_CONTEXT_WORK, "context.capture_context().await", "other_context().await"),
        ("context original start bypassed", TASK_CONTEXT_WORK, "attached.begin().await", "other_attachment.begin().await"),
        ("context SDK actual owner replaced", TASK_CONTEXT_WORK, "prepare_guest_context_task_sdk(active,", "prepare_guest_context_task_sdk(copied_data,"),
        ("context shared join bypassed", TASK_CONTEXT_WORK, "run_bound(&bound, stop, adapter, execution).await", "other_result().await"),
        ("context actual join bypassed", TASK_CONTEXT_WORK, "execution.into_result()", "execution.joined_result()"),
        ("context Worker admits unbounded local", TASK_WORKER, "!local.has_finite_ceiling()", "false"),
        ("context Worker replaces original cut", TASK_WORKER, "ChronoDuration::from_std(task.config().lifetime())", "ChronoDuration::seconds(3600)"),
        ("task registry loses registration", TASK_REGISTRY, "slots.insert(operation.into(), slot.clone());", "slots.clear();"),
        ("task registry ignores local settlement", TASK_REGISTRY, "finisher.locally_settled()", "true"),
        ("task registry Drop skips join", TASK_REGISTRY, "let result = consume_join(handle);", "return;"),
        ("task registry pending join panics", TASK_REGISTRY, "thread::park()", "panic!(\"join skipped\")"),
        ("legacy configuration accepts context", TASK_CONFIG, "Self::parse_version(bytes, 1)", "Self::parse_version(bytes, 2)"),
        ("context configuration accepts legacy", TASK_CONTEXT_CONFIG, "GuestTaskWorkerConfig::parse_version(bytes, 2)", "GuestTaskWorkerConfig::parse_version(bytes, 1)"),
        ("configuration bounds widen", TASK_CONFIG, "wire.version != version", "false"),
        ("context constructor loses typed route", TASK_WORKER, "task::TaskRuntime::new_context(config)", "task::TaskRuntime::new(config)"),
        ("context private mode loses selection", TASK_REGISTRY, "context: true", "context: false"),
        ("context registry replaces actual owner", TASK_REGISTRY, "let execution = GuestContextTaskWorkExecution::spawn(", "let execution = copied_data_scope("),
        ("context result loses actual custody", TASK_REGISTRY, "GuestContextTaskWorkCustody::Work(custody) => Some(custody)", "_ => Some(copied_custody)"),
        ("task CLI loses enrollment requirement", TASK_CLI, 'requires_all = ["enroll_token", "enroll_nonce"]', 'requires_all = []'),
        ("context CLI permits unbounded local", TASK_CLI, '.any(Option::is_none)', '.any(|_| false)'),
        ("task CLI claims live provider", TASK_CLI, 'Some("synthetic-loopback".into())', 'Some("openai".into())'),
        ("task CLI changes Worker route", TASK_CLI, 'Worker::<GuestTaskAdapter>::new_guest_task(', 'Worker::new('),
        ("task CLI skips owning Drop", TASK_CLI, 'drop(worker);', 'std::mem::forget(worker);'),
        ("task CLI fatal exit", TASK_CLI, 'return Err(format!("rb-node: fatal worker error: {e}").into());', 'std::process::exit(1);'),
        ("context CLI takes snapshot instead of held source", TASK_CLI, 'GuestContextTaskWorkerConfig::hold_file(path)', 'GuestContextTaskWorkerConfig::load_file(path)'),
        ("context CLI changes required signed version", TASK_CLI, '"requires_channel_version":9', '"requires_channel_version":8'),
        ("context CLI claims inspection proof", TASK_CLI, '"requires_thread_inspect":true', '"inspection_verified":true'),
        ("context CLI skips pre-reconcile recovery source check", TASK_CLI, 'if args.guest_context_task_config.is_some()', 'if false'),
        ("context CLI changes actual Worker", TASK_CLI, 'Worker::<GuestTaskAdapter>::new_guest_context_task(', 'Worker::<GuestTaskAdapter>::new_guest_task('),
        ("context CLI disables graceful original shutdown", TASK_CLI, 'run_worker(node, worker, heartbeat, poll, true)', 'run_worker(node, worker, heartbeat, poll, false)'),
        ("context CLI loses signal registration priority", TASK_CLI, 'biased;', ''),
        ("context CLI loses original heartbeat join", TASK_CLI, 'let _ = heartbeat_job.await;', 'drop(heartbeat_job);'),
        ("context CLI loses termination handling", TASK_CLI, 'signal(SignalKind::terminate())?', 'signal(SignalKind::interrupt())?'),
        ("ordinary CLI skips actual tick drain", TASK_CLI, 'match work.await {', 'match Ok(()) {'),
        ("ordinary CLI ignores stop request", TASK_CLI, 'stop.send_replace(true);', 'stop.send_replace(false);'),
        ("ordinary CLI masks fatal drain cause", TASK_CLI, 'Err(error) => Err(error),', 'Err(error) => Ok(()),'),
    ):
        changed = dict(actual)
        changed[path] = changed[path].replace(old, new, 1)
        if changed[path] == actual[path]:
            print(f"SELF-TEST: mutation absent: {label}", file=sys.stderr); fails += 1
        scope_cases.append((label, changed))
    # Both fixed constructors keep their own finite-local check. The context
    # constructor precedes legacy now; a first-match mutation alone loses the
    # original legacy refusal control. Likewise exercise the new registration.
    for label, path, marker, old, new in (
        ("legacy Worker admits unbounded local", TASK_WORKER, "pub fn new_guest_task(", "!local.has_finite_ceiling()", "false"),
        ("legacy Worker replaces original cut", TASK_WORKER, "let work: reasonbraid_core::WorkItem =", "ChronoDuration::from_std(task.config().lifetime())", "ChronoDuration::seconds(3600)"),
        ("context registry loses registration", TASK_REGISTRY, "pub(super) fn start_context(", "slots.insert(operation.into(), slot.clone());", "slots.clear();"),
        ("legacy CLI permits unbounded local", TASK_CLI, ".guest_task_config\n", '.any(Option::is_none)', '.any(|_| false)'),
        ("ordinary CLI loses stop check", TASK_CLI, "async fn ordinary_work_loop", 'if *stopping.borrow()', 'if false'),
        ("ordinary CLI loses termination handling", TASK_CLI, "async fn ordinary_shutdown_signal(", 'signal(SignalKind::terminate())?', 'signal(SignalKind::interrupt())?'),
        ("ordinary CLI loses signal priority", TASK_CLI, "let (stop, mut stopping)", 'biased;', ''),
        ("ordinary CLI loses tick fatal cause", TASK_CLI, "async fn ordinary_work_loop", 'return Err(format!("rb-node: fatal worker error: {error}").into());', 'return Ok(());'),
    ):
        changed = dict(actual)
        start = actual[path].find(marker)
        if start < 0 or old not in actual[path][start:]:
            print(f"SELF-TEST: scoped mutation absent: {label}", file=sys.stderr); fails += 1
        else:
            changed[path] = actual[path][:start] + actual[path][start:].replace(old, new, 1)
        scope_cases.append((label, changed))
    changed = dict(actual)
    changed["crates/reasonbraid-node/src/worker.rs"] += "\n// prepare_guest_task_sdk selected here\n"
    scope_cases.append(("ordinary task selection appears", changed))
    changed = dict(actual)
    changed[TASK_CLI] += "\n// prepare_guest_task_sdk selected here\n"
    scope_cases.append(("CLI direct task factory appears", changed))
    changed = dict(actual)
    changed[TASK_WORKER] += "\n// prepare_guest_context_task_sdk selected here\n"
    scope_cases.append(("ordinary context SDK factory appears", changed))
    changed = dict(actual)
    changed[TASK_CLI] += "\n// prepare_guest_context_task_sdk selected here\n"
    scope_cases.append(("CLI direct context SDK factory appears", changed))
    changed = dict(actual)
    changed["crates/reasonbraid-node/src/unreviewed_context.rs"] = "// prepare_guest_context_task_sdk\n"
    scope_cases.append(("unreviewed context SDK factory reach", changed))
    for path, label in ((TASK_WORKER, "ordinary context Work construction"),
                        (TASK_CLI, "CLI direct context Work construction"),
                        ("crates/future/src/context_work.rs", "unreviewed context Work reach")):
        changed = dict(actual)
        changed[path] = changed.get(path, "") + "\n// GuestContextTaskWorkExecution::spawn\n"
        scope_cases.append((label, changed))
    changed = dict(actual)
    changed["crates/future/src/lib.rs"] = "// Worker::new_guest_task selected here"
    scope_cases.append(("task constructor reaches unreviewed source", changed))
    source = actual[TASK_WORKER]
    constructor = braced(source, source.index("pub fn new_guest_system_context_task("))
    for label, old, new in (
            ("system context Worker admits unbounded local", "!local.has_finite_ceiling()", "false"),
            ("system context Worker replaces original configuration", "SystemTaskRuntime::new_context(", "SystemTaskRuntime::new(")):
        assert old in constructor, label
        changed = dict(actual)
        changed[TASK_WORKER] = source.replace(constructor, constructor.replace(old, new, 1), 1)
        scope_cases.append((label, changed))
    for path in (TASK_CLI, "crates/future/src/system_context_worker.rs"):
        changed = dict(actual)
        changed[path] = changed.get(path, "") + "\n// new_guest_system_context_task reached here\n"
        scope_cases.append(("unreviewed system context constructor " + path, changed))
    changed = dict(actual)
    changed["crates/future/src/context_worker.rs"] = "// Worker::new_guest_context_task selected here"
    scope_cases.append(("context Worker constructor reaches unreviewed source", changed))
    for path in (TASK_WORKER, TASK_CLI, "crates/future/src/system_task.rs"):
        for reference in ("GuestSystemTaskAdapter", "prepare_guest_system_task_sdk", "prepare_guest_system_context_task_sdk"):
            changed = dict(actual)
            changed[path] = changed.get(path, "") + "\n// " + reference + " reached here\n"
            scope_cases.append(("unreviewed system SDK reach " + path + " " + reference, changed))
    for path in (TASK_WORKER, TASK_CLI, "crates/future/src/system_work.rs"):
        changed = dict(actual)
        changed[path] = changed.get(path, "") + "\n// GuestSystemTaskWorkExecution reached here\n"
        scope_cases.append(("unreviewed system Work reach " + path, changed))
    for path in (TASK_CLI, TASK_CONTEXT_DATA, "crates/future/src/system_worker.rs"):
        changed = dict(actual)
        changed[path] = changed.get(path, "") + "\n// new_guest_system_task reached here\n"
        scope_cases.append(("unreviewed system Worker route " + path, changed))
    for path in (TASK_WORKER, TASK_CLI, TASK_CONTEXT_DATA, "crates/future/src/system_context_work.rs"):
        changed = dict(actual)
        changed[path] = changed.get(path, "") + "\n// GuestSystemContextTaskWorkExecution reached here\n"
        scope_cases.append(("unreviewed system context Work reach " + path, changed))
    changed = dict(actual)
    marker = "pub fn prepare_guest_system_context_task_sdk("
    start = actual[TASK_SUPERVISOR].find(marker)
    if start < 0 or "GuestTaskAttachment::from_context(active)" not in actual[TASK_SUPERVISOR][start:]:
        print("SELF-TEST: system context original-owner mutation absent", file=sys.stderr); fails += 1
    else:
        changed[TASK_SUPERVISOR] = actual[TASK_SUPERVISOR][:start] + actual[TASK_SUPERVISOR][start:].replace("GuestTaskAttachment::from_context(active)", "copied_context_data", 1)
    scope_cases.append(("system context original owner lost", changed))
    changed = dict(actual)
    changed[TASK_CONTEXT_DATA] += "\n// changed context data\n"
    scope_cases.append(("context data bytes change", changed))
    changed = dict(actual)
    changed.pop(TASK_CONTEXT_DATA)
    scope_cases.append(("context data disappears", changed))
    changed = dict(actual)
    changed["crates/reasonbraid-node/src/guest_task/context_copy.rs"] = actual[TASK_CONTEXT_DATA]
    scope_cases.append(("context label reaches another source", changed))
    for label, changed in scope_cases:
        if not guest_scope_breaches(changed):
            print(f"SELF-TEST: scope missed {label}", file=sys.stderr); fails += 1
    # Exercise the reference restriction independently of the source hash:
    # even a matched hash must never permit execution from this DATA path.
    original_context_pin = PINNED_TASK_CONTEXT_DATA
    execution_checks = 0
    try:
        for reference in ("GuestTaskAdapter", "prepare_guest_task_sdk", "prepare_guest_context_task_sdk",
                          "GuestTaskWorkExecution", "GuestContextTaskWorkExecution", "new_guest_task", "new_guest_context_task",
                          "GuestSystemTaskAdapter", "prepare_guest_system_task_sdk", "prepare_guest_system_context_task_sdk",
                          "GuestSystemTaskWorkExecution", "new_guest_system_task", "GuestSystemContextTaskWorkExecution",
                          "new_guest_system_context_task"):
            changed = dict(actual)
            changed[TASK_CONTEXT_DATA] += "\n// " + reference + " reached here\n"
            PINNED_TASK_CONTEXT_DATA = hashlib.sha256(changed[TASK_CONTEXT_DATA].encode()).hexdigest()
            if not guest_scope_breaches(changed):
                print(f"SELF-TEST: context DATA permits {reference} under matched hash", file=sys.stderr)
                fails += 1
            execution_checks += 1
    finally:
        PINNED_TASK_CONTEXT_DATA = original_context_pin
    changed = dict(actual)
    changed[GUEST_DATA] = changed[GUEST_DATA].replace("tool_support: false", "tool_support: true", 1)
    changed_declarations = tool_declarations({path: changed.get(path, "") for path in TOOL_DECL_FILES})
    if not audit(OK_CLAUDE, OK_CODEX, OK_KEYS, PINNED_ADAPTER_IMPLS, changed_declarations):
        print("SELF-TEST: actual declaration-file selection misses node capability mutation", file=sys.stderr); fails += 1

    if fails:
        print(f"ACTION-BOUNDARY: --self-test FAILED ({fails})", file=sys.stderr)
        sys.exit(1)
    print(f"ACTION-BOUNDARY: --self-test ok ({len(cases)} audit cases, "
          f"3 real-file parses, 2 struct cases, {len(census_cases)} census negatives, "
          f"generic/qualified count, {len(scope_cases)} scope negatives, "
          f"{execution_checks} matched-hash context execution negatives, node capability mutation)")
    sys.exit(0)

# --- the real run ---
def read(path):
    p = pathlib.Path(path)
    return p.read_text(encoding="utf-8", errors="replace") if p.is_file() else ""

sources = production_sources()
records = adapter_implementers(sources)
impls = len(records)
decls = tool_declarations({p: read(p) for p in TOOL_DECL_FILES})
breaches = audit(exec_args(read(CLAUDE)), exec_args(read(CODEX)),
                 payload_keys(read(THREADS), read(WORK)), impls, decls)
breaches.extend(census_breaches(sources))
breaches.extend(guest_scope_breaches(sources))

if breaches:
    print("ACTION-BOUNDARY: reviewed production premises moved", file=sys.stderr)
    for breach in breaches:
        print(f"  - {breach}", file=sys.stderr)
    print("  Changed premises require scoped requalification; read docs/book/src/blockers.md. "
          "No runtime confinement follows from this static gate.", file=sys.stderr)
    sys.exit(1)

print(f"ACTION-BOUNDARY: OK — CLI flags/payload pins observed; "
      f"{sum(len(v) for v in decls.values())} tool_support declarations false; "
      f"{impls} production Adapter declarations including fixed node fixture/task/system; "
      "ordinary adapter dispatch is separate from the reviewed explicit task mode. Selected synthetic action evidence "
      "is recorded in PEER-COLLAB.4.3.2.3; operator/live/full B3 gates remain. "
      "This static check does not replay or qualify runtime confinement.")
PY
