use super::*;
use reasonbraid_adapter::RunRequest;
use reasonbraid_core::fixture::Fixture;
use serde_json::json;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};

fn task_run(objective: &str) -> GuestTaskRun {
    GuestTaskRun::try_from(&RunRequest {
        payload: json!({"kind":"guest_task","profile":"darwin_arm64_serial_task","version":1,
            "work":{"kind":"contribute","agent_role":"role","subject":"subject","objective":objective}}),
        deadline: Some("2026-10-01T00:00:00Z".parse().unwrap()),
        budget_hint: None,
    }).unwrap()
}

fn setup() -> (Fixture, File, GuestTaskRun, Vec<u8>) {
    let fixture = Fixture::create("task-request-tests", "protected-request").unwrap();
    fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let work = File::open(fixture.path()).unwrap();
    let task = task_run("opaque 雪\n$(literal)\0");
    let bytes = serde_json::to_vec(&json!({"input":[{"role":"user","content":[
        {"type":"input_text","text":std::str::from_utf8(task.encoded_payload()).unwrap()}
    ]}]}))
    .unwrap();
    private_write(&fixture.join(NAME), &bytes);
    (fixture, work, task, bytes)
}

fn private_write(path: &std::path::Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn original_private_request_checks_extent_hash_task_and_repeatable_held_reads() {
    let (_fixture, work, task, bytes) = setup();
    let held =
        TaskRequest::open(&work, bytes.len() as u64, MAX_BYTES, &digest(&bytes), &task).unwrap();
    assert_eq!(held.held.bytes, bytes);
    held.check(&work).unwrap();
    held.check(&work).unwrap();
}

#[test]
fn mismatched_original_call_policy_digest_and_task_refuse() {
    let (_fixture, work, task, bytes) = setup();
    for (extent, maximum, hash) in [
        (0, MAX_BYTES, digest(&bytes)),
        (bytes.len() as u64 - 1, MAX_BYTES, digest(&bytes)),
        (bytes.len() as u64 + 1, MAX_BYTES, digest(&bytes)),
        (bytes.len() as u64, bytes.len() as u64 - 1, digest(&bytes)),
        (MAX_BYTES + 1, MAX_BYTES + 1, digest(&bytes)),
        (bytes.len() as u64, MAX_BYTES, "0".repeat(64)),
    ] {
        assert!(TaskRequest::open(&work, extent, maximum, &hash, &task).is_err());
    }
    // Valid exact request hash/extent still cannot substitute another task.
    assert!(TaskRequest::open(
        &work,
        bytes.len() as u64,
        MAX_BYTES,
        &digest(&bytes),
        &task_run("changed task")
    )
    .is_err());
}

#[test]
fn equal_bytes_replacement_and_same_inode_edit_cannot_replace_held_request() {
    for replace in [false, true] {
        let (fixture, work, task, bytes) = setup();
        let held = TaskRequest::open(&work, bytes.len() as u64, MAX_BYTES, &digest(&bytes), &task)
            .unwrap();
        if replace {
            fs::rename(fixture.join(NAME), fixture.join("original.json")).unwrap();
            private_write(&fixture.join(NAME), &bytes);
        } else {
            let mut changed = bytes.clone();
            changed[0] = b' ';
            private_write(&fixture.join(NAME), &changed);
        }
        assert!(held.check(&work).is_err());
    }
}

#[test]
fn symlink_hardlink_permissions_fifo_and_extents_refuse_without_following() {
    for case in [
        "symlink",
        "hardlink",
        "permissions",
        "fifo",
        "empty",
        "oversized",
        "directory",
    ] {
        let (fixture, work, task, bytes) = setup();
        let path = fixture.join(NAME);
        match case {
            "symlink" => {
                fs::rename(&path, fixture.join("original.json")).unwrap();
                symlink("original.json", &path).unwrap();
            }
            "hardlink" => fs::hard_link(&path, fixture.join("alias.json")).unwrap(),
            "permissions" => fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap(),
            "fifo" => {
                fs::remove_file(&path).unwrap();
                assert!(std::process::Command::new("mkfifo")
                    .args(["-m", "600"])
                    .arg(&path)
                    .status()
                    .unwrap()
                    .success());
            }
            "empty" => private_write(&path, &[]),
            "oversized" => private_write(&path, &vec![b' '; MAX_BYTES as usize + 1]),
            _ => {
                fs::remove_file(&path).unwrap();
                fs::create_dir(&path).unwrap();
            }
        }
        assert!(
            TaskRequest::open(&work, bytes.len() as u64, MAX_BYTES, &digest(&bytes), &task)
                .is_err(),
            "{case}"
        );
    }
}
