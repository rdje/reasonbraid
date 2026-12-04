use super::*;
use chrono::{DateTime, TimeDelta, Utc};
use reasonbraid_core::MailboxCommandData;
use serde_json::json;
const MODEL: &str = "reasonbraid-probe-model";
fn run(text: &str) -> GuestMailboxRun {
    let now: DateTime<Utc> = "2030-01-01T00:00:00Z".parse().unwrap();
    let end = now + TimeDelta::seconds(60);
    let limits = json!({"calls":1,"input_tokens":10,"output_tokens":10,"wall_clock_seconds":60});
    let command: MailboxCommandData=serde_json::from_value(json!({"command_id":"mbc_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "input":{"tenant_id":"ten_ffffffff-ffff-7fff-8fff-ffffffffffff","message_id":"original","sender_role":"rol_ffffffff-ffff-7fff-8fff-fffffffffffe","recipient_role":"rol_ffffffff-ffff-7fff-8fff-ffffffffffff","kind":"question","body":text,"reply_to":null,"created_at":now,"expires_at":end},
        "root":{"root_message_id":"original","input_depth":0,"limits":{"per_attempt":limits,"per_root":limits,"max_reply_depth":1,"max_concurrent":1,"issued_at":now,"expires_at":end}},
        "reservation":{"reservation_id":"mrv_ffffffff-ffff-7fff-8fff-ffffffffffff","held":limits,"issued_at":now,"expires_at":end},"policy_version":1,"authorization_id":"authz_ffffffff-ffff-7fff-8fff-ffffffffffff","lease_epoch":7})).unwrap();
    GuestMailboxRun::from_command(&command, end.into()).unwrap()
}
fn body(run: &GuestMailboxRun) -> Value {
    json!({"model":MODEL,"stream":true,"store":false,"max_output_tokens":1,
        "input":[{"role":"developer","content":"literal https://example.invalid is text"},
            {"type":"function_call","call_id":"call:1","name":"exec_command","arguments":"{}","status":"completed"},
            {"type":"function_call_output","call_id":"call:1","output":"historical DATA"},
            {"type":"reasoning","id":"reason:1","summary":[{"type":"summary_text","text":"bounded"}],"encrypted_content":"opaque"},
            {"role":"assistant","content":[{"type":"output_text","text":"history","annotations":[]}]},
            {"role":"user","content":[{"type":"input_text","text":std::str::from_utf8(run.encoded_payload()).unwrap()}]}],
        "tools":[{"type":"function","name":"exec_command","parameters":{"type":"object","properties":{"cmd":{"type":"string"}},"required":["cmd"],"additionalProperties":false},"strict":true}],
        "tool_choice":"auto","parallel_tool_calls":false,"reasoning":{"effort":"high","summary":"concise"},
        "include":["reasoning.encrypted_content"],"prompt_cache_key":"cache:1","client_metadata":{"session":"fixture"}})
}
fn encode(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).unwrap()
}
fn accepts(run: &GuestMailboxRun, raw: &[u8]) -> bool {
    validate_mailbox_provider_body(run, raw, MODEL, 1).is_ok()
}
#[test]
fn complete_typed_body_preserves_sole_wider_original_and_bounded_history() {
    let run = run(&"é".repeat(32768));
    let value = body(&run);
    assert!(run.encoded_payload().len() > MAX_TEXT);
    let encoded = validate_mailbox_provider_body(&run, &encode(&value), MODEL, 1).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&encoded).unwrap(), value);
    assert!(run.matches_source_request(&encoded));
    let mut large = value.clone();
    large["input"][0]["content"] = json!("x".repeat(MAX_TEXT + 1));
    assert!(!accepts(&run, &encode(&large)));
    let mut large = value.clone();
    large["instructions"] = json!("x".repeat(MAX_TEXT + 1));
    assert!(!accepts(&run, &encode(&large)));
    let mut large = value.clone();
    large["input"][4]["content"][0]["text"] = json!("x".repeat(MAX_TEXT + 1));
    assert!(!accepts(&run, &encode(&large)));
    println!("typed mailbox provider witness: full original final-user text above ordinary64KiB preserved exactly, bounded historical text/local function/schema/metadata accepted; no file/Call/key/source-use/provider owner from DATA");
}
fn corpus(run: &GuestMailboxRun) -> Vec<(String, Vec<u8>, bool)> {
    let base = body(run);
    let mut cases = vec![("complete".into(), encode(&base), true)];
    for (pointer, value) in [
        ("/model", json!("foreign")),
        ("/stream", json!(false)),
        ("/store", json!(true)),
        ("/max_output_tokens", json!(true)),
        ("/max_output_tokens", json!(1.0)),
        ("/max_output_tokens", json!(2049)),
        ("/tool_choice", json!({"type":"function"})),
        ("/parallel_tool_calls", json!(1)),
        ("/include", json!(["message.input_image.image_url"])),
        ("/client_metadata/session", json!(9)),
        ("/reasoning/effort", json!("unbounded")),
        ("/tools/0/type", json!("web_search")),
        ("/tools/0/name", json!("fetch_url")),
        ("/tools/0/strict", json!(1)),
        (
            "/tools/0/parameters",
            json!({"$ref":"https://example.invalid/schema"}),
        ),
        ("/tools/0/parameters/required", json!(["missing"])),
        ("/tools/0/parameters/required", json!(["cmd", "cmd"])),
        ("/input/1/name", json!("remote")),
        ("/input/3/summary/0/type", json!("input_text")),
        (
            "/input/4/content/0/annotations",
            json!([{"url":"https://example.invalid"}]),
        ),
        ("/input/5/content/0/text", json!("foreign original")),
    ] {
        let mut v = base.clone();
        let target = v.pointer_mut(pointer).expect("positive mutation target");
        *target = value;
        cases.push((pointer.into(), encode(&v), false));
    }
    for field in [
        "previous_response_id",
        "conversation",
        "service_tier",
        "background",
    ] {
        let mut v = base.clone();
        assert!(v
            .as_object_mut()
            .unwrap()
            .insert(field.into(), json!("remote-reference"))
            .is_none());
        cases.push((field.into(), encode(&v), false));
    }
    let mut v = base.clone();
    let duplicate = v["tools"][0].clone();
    v["tools"].as_array_mut().unwrap().push(duplicate);
    cases.push(("duplicate function".into(), encode(&v), false));
    let mut v = base.clone();
    v["input"][1]["role"] = json!("user");
    cases.push(("ambiguous historical role".into(), encode(&v), false));
    let mut v = base.clone();
    v["input"][5]["content"][0]["annotations"] = json!([]);
    cases.push(("input annotations".into(), encode(&v), false));
    let raw = String::from_utf8(encode(&base)).unwrap();
    cases.push((
        "duplicate root".into(),
        format!("{{\"stream\":false,{}", &raw[1..]).into_bytes(),
        false,
    ));
    assert_eq!(raw.matches("\"session\":\"fixture\"").count(), 1);
    cases.push((
        "duplicate nested".into(),
        raw.replace(
            "\"session\":\"fixture\"",
            "\"session\":\"other\",\"session\":\"fixture\"",
        )
        .into_bytes(),
        false,
    ));
    assert_eq!(raw.matches("\"stream\":true").count(), 1);
    cases.push((
        "nonfinite".into(),
        raw.replace("\"stream\":true", "\"stream\":NaN")
            .into_bytes(),
        false,
    ));
    cases
}
#[test]
fn closed_provider_fields_tools_references_duplicates_and_types_refuse() {
    let run = run("opaque 雪\r\n$(literal)");
    for (name, raw, expected) in corpus(&run) {
        assert_eq!(accepts(&run, &raw), expected, "case {name}");
    }
}
#[test]
fn exact_byte_and_structure_text_bounds_refuse_without_changing_original() {
    let run = run("bounded");
    let base = body(&run);
    let mut exact = encode(&base);
    exact.resize(MAX_REQUEST_BYTES, b' ');
    assert!(accepts(&run, &exact));
    exact.push(b' ');
    assert!(!accepts(&run, &exact));
    let mut v = base.clone();
    v["instructions"] = json!("x".repeat(MAX_TEXT));
    assert!(accepts(&run, &encode(&v)));
    v["instructions"] = json!("x".repeat(MAX_TEXT + 1));
    assert!(!accepts(&run, &encode(&v)));
    let mut deep = json!({"type":"string"});
    for _ in 0..33 {
        deep = json!({"items":deep});
    }
    let mut v = base.clone();
    v["tools"][0]["parameters"] = deep;
    assert!(!accepts(&run, &encode(&v)));
    let mut v = base.clone();
    let mut items = vec![base["input"][0].clone(); 1023];
    items.push(base["input"][5].clone());
    v["input"] = json!(items);
    assert!(accepts(&run, &encode(&v)));
    v["input"]
        .as_array_mut()
        .unwrap()
        .insert(0, base["input"][0].clone());
    assert!(!accepts(&run, &encode(&v)));
    let mut v = base.clone();
    v["instructions"] = json!("contains\0nul");
    assert!(!accepts(&run, &encode(&v)));
    let valid = String::from_utf8(encode(&base)).unwrap();
    assert!(accepts(&run, valid.as_bytes()));
    let target = "\"session\":\"fixture\"";
    assert_eq!(valid.matches(target).count(), 1);
    let invalid = valid.replace(target, "\"session\":\"\\ud800\"");
    assert_eq!(invalid.matches("\\ud800").count(), 1);
    assert!(!accepts(&run, invalid.as_bytes()));
}
#[test]
fn independent_current_python_mailbox_validator_agrees_with_closed_corpus() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let run = run("opaque 雪\r\n$(literal)");
    let cases = corpus(&run);
    let input = json!({"original":std::str::from_utf8(run.encoded_payload()).unwrap(),"cases":cases.iter().map(|(name,raw,_)|json!({"name":name,"raw":std::str::from_utf8(raw).unwrap()})).collect::<Vec<_>>()});
    let script = r#"
