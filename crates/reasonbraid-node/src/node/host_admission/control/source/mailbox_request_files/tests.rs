use super::*;
use crate::GuestMailboxRun;
use chrono::{DateTime, TimeDelta, Utc};
use reasonbraid_core::{fixture::Fixture, MailboxCommandData};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};

const MODEL: &str = "reasonbraid-probe-model";
fn run(body: &str) -> GuestMailboxRun {
    let now: DateTime<Utc> = "2030-01-01T00:00:00Z".parse().unwrap();
    let end = now + TimeDelta::seconds(60);
    let limits = json!({"calls":1,"input_tokens":10,"output_tokens":10,"wall_clock_seconds":60});
    let command:MailboxCommandData=serde_json::from_value(json!({"command_id":"mbc_ffffffff-ffff-7fff-8fff-ffffffffffff",
        "input":{"tenant_id":"ten_ffffffff-ffff-7fff-8fff-ffffffffffff","message_id":"original","sender_role":"rol_ffffffff-ffff-7fff-8fff-fffffffffffe","recipient_role":"rol_ffffffff-ffff-7fff-8fff-ffffffffffff",
            "kind":"question","body":body,"reply_to":null,"created_at":now,"expires_at":end},
        "root":{"root_message_id":"original","input_depth":0,"limits":{"per_attempt":limits,"per_root":limits,"max_reply_depth":1,"max_concurrent":1,"issued_at":now,"expires_at":end}},
        "reservation":{"reservation_id":"mrv_ffffffff-ffff-7fff-8fff-ffffffffffff","held":limits,"issued_at":now,"expires_at":end},
        "policy_version":1,"authorization_id":"authz_ffffffff-ffff-7fff-8fff-ffffffffffff","lease_epoch":7})).unwrap();
    GuestMailboxRun::from_command(&command, end.into()).unwrap()
}
pub(super) fn write(path: &std::path::Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub(super) fn setup() -> (Fixture, String, String, GuestMailboxRun, Vec<u8>) {
    let fixture = Fixture::create("mailbox-request-files", "actual-files").unwrap();
    fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o700)).unwrap();
    for dir in ["attempts", "attempts/call-one"] {
        fs::create_dir(fixture.join(dir)).unwrap();
        fs::set_permissions(fixture.join(dir), fs::Permissions::from_mode(0o700)).unwrap();
    }
    let root = reasonbraid_core::repository_root().unwrap();
    let base = fixture.path().strip_prefix(root).unwrap().to_str().unwrap();
    let attempts = format!("{base}/attempts");
    let work = format!("{attempts}/call-one");
    let run = run("opaque 雪\r\n$(literal)\\0");
    let bytes=serde_json::to_vec(&json!({"model":MODEL,"max_output_tokens":1,"input":[{"role":"user","content":[{"type":"input_text","text":std::str::from_utf8(run.encoded_payload()).unwrap()}]}]})).unwrap();
    write(&fixture.join("attempts/call-one/request.json"), &bytes);
    (fixture, attempts, work, run, bytes)
}
pub(super) fn open(
    attempts: &str,
    work: &str,
    run: &GuestMailboxRun,
    bytes: &[u8],
) -> io::Result<MailboxRequestFiles> {
    MailboxRequestFiles::open(
        attempts,
        work,
        bytes.len() as u64,
        &digest(bytes),
        run,
        MODEL,
        1,
    )
}

#[test]
fn held_mailbox_request_binds_real_private_namespace_bytes_hash_and_whole_run() {
    let (fixture, attempts, work, run, bytes) = setup();
    let held = open(&attempts, &work, &run, &bytes).unwrap();
    held.check().unwrap();
    held.check().unwrap();
    assert_eq!(held.request_bytes(), bytes.len());
    assert!(!fixture.join("credentials").exists());
    println!("mailbox request-file witness: actual held private root/provider-attempts/work/request FDs bind exact extent/SHA/whole mailbox envelope and model/output declaration; repeated named/held checks, no source-root/Call/credential/paid permission from these physical mechanics");
}

