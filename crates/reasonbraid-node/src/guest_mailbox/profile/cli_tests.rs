use super::*;
use crate::{decode_mailbox_answer_frames, GuestMailboxAnswer, MAX_MAILBOX_RUN_JSON_BYTES};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::process::{Command, Stdio};

#[cfg(test)]
#[test]
fn full_mailbox_cli_projection_crosses_independent_reader_with_fixed_capacity_and_named_results() {
    let fixture =
        reasonbraid_core::fixture::Fixture::create("mailbox-cli-projection", "independent-reader")
            .unwrap();
    let scope = "mailbox_cli_scope";
    let source = 7;
    let cases = [
        "\u{1}".repeat(65536),
        "a".to_owned() + &"🙂".repeat(16383) + "xxx",
        String::new(),
        "a\0b".to_owned(),
        "\u{1}".repeat(65537),
    ];
    let capacities = format!("{MAX_MAILBOX_RUN_JSON_BYTES},{MAX_MAILBOX_BODY_BYTES},{MAX_MAILBOX_CLI_CAPTURE_BYTES},{MAILBOX_CLI_OTHER_BYTES}");
    for (index, text) in cases.iter().enumerate() {
        let events = [
            json!({"type":"thread.started","thread_id":"original-data"}),
            json!({"type":"turn.started"}),
            json!({"type":"item.completed","item":{"id":"final","type":"agent_message","text":text}}),
            json!({"type":"turn.completed","usage":{"input_tokens":999}}),
        ];
        let mut stdout = b"boot observations\nRB_CODEX_JSON_BEGIN\n".to_vec();
        for event in events {
            stdout.extend(serde_json::to_vec(&event).unwrap());
            stdout.push(b'\n');
        }
        stdout.extend(b"RB_CODEX_JSON_END\nother observations\n");
        // Actual first case sits exactly on the combined finite capture cut.
        let stderr = if index == 0 {
            assert!(stdout.len() > 65536);
            vec![b'x'; MAX_MAILBOX_CLI_CAPTURE_BYTES - stdout.len()]
        } else {
            vec![]
        };
        assert!(stdout.len() + stderr.len() <= MAX_MAILBOX_CLI_CAPTURE_BYTES);
        let data = GuestMailboxAnswer::from_bytes(text.as_bytes());
        let expected = match &data {
            GuestMailboxAnswer::Answer(_) => format!("{:x}", Sha256::digest(text.as_bytes())),
            GuestMailboxAnswer::Nonpublishable(reason) => serde_json::to_value(reason)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string(),
        };
        let stdout_path = fixture.join(format!("stdout-{index}.bin"));
        let stderr_path = fixture.join(format!("stderr-{index}.bin"));
        std::fs::write(&stdout_path, stdout).unwrap();
        std::fs::write(&stderr_path, stderr).unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let relative_stderr = stderr_path.strip_prefix(&root).unwrap().to_str().unwrap();
        let output = Command::new("python3")
            .current_dir(&root)
            .args([
                "-B",
                "-c",
                r#"
import sys
sys.path.insert(0,'scripts')
sys.path.insert(0,'scripts/tests')
from harness_mailbox_answer import MAX_CAPTURE_BYTES
from test_harness_mailbox_answer import cross_cli_answer
stdout=sys.stdin.buffer.read(MAX_CAPTURE_BYTES+1)
with open(sys.argv[1],'rb') as source_file:
    stderr=source_file.read(MAX_CAPTURE_BYTES+1)
sys.stdout.buffer.write(cross_cli_answer(sys.argv[2],int(sys.argv[3]),stdout,stderr,
    sys.argv[4],tuple(map(int,sys.argv[5].split(',')))))
"#,
                relative_stderr,
                scope,
                &source.to_string(),
                &expected,
                &capacities,
            ])
            .stdin(Stdio::from(std::fs::File::open(stdout_path).unwrap()))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "independent CLI control failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stderr.is_empty());
        assert_eq!(
            decode_mailbox_answer_frames(scope, source, &output.stdout).unwrap(),
            data
        );
    }
    println!("mailbox CLI DATA witness: actual Rust full escaped/Unicode JSON -> independent Python strict projection/records -> Rust; fixed413136 input/65536 answer/524288 combined capture/131072 other, exact capture first case and empty/NUL/overlimit named results. Five control children joined. No actual CLI/VM/result/source/current permission/producer/completion/usage/accounting proof");
}
