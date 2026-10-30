use serde_json::{json, Value};

use super::*;

fn wire() -> Value {
    json!({
        "command_id":"mbc_00000000-0000-7000-8000-000000000001",
        "input":{
            "tenant_id":"ten_00000000-0000-7000-8000-000000000002",
            "message_id":"msg_original_exact_key",
            "sender_role":"rol_00000000-0000-7000-8000-000000000003",
            "recipient_role":"rol_00000000-0000-7000-8000-000000000004",
            "kind":"question", "body":" é\n中🙂 \t", "reply_to":null,
            "created_at":"2000-01-01T00:00:00Z", "expires_at":"2000-01-01T00:02:00Z"
        },
        "root":{
            "root_message_id":"msg_original_exact_key", "input_depth":0,
            "limits":{
                "per_attempt":{"calls":1,"input_tokens":100,"output_tokens":200,"wall_clock_seconds":10},
                "per_root":{"calls":3,"input_tokens":300,"output_tokens":600,"wall_clock_seconds":30},
                "max_reply_depth":2,"max_concurrent":2,
                "issued_at":"2000-01-01T00:00:10Z", "expires_at":"2000-01-01T00:01:40Z"
            }
        },
        "reservation":{
            "reservation_id":"mrv_00000000-0000-7000-8000-000000000005",
            "held":{"calls":1,"input_tokens":80,"output_tokens":200,"wall_clock_seconds":10},
            "issued_at":"2000-01-01T00:00:20Z", "expires_at":"2000-01-01T00:01:20Z"
        },
        "policy_version":1,
        "authorization_id":"authz_00000000-0000-7000-8000-000000000006",
        "lease_epoch":1
    })
}

fn refuses(value: Value) {
    let raw: MailboxCommandParts = serde_json::from_value(value.clone()).unwrap();
    assert!(MailboxCommandData::try_from(raw).is_err());
    assert!(serde_json::from_value::<MailboxCommandData>(value).is_err());
}

#[test]
fn full_command_roundtrips_original_named_data_without_live_clock_or_authority() {
    let value = wire();
    let decoded: MailboxCommandData = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(&decoded).unwrap(), value);
    assert_eq!(
        decoded.as_parts().input.as_parts().body.as_str(),
        " é\n中🙂 \t"
    );
    let parts = decoded.clone().into_parts();
    assert_eq!(MailboxCommandData::try_from(parts).unwrap(), decoded);
    let mut inherited = value;
    inherited["root"]["input_depth"] = json!(1);
    inherited["root"]["root_message_id"] = json!("msg_different_exact_root");
    inherited["input"]["kind"] = json!("reply");
    inherited["input"]["reply_to"] = json!("msg_original_reply_target");
    let inherited: MailboxCommandData = serde_json::from_value(inherited).unwrap();
    assert_eq!(
        inherited
            .as_parts()
            .root
            .limits
            .next_reply_depth(inherited.as_parts().root.input_depth),
        Ok(2)
    );
}

#[test]
fn root_depth_and_source_relationships_cannot_reset_or_exceed_the_chain() {
    let mut bad = wire();
    bad["root"]["root_message_id"] = json!("different");
    refuses(bad);
    let mut bad = wire();
    bad["root"]["input_depth"] = json!(1);
    refuses(bad);
    let mut bad = wire();
    bad["root"]["input_depth"] = json!(1);
    bad["root"]["root_message_id"] = json!("different");
    refuses(bad);
    let mut reply = wire();
    reply["input"]["kind"] = json!("reply");
    reply["input"]["reply_to"] = json!("previous");
    reply["root"]["root_message_id"] = json!("different");
    for depth in [2, u32::MAX] {
        let mut bad = reply.clone();
        bad["root"]["input_depth"] = json!(depth);
        refuses(bad);
    }
    let mut no_reply = wire();
    no_reply["root"]["limits"]["max_reply_depth"] = json!(0);
    refuses(no_reply);
}

