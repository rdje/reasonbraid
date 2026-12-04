use super::*;
use crate::guest_mailbox::tests::maximum_command;
use serde_json::{json, Value};

fn user(text: &str) -> Value {
    json!({"role":"user","content":[{"type":"input_text","text":text}]})
}
fn request(run: &GuestMailboxRun) -> Value {
    json!({"model":"synthetic","stream":true,"store":false,"input":[
        user("<environment_context>original CLI environment</environment_context>"),
        user(std::str::from_utf8(run.encoded_payload()).unwrap())
    ]})
}
fn matches(run: &GuestMailboxRun, value: &Value) -> bool {
    run.matches_source_request(&serde_json::to_vec(value).unwrap())
}

#[test]
fn full_original_mailbox_source_is_exact_bounded_unique_final_user_data_without_authority() {
    let command = maximum_command();
    let cut = command.as_parts().reservation.expires_at.into();
    let run = GuestMailboxRun::from_command(&command, cut).unwrap();
    let mut source = request(&run);
    let encoded = serde_json::to_vec(&source).unwrap();
    assert!(encoded.len() > crate::MAX_TASK_PAYLOAD_BYTES);
    assert!(encoded.len() < MAX_MAILBOX_SOURCE_REQUEST_BYTES);
    assert!(run.matches_source_request(&encoded));
    for history in [
        json!({"type":"function_call","call_id":"one","name":"exec_command","arguments":"{}"}),
        json!({"type":"function_call_output","call_id":"one","output":"opaque result"}),
        json!({"type":"reasoning","id":"one","summary":[]}),
        json!({"role":"assistant","content":[{"type":"output_text","text":"progress"}]}),
    ] {
        source["input"].as_array_mut().unwrap().push(history);
    }
    assert!(matches(&run, &source));
    let text = std::str::from_utf8(run.encoded_payload()).unwrap();
    for text in [
        "".to_string(),
        command
            .as_parts()
            .input
            .as_parts()
            .body
            .as_str()
            .to_string(),
        format!(" {text}"),
        format!("{text}\n"),
        serde_json::to_string_pretty(&run.request().payload).unwrap(),
    ] {
        let mut altered = request(&run);
        altered["input"][1] = user(&text);
        assert!(!matches(&run, &altered));
    }
    for field in ["body", "sender_role", "recipient_role", "message_id"] {
        let mut data = run.request().payload;
        data["command"]["input"][field] = json!("changed");
        let mut altered = request(&run);
        altered["input"][1] = user(&serde_json::to_string(&data).unwrap());
        assert!(!matches(&run, &altered));
    }
    let mut altered = request(&run);
    altered["input"]
        .as_array_mut()
        .unwrap()
        .push(user("later replacement"));
    assert!(!matches(&run, &altered));
    for kind in [
        Value::Null,
        json!(true),
        json!("unknown"),
        json!("function_call"),
    ] {
        let mut altered = request(&run);
        altered["input"][1]["type"] = kind;
        assert!(!matches(&run, &altered));
    }
    for content in [
        Value::Null,
        json!(text),
        json!([]),
        json!([{"type":"input_text","text":text,"extra":0}]),
        json!([{"type":"input_text","text":text},{"type":"input_text","text":""}]),
    ] {
        let mut altered = request(&run);
        altered["input"][1]["content"] = content;
        assert!(!matches(&run, &altered));
    }
    for value in [
        Value::Null,
        json!({}),
        json!({"input":[]}),
        json!({"input":[null]}),
    ] {
        assert!(!matches(&run, &value));
    }
    let encoded = serde_json::to_string(&request(&run)).unwrap();
    let input = serde_json::to_string(&request(&run)["input"]).unwrap();
    for raw in [
        format!("{{\"input\":[],\"input\":{input}}}"),
        encoded.replacen(
            "\"role\":\"user\"",
            "\"role\":\"user\",\"role\":\"user\"",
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
    let mut invalid = encoded.clone().into_bytes();
    invalid.push(0xff);
    assert!(!run.matches_source_request(&invalid));
    let mut boundary = encoded.into_bytes();
    boundary.resize(MAX_MAILBOX_SOURCE_REQUEST_BYTES, b' ');
    assert!(run.matches_source_request(&boundary));
    boundary.push(b' ');
    assert!(!run.matches_source_request(&boundary));
    assert!(!run.matches_source_request(b""));
    let mut opaque = run.request().payload;
    opaque["command"]["input"]["body"] = json!("雪\r\nkeep $(untrusted) literal \"text\"");
    let opaque =
        GuestMailboxRun::from_json_slice(&serde_json::to_vec(&opaque).unwrap(), cut).unwrap();
    assert!(matches(&opaque, &request(&opaque)));
    println!("mailbox source DATA witness: full worst-escaped run={} source={} limit={}, exact whole final user input_text with earlier environment/later non-user history; opaque Unicode/CRLF preserved, changed body/scope/text/shape/type/duplicates/invalid UTF8/nonfinite/surrogate/depth/overlimit refuse, exact2MiB accepts/+1 refuses. Shared task parser mechanics unchanged; no file/Call/current policy/source/original producer/dispatch/completion/usage/accounting authority",run.encoded_payload().len(),serde_json::to_vec(&request(&run)).unwrap().len(),MAX_MAILBOX_SOURCE_REQUEST_BYTES);
}