#[test]
fn foreign_work_run_extent_digest_and_request_declarations_refuse() {
    let (_fixture, attempts, work, original, bytes) = setup();
    for wrong in [
        attempts.clone(),
        format!("{attempts}-other/call-one"),
        "target/foreign/call-one".into(),
    ] {
        assert!(open(&attempts, &wrong, &original, &bytes).is_err());
    }
    assert!(open(&attempts, &work, &run("different whole original"), &bytes).is_err());
    for (extent, hash, model, tokens) in [
        (0, digest(&bytes), MODEL, 1),
        (bytes.len() as u64 + 1, digest(&bytes), MODEL, 1),
        (bytes.len() as u64, "0".repeat(64), MODEL, 1),
        (bytes.len() as u64, digest(&bytes), "foreign-model", 1),
        (bytes.len() as u64, digest(&bytes), MODEL, 2),
        (bytes.len() as u64, digest(&bytes), MODEL, 0),
    ] {
        assert!(MailboxRequestFiles::open(
            &attempts, &work, extent, &hash, &original, model, tokens
        )
        .is_err());
    }
}

#[test]
fn named_file_and_parent_replacement_or_byte_edit_cannot_replace_actual_guards() {
    for case in [
        "file_replace",
        "file_edit",
        "work_replace",
        "attempts_replace",
    ] {
        let (fixture, attempts, work, run, bytes) = setup();
        let held = open(&attempts, &work, &run, &bytes).unwrap();
        let path = fixture.join("attempts/call-one/request.json");
        match case {
            "file_replace" => {
                fs::rename(&path, fixture.join("old.json")).unwrap();
                write(&path, &bytes);
            }
            "file_edit" => {
                let mut edited = bytes.clone();
                edited.push(b' ');
                write(&path, &edited);
            }
            "work_replace" => {
                fs::rename(
                    fixture.join("attempts/call-one"),
                    fixture.join("attempts/old-work"),
                )
                .unwrap();
                fs::create_dir(fixture.join("attempts/call-one")).unwrap();
                fs::set_permissions(
                    fixture.join("attempts/call-one"),
                    fs::Permissions::from_mode(0o700),
                )
                .unwrap();
                write(&path, &bytes);
            }
            _ => {
                fs::rename(fixture.join("attempts"), fixture.join("old-attempts")).unwrap();
                fs::create_dir(fixture.join("attempts")).unwrap();
                fs::set_permissions(fixture.join("attempts"), fs::Permissions::from_mode(0o700))
                    .unwrap();
                fs::create_dir(fixture.join("attempts/call-one")).unwrap();
                fs::set_permissions(
                    fixture.join("attempts/call-one"),
                    fs::Permissions::from_mode(0o700),
                )
                .unwrap();
                write(&path, &bytes);
            }
        }
        assert!(held.check().is_err(), "{case}");
    }
}

#[test]
fn unsafe_private_namespace_names_links_types_and_modes_refuse() {
    for case in [
        "file_symlink",
        "hardlink",
        "file_mode",
        "work_mode",
        "attempts_mode",
        "work_symlink",
        "nested_git",
        "fifo",
    ] {
        let (fixture, attempts, work, run, bytes) = setup();
        let path = fixture.join("attempts/call-one/request.json");
        match case {
            "file_symlink" => {
                fs::rename(&path, fixture.join("original.json")).unwrap();
                symlink("../../original.json", &path).unwrap();
            }
            "hardlink" => fs::hard_link(&path, fixture.join("alias.json")).unwrap(),
            "file_mode" => fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap(),
            "work_mode" => fs::set_permissions(
                fixture.join("attempts/call-one"),
                fs::Permissions::from_mode(0o755),
            )
            .unwrap(),
            "attempts_mode" => {
                fs::set_permissions(fixture.join("attempts"), fs::Permissions::from_mode(0o755))
                    .unwrap()
            }
            "work_symlink" => {
                fs::rename(
                    fixture.join("attempts/call-one"),
                    fixture.join("attempts/original"),
                )
                .unwrap();
                symlink("original", fixture.join("attempts/call-one")).unwrap();
            }
            "nested_git" => {
                fs::write(
                    fixture.join("attempts/call-one/.git"),
                    b"boundary presence only",
                )
                .unwrap();
            }
            _ => {
                fs::remove_file(&path).unwrap();
                assert!(std::process::Command::new("mkfifo")
                    .args(["-m", "600"])
                    .arg(&path)
                    .status()
                    .unwrap()
                    .success());
            }
        }
        assert!(open(&attempts, &work, &run, &bytes).is_err(), "{case}");
    }
}