#[test]
fn reservation_is_finite_covers_an_attempt_and_fits_both_immutable_windows() {
    for field in [
        "calls",
        "input_tokens",
        "output_tokens",
        "wall_clock_seconds",
    ] {
        let mut bad = wire();
        let maximum = bad["root"]["limits"]["per_attempt"][field]
            .as_u64()
            .unwrap();
        bad["reservation"]["held"][field] = json!(maximum + 1);
        refuses(bad);
    }
    for field in ["calls", "wall_clock_seconds"] {
        let mut bad = wire();
        bad["reservation"]["held"][field] = json!(0);
        refuses(bad);
    }
    for (field, date) in [
        ("expires_at", "2000-01-01T00:00:20Z"),
        ("expires_at", "2000-01-01T00:00:19Z"),
        ("issued_at", "1999-12-31T23:59:59Z"),
        ("issued_at", "2000-01-01T00:00:09Z"),
        ("expires_at", "2000-01-01T00:02:01Z"),
        ("expires_at", "2000-01-01T00:01:41Z"),
    ] {
        let mut bad = wire();
        bad["reservation"][field] = json!(date);
        refuses(bad);
    }
    let mut exact = wire();
    exact["reservation"]["issued_at"] = exact["root"]["limits"]["issued_at"].clone();
    exact["reservation"]["expires_at"] = exact["root"]["limits"]["expires_at"].clone();
    assert!(serde_json::from_value::<MailboxCommandData>(exact).is_ok());
}

#[test]
fn closed_command_rejects_selectors_wrong_id_families_and_invalid_versions() {
    for field in [
        "provider",
        "profile",
        "path",
        "credential",
        "thread_id",
        "node_id",
        "fencing_token",
        "allow_possible_duplicate",
    ] {
        let mut forged = wire();
        forged[field] = json!("caller selected");
        assert!(serde_json::from_value::<MailboxCommandData>(forged).is_err());
    }
    for path in ["root", "reservation"] {
        let mut forged = wire();
        forged[path]["accounting_authority"] = json!(true);
        assert!(serde_json::from_value::<MailboxCommandData>(forged).is_err());
    }
    for field in ["command_id", "authorization_id"] {
        let mut wrong = wire();
        wrong[field] = json!("mrv_00000000-0000-7000-8000-000000000005");
        assert!(serde_json::from_value::<MailboxCommandData>(wrong).is_err());
    }
    let mut wrong = wire();
    wrong["reservation"]["reservation_id"] = wrong["command_id"].clone();
    assert!(serde_json::from_value::<MailboxCommandData>(wrong).is_err());
    for epoch in [0, -1, i64::MIN] {
        let mut wrong = wire();
        wrong["lease_epoch"] = json!(epoch);
        refuses(wrong);
    }
    for field in ["policy_version", "lease_epoch"] {
        for invalid in [Value::Null, json!(1.0), json!("1"), json!(true)] {
            let mut wrong = wire();
            wrong[field] = invalid;
            assert!(serde_json::from_value::<MailboxCommandData>(wrong).is_err());
        }
    }
    let mut wrong = wire();
    wrong["policy_version"] = json!(0);
    assert!(serde_json::from_value::<MailboxCommandData>(wrong).is_err());
    let generated = MailboxReservationId::new();
    assert!(generated.to_string().starts_with("mrv_"));
    assert_eq!(generated.as_uuid().get_version_num(), 7);
    assert_eq!(
        generated
            .to_string()
            .parse::<MailboxReservationId>()
            .unwrap(),
        generated
    );
}

#[test]
fn full_bodies_are_preserved_and_thread_work_does_not_become_mailbox_commands() {
    for body in ["a".repeat(65536), "🙂".repeat(16384), "\u{1}".repeat(65536)] {
        let mut value = wire();
        value["input"]["body"] = json!(body);
        let command: MailboxCommandData = serde_json::from_value(value).unwrap();
        assert_eq!(command.as_parts().input.as_parts().body.as_str(), body);
        assert!(
            serde_json::from_value::<crate::WorkItem>(serde_json::to_value(command).unwrap())
                .is_err()
        );
    }
    let legacy = json!({"kind":"contribute","agent_role":"rol_00000000-0000-7000-8000-000000000004","subject":"subject","objective":"objective","reservation":null,"reservation_reason":null,"allow_possible_duplicate":false});
    let work: crate::WorkItem = serde_json::from_value(legacy.clone()).unwrap();
    assert_eq!(serde_json::to_value(work).unwrap(), legacy);
    assert!(serde_json::from_value::<MailboxCommandData>(legacy).is_err());
    let mut private = wire();
    private["input"]["body"] = json!("private-full-command-marker");
    let command: MailboxCommandData = serde_json::from_value(private).unwrap();
    assert!(!format!("{command:?}").contains("private-full-command-marker"));
}
