use super::*;
use crate::guest_task::{MAX_TASK_OBJECTIVE_BYTES, MAX_TASK_PAYLOAD_BYTES};
use serde_json::{json, Value};

fn run(objective: &str) -> GuestTaskRun {
    GuestTaskRun::new(
        "contributor",
        "source association",
        objective,
        "2026-10-01T00:00:00Z".parse().unwrap(),
    )
    .unwrap()
}

fn user(text: &str) -> Value {
    json!({"role":"user","content":[{"type":"input_text","text":text}]})
}

fn request(run: &GuestTaskRun) -> Value {
    json!({"model":"synthetic","stream":true,"store":false,"input":[
        user("<environment_context>earlier CLI environment</environment_context>"),
        user(std::str::from_utf8(run.encoded_payload()).unwrap())
    ]})
}

fn matches(run: &GuestTaskRun, value: &Value) -> bool {
    run.matches_source_request(&serde_json::to_vec(value).unwrap())
}

#[test]
fn original_simple_opaque_and_exact_maximum_task_match_with_history() {
    let base = run("").encoded_payload().len();
    let remaining = MAX_TASK_PAYLOAD_BYTES - base;
    let maximum = "\0".repeat(remaining / 6) + &"x".repeat(remaining % 6);
    assert!(maximum.len() < MAX_TASK_OBJECTIVE_BYTES);
    assert_eq!(
        run(&maximum).encoded_payload().len(),
        MAX_TASK_PAYLOAD_BYTES
    );
    for objective in [
        "assigned task",
        "雪\n\"quotes\"; $(literal) `text` \0",
        &maximum,
    ] {
        let run = run(objective);
        let mut value = request(&run);
        assert!(matches(&run, &value));
        let input = value["input"].as_array_mut().unwrap();
        input.push(
            json!({"type":"function_call","call_id":"one","name":"exec_command","arguments":"{}"}),
        );
        input.push(
            json!({"type":"function_call_output","call_id":"one","output":"opaque tool output"}),
        );
        input.push(json!({"type":"reasoning","id":"one","summary":[]}));
        input
            .push(json!({"role":"assistant","content":[{"type":"output_text","text":"progress"}]}));
        assert!(matches(&run, &value));
        // An old deadline is deliberately irrelevant to this pure data check.
        assert!(run.deadline() < reasonbraid_core::UtcTimestamp::now());
    }
}

#[test]
fn final_user_must_be_exact_whole_original_canonical_text() {
    let run = run("exact objective");
    let original = std::str::from_utf8(run.encoded_payload()).unwrap();
    let mut texts = vec![
        String::new(),
        "exact objective".into(),
        format!(" {original}"),
        format!("{original}\n"),
    ];
    for field in ["agent_role", "subject", "objective"] {
        let mut changed = run.request().payload;
        changed["work"][field] = json!("replacement");
        texts.push(serde_json::to_string(&changed).unwrap());
    }
    texts.push(serde_json::to_string_pretty(&run.request().payload).unwrap());
    for text in texts {
        let mut value = request(&run);
        value["input"][1] = user(&text);
        assert!(!matches(&run, &value));
    }
    let mut value = request(&run);
    value["input"]
        .as_array_mut()
        .unwrap()
        .push(user("later changed task"));
    assert!(!matches(&run, &value));
    value["input"].as_array_mut().unwrap().remove(1);
    assert!(!matches(&run, &value));
}

#[test]
fn missing_malformed_and_ambiguous_message_shapes_refuse() {
    let run = run("task");
    for value in [
        Value::Null,
        json!([]),
        json!({}),
        json!({"input":true}),
        json!({"input":[]}),
        json!({"input":[null]}),
    ] {
        assert!(!matches(&run, &value));
    }
    for content in [
        Value::Null,
        json!(true),
        json!("alternate string form"),
        json!([]),
        json!([{"type":"input_text","text":true}]),
        json!([{"type":"output_text","text":"task"}]),
        json!([{"type":"input_text","text":"task","extra":"ambiguous"}]),
    ] {
        let mut value = request(&run);
        value["input"][1]["content"] = content;
        assert!(!matches(&run, &value));
    }
    let mut value = request(&run);
    let duplicate = value["input"][1]["content"][0].clone();
    value["input"][1]["content"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    assert!(!matches(&run, &value));
    for role in [
        Value::Null,
        json!(true),
        json!("unknown"),
        json!("assistant"),
    ] {
        let mut value = request(&run);
        value["input"][1]["role"] = role;
        assert!(!matches(&run, &value));
    }
    for kind in [
        Value::Null,
        json!(false),
        json!("unknown"),
        json!("function_call"),
    ] {
        let mut value = request(&run);
        value["input"][1]["type"] = kind;
        assert!(!matches(&run, &value));
    }
}

#[test]
fn duplicate_keys_invalid_utf8_numbers_and_depth_refuse() {
    let run = run("task");
    let encoded = serde_json::to_string(&request(&run)).unwrap();
    let input = serde_json::to_string(&request(&run)["input"]).unwrap();
    for raw in [
        format!("{{\"input\":[],\"input\":{input}}}"),
        encoded.replacen(
            "\"role\":\"user\"",
            "\"role\":\"user\",\"role\":\"user\"",
            1,
        ),
        encoded.replacen(
            "\"input_text\"",
            "\"input_text\",\"type\":\"input_text\"",
            1,
        ),
        format!("{{\"input\":{input},\"ignored\":{{\"x\":1,\"\\u0078\":2}}}}"),
        format!("{{\"input\":{input},\"ignored\":NaN}}"),
        format!("{{\"input\":{input},\"ignored\":1e9999}}"),
        format!("{{\"input\":{input},\"ignored\":\"\\ud800\"}}"),
        format!(
            "{{\"input\":{input},\"ignored\":{}0{}}}",
            "[".repeat(150),
            "]".repeat(150)
        ),
        format!("{encoded} {{}}"),
    ] {
        assert!(!run.matches_source_request(raw.as_bytes()));
    }
    let mut invalid = encoded.into_bytes();
    invalid.push(0xff);
    assert!(!run.matches_source_request(&invalid));
    assert!(!run.matches_source_request(b""));
}

#[test]
fn request_byte_ceiling_is_inclusive_and_never_truncates() {
    let run = run("task");
    let mut encoded = serde_json::to_vec(&request(&run)).unwrap();
    encoded.resize(MAX_REQUEST_BYTES, b' ');
    assert!(run.matches_source_request(&encoded));
    encoded.push(b' ');
    assert!(!run.matches_source_request(&encoded));
}
