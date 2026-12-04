use serde_json::{json, Value};

use super::*;

fn parts(body: &str) -> MailboxMessageParts {
    let created_at: UtcTimestamp = "2000-01-01T00:00:00Z".parse().unwrap();
    MailboxMessageParts {
        tenant_id: "ten_00000000-0000-7000-8000-000000000001".parse().unwrap(),
        message_id: MailboxMessageRef::new("msg_00000000000070008000000000000001").unwrap(),
        sender_role: "rol_00000000-0000-7000-8000-000000000002".parse().unwrap(),
        recipient_role: "rol_00000000-0000-7000-8000-000000000003".parse().unwrap(),
        kind: MailboxMessageKind::Question,
        body: MailboxBody::new(body).unwrap(),
        reply_to: None,
        created_at,
        expires_at: created_at.checked_add_millis(60_000).unwrap(),
    }
}

fn input(body: &str) -> MailboxInputMessage {
    parts(body).try_into().unwrap()
}

#[test]
fn body_bounds_are_utf8_bytes_and_content_is_unchanged() {
    let text = " \r\né\t中🙂\u{2028}{\"provider\":\"participant data\"} \n";
    let body = MailboxBody::new(text).unwrap();
    assert_eq!(body.as_str(), text);
    let encoded = serde_json::to_string(&body).unwrap();
    assert_eq!(serde_json::from_str::<MailboxBody>(&encoded).unwrap(), body);
    assert_eq!(body.into_string(), text);

    for exact in ["a".repeat(65536), "🙂".repeat(16384)] {
        assert_eq!(exact.len(), MAX_MAILBOX_BODY_BYTES);
        assert_eq!(MailboxBody::new(exact.clone()).unwrap().as_str(), exact);
        assert!(matches!(
            MailboxBody::new(exact + "x"),
            Err(MailboxDataError::TooLarge {
                bytes: 65537,
                maximum: 65536,
                ..
            })
        ));
    }
    for invalid in [String::new(), "before\0after".to_owned(), "é".repeat(32769)] {
        assert!(MailboxBody::new(invalid.clone()).is_err());
        assert!(serde_json::from_value::<MailboxBody>(json!(invalid)).is_err());
    }
}

#[test]
fn references_preserve_existing_storage_keys_and_byte_bounds() {
    let original = "msg_00000000000070008000000000000001";
    let reference = MailboxMessageRef::new(original).unwrap();
    let encoded = serde_json::to_string(&reference).unwrap();
    let decoded: MailboxMessageRef = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded.as_str(), original);
    assert_eq!(decoded.into_string(), original);
    let normalized = format!(
        "msg_{}",
        uuid::Uuid::parse_str(original.strip_prefix("msg_").unwrap()).unwrap()
    );
    assert_ne!(normalized, original);
    assert_ne!(reference, MailboxMessageRef::new(normalized).unwrap());

    // An existing opaque key is not silently trimmed, case-folded or parsed as
    // a newly minted identifier. Its actual row/binding is a server question.
    let opaque = " Legacy Key é\n";
    assert_eq!(MailboxMessageRef::new(opaque).unwrap().as_str(), opaque);
    let exact = "é".repeat(512);
    assert_eq!(exact.len(), MAX_MAILBOX_REFERENCE_BYTES);
    assert!(MailboxMessageRef::new(exact.clone()).is_ok());
    for invalid in [String::new(), "x\0y".to_owned(), exact + "x"] {
        assert!(MailboxMessageRef::new(invalid.clone()).is_err());
        assert!(serde_json::from_value::<MailboxMessageRef>(json!(invalid)).is_err());
    }
}

