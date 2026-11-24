use super::*;
use crate::HostBudgetLimits;
use reasonbraid_core::BudgetDimensions;
use serde_json::json;
use std::io::Write;

#[test]
fn system_source_preparation_frame_matches_current_python_and_keeps_original_cut() {
    // Label/frame DATA only; this constructs no original Node/worker/input.
    let maximum = HostBudgetLimits::new(
        BudgetDimensions {
            calls: Some(1),
            input_tokens: Some(4096),
            output_tokens: Some(64),
            wall_clock_seconds: Some(3),
        },
        128,
        16384,
    )
    .unwrap();
    let policy =
        HostGuestSystemCallPolicy::new("target/private/provider.json", maximum, 3000).unwrap();
    let offer = policy
        .parse_call_offer(
            "original-scope",
            1,
            &serde_json::to_vec(&json!({
                "protocol":3,"kind":"guest_call","scope_id":"original-scope","sequence":1,
                "work":"target/private/call-1","request_bytes":128,"output_tokens":64,
                "request_sha256":"a".repeat(64),
            }))
            .unwrap(),
        )
        .unwrap();
    let hold = HostCallHold {
        scope_id: "original-scope".into(),
        call_id: "original-call".into(),
        maximum,
    };
    let started = Instant::now();
    let work = started + Duration::from_millis(1500);
    let deadline = preparation_deadline(started, work, 3000).unwrap();
    assert_eq!(deadline, work);
    assert_eq!(
        preparation_deadline(started, started + Duration::from_secs(30), 3000).unwrap(),
        started + Duration::from_secs(3)
    );
    assert_eq!(
        remaining_ms(deadline, started + Duration::from_micros(1001)).unwrap(),
        1498
    );
    assert!(remaining_ms(deadline, deadline - Duration::from_nanos(1)).is_err());
    assert!(remaining_ms(deadline, deadline).is_err());
    for life in [0, 30001, u64::MAX] {
        assert!(preparation_deadline(started, work, life).is_err());
    }
    let config = source_config(&policy, &offer, deadline, started).unwrap();
    let frame = source_frame(&config, &offer, &hold).unwrap();
    assert_eq!(
        u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize,
        frame.len() - 4
    );
    assert!(frame.len() <= 4100);
    let prefix =
        std::env::var_os("PYTHONPYCACHEPREFIX").expect("canonical private Python lookup required");
    let mut cache = std::ffi::OsString::from("pycache_prefix=");
    cache.push(prefix);
    let mut child = Command::new("python3")
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .args(["-I", "-B", "-S", "-X"])
        .arg(cache)
        .args([
            "-c",
            r#"
import json,sys
from pathlib import Path
assert sys.pycache_prefix is not None
lookup=Path(sys.pycache_prefix)
lookup.relative_to(Path.cwd())
assert lookup.is_dir() and lookup.stat().st_mode & 0o077 == 0
assert not any(lookup.iterdir())
sys.path.insert(0,str(Path.cwd()/'scripts'))
from harness_system_source_offer import parse_offer
from harness_source_fixture_offer import parse_offer as fixture
frame=sys.stdin.buffer.read(4101)
assert len(frame)>4 and int.from_bytes(frame[:4],'big')==len(frame)-4
value=parse_offer(frame[4:])
assert value.system.scope_id=='original-scope' and value.system.call_id=='original-call'
assert value.system.profile=='target/private/provider.json'
assert value.system.work==value.call.work=='target/private/call-1'
assert value.system.lifetime_ms==1500
assert value.call.sequence==1 and value.call.request_bytes==128
assert value.call.output_tokens==64 and value.call.request_sha256=='a'*64
try: fixture(frame[4:])
except ValueError: pass
else: raise AssertionError('fixture decoder must refuse system family')
row=json.loads(frame[4:])
for field in ('port','certificate','endpoint','model','credential','command'):
    changed=json.loads(frame[4:]);changed['system'][field]='forbidden'
    try: parse_offer(json.dumps(changed).encode())
    except ValueError: pass
    else: raise AssertionError(field)
assert set(row)=={'protocol','kind','system','call'}
print('current system preparation DATA and closed family pass')
"#,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let sent = child.stdin.take().unwrap().write_all(&frame);
    let output = child.wait_with_output().unwrap();
    sent.unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("closed family pass"));
    let later = source_config(&policy, &offer, deadline, started + Duration::from_secs(1)).unwrap();
    assert_eq!(later.lifetime_ms(), 500);
    assert_eq!(config.lifetime_ms(), 1500);
    let mut foreign = hold.clone();
    foreign.scope_id = "foreign".into();
    assert!(source_frame(&config, &offer, &foreign).is_err());
    let wrong =
        HostSystemSourceConfig::new(config.profile(), "target/private/foreign", 1500).unwrap();
    assert!(source_frame(&wrong, &offer, &hold).is_err());
    let excess = HostSystemSourceConfig::new(config.profile(), config.work(), 3001).unwrap();
    assert!(source_frame(&excess, &offer, &hold).is_err());
}