import json,sys
sys.path.insert(0,'scripts')
from harness_inference_broker import strict_json, Refused as BrokerRefused
from harness_private_store import Refused as OwnershipRefused
from harness_mailbox_provider import validate_mailbox_body
payload=json.load(sys.stdin);answers=[]
for case in payload['cases']:
    try:
        raw=case['raw'].encode();body=strict_json(raw)
        if not 0<len(raw)<=2*1024*1024 or body.get('model')!='reasonbraid-probe-model' or type(body.get('max_output_tokens')) is not int or body['max_output_tokens']!=1:raise ValueError('held model/output')
        validate_mailbox_body(body,payload['original'].encode())
        answers.append(True)
    except (BrokerRefused,OwnershipRefused,ValueError,UnicodeError):answers.append(False)
json.dump(answers,sys.stdout)
"#;
    let mut child = Command::new("python3")
        .args([
            "-B",
            "scripts/project_env.py",
            "python3",
            "-B",
            "-c",
            script,
        ])
        .current_dir(reasonbraid_core::repository_root().unwrap())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(&input).unwrap())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let answers: Vec<bool> = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(answers.len(), cases.len());
    for ((name, raw, expected), python) in cases.into_iter().zip(answers) {
        assert_eq!(python, expected, "Python oracle case {name}");
        assert_eq!(accepts(&run, &raw), python, "Rust/Python case {name}");
    }
    println!("typed mailbox provider DATA witness: independent current Python mailbox validator agrees with closed schema/tool/reference/type/duplicate corpus and fixed held model/output; no native Call/source factory/key/provider permission");
}