#[test]
fn exact_two_mib_request_accepts_and_larger_or_changed_metadata_refuses() {
    let (fixture, attempts, work, original, mut bytes) = setup();
    bytes.resize(crate::MAX_MAILBOX_SOURCE_REQUEST_BYTES, b' ');
    write(&fixture.join("attempts/call-one/request.json"), &bytes);
    let held = open(&attempts, &work, &original, &bytes).unwrap();
    held.check().unwrap();
    assert_eq!(held.request_bytes(), 2 * 1024 * 1024);
    bytes.push(b' ');
    write(&fixture.join("attempts/call-one/request.json"), &bytes);
    assert!(open(&attempts, &work, &original, &bytes).is_err());
    let (fixture, attempts, work, original, bytes) = setup();
    let text = String::from_utf8(bytes).unwrap();
    let duplicated = text.replace(
        "\"max_output_tokens\":1",
        "\"max_output_tokens\":1,\"max_output_tokens\":1",
    );
    assert_ne!(
        duplicated, text,
        "actual duplicate injection target required"
    );
    write(
        &fixture.join("attempts/call-one/request.json"),
        duplicated.as_bytes(),
    );
    assert!(open(&attempts, &work, &original, duplicated.as_bytes()).is_err());
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    let previous = value["input"][0]["content"][0]["text"].as_str().unwrap();
    let input = previous.replace("\"lease_epoch\":7", "\"lease_epoch\":8");
    assert_ne!(
        input, previous,
        "actual original metadata mutation required"
    );
    value["input"][0]["content"][0]["text"] = json!(input);
    let changed = serde_json::to_vec(&value).unwrap();
    write(&fixture.join("attempts/call-one/request.json"), &changed);
    assert!(open(&attempts, &work, &original, &changed).is_err());
}

#[test]
fn validated_provider_body_uses_actual_current_request_before_any_later_key_gate() {
    for fault in 0..4 {
        let (fixture, attempts, work, run, bytes) = setup();
        let mut body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        body["stream"] = json!(true);
        body["store"] = json!(false);
        match fault {
            1 => {
                body.as_object_mut().unwrap().remove("stream").unwrap();
            }
            2 => {
                body["previous_response_id"] = json!("remote-reference");
            }
            3 => {
                body["tools"] = json!([{"type":"web_search"}]);
            }
            _ => {}
        }
        let bytes = serde_json::to_vec(&body).unwrap();
        let path = fixture.join("attempts/call-one/request.json");
        write(&path, &bytes);
        // Association alone accepts exact original bytes/model/output. The next
        // complete provider gate independently rejects malformed/remote fields.
        let held = open(&attempts, &work, &run, &bytes).unwrap();
        let validated = held.validate_provider_body(&run, MODEL, 1);
        if fault == 0 {
            let validated = validated.unwrap();
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&validated).unwrap(),
                body
            );
            fs::rename(&path, fixture.join("original-provider-request.json")).unwrap();
            write(&path, &bytes);
            assert!(held.validate_provider_body(&run, MODEL, 1).is_err());
        } else {
            assert!(validated.is_err(), "typed provider case{fault}");
        }
        assert!(!fixture.join("unopened.key").exists());
    }
    println!("mailbox typed-provider file witness: complete validation uses actual current original request guard, same bytes/run/model/output; partial association cannot bypass full schema and equal replacement refuses, no Call/key/paid permission");
}