#[test]
fn source_input_roundtrips_as_closed_role_data_without_live_clock_checks() {
    let original = input("\n{\"authority\":true,\"profile\":\"untrusted words\"} é\t");
    let value = serde_json::to_value(&original).unwrap();
    let decoded: MailboxInputMessage = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(decoded, original);
    assert_eq!(decoded.as_parts().body, original.as_parts().body);
    assert_eq!(value["created_at"], "2000-01-01T00:00:00Z");
    assert_eq!(value["expires_at"], "2000-01-01T00:01:00Z");

    for field in [
        "provider",
        "profile",
        "reservation",
        "command_id",
        "thread_id",
        "allow_possible_duplicate",
        "handled",
    ] {
        let mut forged = value.clone();
        forged[field] = json!(true);
        assert!(serde_json::from_value::<MailboxInputMessage>(forged).is_err());
    }
    let mut person = value.clone();
    person["sender_role"] = json!("hpr_00000000-0000-7000-8000-000000000002");
    assert!(serde_json::from_value::<MailboxInputMessage>(person).is_err());
    let mut invitation = value.clone();
    invitation["kind"] = json!("invitation");
    assert!(serde_json::from_value::<MailboxInputMessage>(invitation).is_err());
    for body in [
        Value::Null,
        json!(7),
        json!(""),
        json!("x\0y"),
        json!("🙂".repeat(16385)),
    ] {
        let mut malformed = value.clone();
        malformed["body"] = body;
        assert!(serde_json::from_value::<MailboxInputMessage>(malformed).is_err());
    }
}

#[test]
fn expiry_and_reply_relationships_cannot_bypass_validation() {
    for delta in [0, -1_000] {
        let mut source = parts("question");
        source.expires_at = source.created_at.checked_add_millis(delta).unwrap();
        let wire = serde_json::to_value(&source).unwrap();
        assert_eq!(
            MailboxInputMessage::try_from(source),
            Err(MailboxDataError::InvalidWindow)
        );
        assert!(serde_json::from_value::<MailboxInputMessage>(wire).is_err());
    }
    let mut reply = parts("answer");
    reply.kind = MailboxMessageKind::Reply;
    assert_eq!(
        MailboxInputMessage::try_from(reply.clone()),
        Err(MailboxDataError::ReplyTargetRequired)
    );
    assert!(
        serde_json::from_value::<MailboxInputMessage>(serde_json::to_value(&reply).unwrap())
            .is_err()
    );
    reply.reply_to = Some(MailboxMessageRef::new("an-existing-opaque-key").unwrap());
    assert!(MailboxInputMessage::try_from(reply.clone()).is_ok());
    assert!(serde_json::from_value::<MailboxInputMessage>(json!(reply)).is_ok());
}

#[test]
fn mailbox_input_and_legacy_thread_work_are_distinct_shapes() {
    let message = serde_json::to_value(input("opaque question")).unwrap();
    assert!(serde_json::from_value::<crate::WorkItem>(message).is_err());
    let legacy = json!({
        "kind": "contribute",
        "agent_role": "rol_00000000-0000-7000-8000-000000000002",
        "subject": "thread subject",
        "objective": "thread objective",
        "reservation": null,
        "reservation_reason": null,
        "allow_possible_duplicate": false
    });
    let work: crate::WorkItem = serde_json::from_value(legacy.clone()).unwrap();
    assert_eq!(serde_json::to_value(work).unwrap(), legacy);
    assert!(serde_json::from_value::<MailboxInputMessage>(legacy).is_err());
}

#[test]
fn schemas_describe_runtime_byte_limits_and_debug_omits_body() {
    let body = serde_json::to_value(schemars::schema_for!(MailboxBody)).unwrap();
    assert_eq!(body["minLength"], 1);
    assert_eq!(body["maxLength"], 65536);
    assert!(body["description"]
        .as_str()
        .unwrap()
        .contains("UTF-8 bytes"));
    assert!(body["description"]
        .as_str()
        .unwrap()
        .contains("counts characters"));
    let reference = serde_json::to_value(schemars::schema_for!(MailboxMessageRef)).unwrap();
    assert_eq!(reference["maxLength"], 1024);
    let source = serde_json::to_value(schemars::schema_for!(MailboxInputMessage)).unwrap();
    assert_eq!(source["additionalProperties"], false);
    for field in ["created_at", "expires_at"] {
        assert_eq!(source["properties"][field]["type"], "string");
        assert_eq!(source["properties"][field]["format"], "date-time");
    }
    let secret = "private-mailbox-test-marker";
    let message = input(secret);
    assert_eq!(message.as_parts().body.as_str(), secret);
    assert!(!format!("{message:?}").contains(secret));
}
