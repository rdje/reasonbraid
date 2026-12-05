//! Structural byte witness, deliberately not a valid history/host proof.
use super::*;
use reasonbraid_core::{
    MailboxHandlingState, MailboxReservationId, MailboxResources, MailboxUsage, ProviderAttemptId,
};
use serde_json::Value;

pub(crate) fn check_bound() {
    let last = "+262142-12-31T23:59:59.999999999Z";
    let at: UtcTimestamp = last.parse().expect("maximum mailbox UTC date");
    let resources = MailboxResources {
        calls: u64::MAX,
        input_tokens: u64::MAX,
        output_tokens: u64::MAX,
        wall_clock_seconds: u64::MAX,
    };
    let reference = || MailboxMessageRef::new("\u{1}".repeat(MAX_MAILBOX_REFERENCE_BYTES)).unwrap();
    let snapshot = inspection::Snapshot {
        command_id: MailboxCommandId::new(),
        request_id: RequestId::new(),
        input_message_id: reference(),
        reservation_id: MailboxReservationId::new(),
        issuing_lease_epoch: i64::MAX,
        issued_at: at,
        expires_at: at,
        held: resources,
        state: MailboxHandlingState::ClosedNoReply {
            reason: MailboxNoReplyReason::ReplyQuotaUnavailable,
        },
        exposed_at: at,
        received_at: Some(at),
        closed_at: Some(at),
        attempt_id: Some(ProviderAttemptId::new()),
        reported_usage: Some(MailboxUsage {
            calls: Some(u64::MAX),
            input_tokens: Some(u64::MAX),
            output_tokens: Some(u64::MAX),
            wall_clock_seconds: Some(u64::MAX),
        }),
        charged_dimensions: Some(resources),
        input_acknowledged_at: Some(at),
        report_receipt: Some(inspection::ReportReceipt {
            event_id: EventId::new(),
            accepted_lease_epoch: i64::MAX,
            channel_version: 9,
            accepted_at: at,
            reply_message_id: Some(reference()),
        }),
        correction_receipt: Some(inspection::CorrectionReceipt {
            correction_id: EventId::new(),
            reply_message_id: reference(),
            recorded_at: at,
        }),
    };
    let bytes = encode(ResultData::Inspection {
        snapshot: Box::new(snapshot),
    })
    .unwrap();
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(value["result"]["snapshot"]["issued_at"], last);
    fn shape(value: &Value, fields: &mut usize, objects: &mut usize) {
        match value {
            Value::Object(map) => {
                *objects += 1;
                *fields += map.len();
                for (key, value) in map {
                    assert!(key.len() <= 32);
                    assert!(![
                        "body",
                        "saved_answer",
                        "report_json",
                        "token",
                        "fencing_token",
                        "permission",
                        "execution_owner"
                    ]
                    .contains(&key.as_str()));
                    shape(value, fields, objects);
                }
            }
            Value::Array(_) => panic!("metadata has no variable collection"),
            _ => (),
        }
    }
    let (mut fields, mut objects) = (0, 0);
    shape(&value, &mut fields, &mut objects);
    assert!(fields <= 64 && objects <= 16);
    let fixed = bytes.len() - 6 * 3 * MAX_MAILBOX_REFERENCE_BYTES;
    assert!(fixed <= 4096);
    assert_eq!(MAX_JSON_BYTES, 22528);
    let book = include_str!("../../../../../../docs/book/src/messages.md");
    let row = book
        .lines()
        .find(|line| line.contains("| Complete metadata response |"))
        .unwrap();
    assert_eq!(
        row.split('|')
            .nth(2)
            .unwrap()
            .trim()
            .parse::<usize>()
            .unwrap(),
        MAX_JSON_BYTES
    );
    println!("metadata structural witness: {} fields/{} objects/fixed{} bytes <=4096, three sixfold1024-byte references; cap{}; not actual history/host evidence",fields,objects,fixed,MAX_JSON_BYTES);
    // Independent maximum structural shape, not a valid node identity/history.
    // The actual start converter separately validates the derived node family.
    let bytes = encode(ResultData::StartChecked {
        command_id: MailboxCommandId::new(),
        tenant_id: TenantId::new(),
        recipient_role: AgentRoleId::new(),
        node_id: "\u{1}".repeat(MAX_NODE_BYTES),
        lease_epoch: i64::MAX,
        checked_at: at,
        handle_authorization_id: AuthorizationRecordId::new(),
        send_authorization_id: AuthorizationRecordId::new(),
    })
    .unwrap();
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    let (mut fields, mut objects) = (0, 0);
    shape(&value, &mut fields, &mut objects);
    assert!(fields <= 64 && objects <= 16);
    assert!(bytes.len() <= 4096);
    println!("start-check structural witness: {} fields/{} objects/{} bytes <=4096 including sixfold128-byte node; no references/body/token/owner; cap{} unchanged",fields,objects,bytes.len(),MAX_JSON_BYTES);
}
