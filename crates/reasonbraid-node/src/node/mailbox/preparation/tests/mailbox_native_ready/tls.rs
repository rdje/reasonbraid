//! Owned diagnostic TLS child; bytes/port/state are DATA, never source authority.
use super::*;
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

pub(super) struct TlsFixture {
    child: Option<Child>,
    input: Option<ChildStdin>,
    output: ChildStdout,
    pending: Vec<u8>,
    lookup: reasonbraid_core::fixture::Fixture,
    work: std::path::PathBuf,
    port: u16,
    response_kind: &'static str,
}
impl TlsFixture {
    pub(super) fn start(work: &Path) -> Self {
        Self::start_with_response(work, "positive")
    }
    pub(super) fn start_with_response(work: &Path, response_kind: &'static str) -> Self {
        let root = reasonbraid_core::repository_root().unwrap();
        let lookup =
            reasonbraid_core::fixture::Fixture::create("mailbox-tls-python-lookup", "empty")
                .unwrap();
        let stderr = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(work.join("tls-fixture-stderr.log"))
            .unwrap();
        let mut child = Command::new("python3")
            .args(["-I", "-B", "-S", "-X"])
            .arg(format!("pycache_prefix={}", lookup.path().display()))
            .args([
                "scripts/tests/mailbox_source_tls_fixture.py",
                &relative(work),
                response_kind,
            ])
            .current_dir(&root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(stderr)
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = child.stdout.take().unwrap();
        // Retain exact Child/lookup before any fallible read or descriptor setup.
        let mut fixture = Self {
            child: Some(child),
            input,
            output,
            pending: Vec::new(),
            lookup,
            work: work.to_path_buf(),
            port: 0,
            response_kind,
        };
        use rustix::fs::{fcntl_getfl, fcntl_setfl, OFlags};
        fcntl_setfl(
            &fixture.output,
            fcntl_getfl(&fixture.output).unwrap() | OFlags::NONBLOCK,
        )
        .unwrap();
        let ready = fixture.read().unwrap();
        assert_eq!(
            ready["phase"], "ready",
            "owned TLS fixture startup: {ready}"
        );
        assert_eq!(
            ready["certificate"],
            relative(&work.join("certificate.pem"))
        );
        fixture.port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
        assert_ne!(fixture.port, 0);
        fixture
    }
    pub(super) fn port(&self) -> u16 {
        self.port
    }
    pub(super) fn response_data(&self) -> (u64, String) {
        use sha2::{Digest, Sha256};
        let packet = std::fs::read(self.work.join("fixture-response.raw")).unwrap();
        assert!(!packet.is_empty() && packet.len() <= 2 * 1024 * 1024);
        (
            packet.len() as u64,
            format!("{:x}", Sha256::digest(&packet)),
        )
    }
    pub(super) fn expected_usage(&self) -> (u64, Option<u64>, Option<u64>) {
        match self.response_kind {
            "usage-unknown" | "usage-absent" => (1, None, None),
            "usage-zero" => (1, Some(0), Some(0)),
            "usage-over-input" => (1, Some(11), Some(1)),
            "usage-over-output" => (1, Some(1), Some(2049)),
            _ => (1, Some(1), Some(1)),
        }
    }
    pub(super) fn assert_partial_source_trace(&self) {
        let attempts: Vec<_> = std::fs::read_dir(self.work.join("provider-attempts"))
            .unwrap()
            .map(|item| item.unwrap().path())
            .collect();
        assert_eq!(attempts.len(), 1);
        let log = std::fs::read(attempts[0].join("source-error.log")).unwrap();
        assert!(log.len() <= 2 * 1024 * 1024);
        assert!(String::from_utf8(log)
            .unwrap()
            .contains("protected provider response refused"));
    }
    pub(super) fn expect_request(&self, raw: &[u8]) {
        self.write_expectation("expected-request.json", raw);
    }
    fn write_expectation(&self, name: &str, raw: &[u8]) {
        assert!(!raw.is_empty() && raw.len() <= 2 * 1024 * 1024);
        let mut expected = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(self.work.join(name))
            .unwrap();
        expected.write_all(raw).unwrap();
        expected.sync_all().unwrap();
    }
    pub(super) fn expect_ordered_request(&self, sequence: u64, raw: &[u8]) {
        assert!(matches!(
            self.response_kind,
            "ordered-two" | "ordered-two-usage-absent"
        ));
        assert!((1..=2).contains(&sequence));
        self.write_expectation(&format!("expected-request-{sequence}.json"), raw);
    }
    pub(super) fn arm_ordered(&mut self, sequence: u64) {
        let input = self.input.as_mut().unwrap();
        input.write_all(b"A").unwrap();
        input.flush().unwrap();
        assert_eq!(
            self.read().unwrap(),
            json!({"phase":"armed","sequence":sequence})
        );
    }
    pub(super) fn post_arrived_ordered(&mut self, sequence: u64) {
        assert_eq!(
            self.read().unwrap(),
            json!({"phase":"post_arrived","sequence":sequence})
        );
    }
    /// Observe the same owned nonblocking pipe while a normal tick is polled.
    /// This is fixture DATA only; it creates no Native execution/source owner.
    pub(super) async fn post_arrived_ordered_async(&mut self, sequence: u64) {
        let cut = std::time::Instant::now() + Duration::from_secs(15);
        let event = loop {
            if let Some(index) = self.pending.iter().position(|byte| *byte == b'\n') {
                let line: Vec<_> = self.pending.drain(..=index).collect();
                break serde_json::from_slice::<Value>(&line).unwrap();
            }
            assert!(
                std::time::Instant::now() < cut,
                "original TLS event deadline"
            );
            let mut bytes = [0; 4096];
            match self.output.read(&mut bytes) {
                Ok(0) => panic!("original TLS fixture EOF before arrival"),
                Ok(count) => {
                    self.pending.extend_from_slice(&bytes[..count]);
                    assert!(self.pending.len() <= 65536);
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
                Err(error) => panic!("original TLS fixture event: {error}"),
            }
        };
        assert_eq!(event, json!({"phase":"post_arrived","sequence":sequence}));
    }
    pub(super) fn release_ordered_first(&mut self) {
        let input = self.input.as_mut().unwrap();
        input.write_all(b"R").unwrap();
        input.flush().unwrap();
        assert_eq!(
            self.read().unwrap(),
            json!({"phase":"released","sequence":1})
        );
    }
    pub(super) fn arm(&mut self) {
        let input = self.input.as_mut().unwrap();
        input.write_all(b"A").unwrap();
        input.flush().unwrap();
        assert_eq!(self.read().unwrap(), json!({"phase":"armed"}));
    }
    pub(super) fn post_arrived(&mut self) {
        assert_eq!(self.read().unwrap(), json!({"phase":"post_arrived"}));
    }
    fn read(&mut self) -> std::io::Result<Value> {
        let cut = std::time::Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(index) = self.pending.iter().position(|byte| *byte == b'\n') {
                let line: Vec<_> = self.pending.drain(..=index).collect();
                return serde_json::from_slice(&line).map_err(std::io::Error::other);
            }
            if std::time::Instant::now() >= cut {
                return Err(std::io::Error::from(std::io::ErrorKind::TimedOut));
            }
            let mut bytes = [0; 4096];
            match self.output.read(&mut bytes) {
                Ok(0) => return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof)),
                Ok(count) => {
                    self.pending.extend_from_slice(&bytes[..count]);
                    if self.pending.len() > 65536 {
                        return Err(std::io::Error::from(std::io::ErrorKind::InvalidData));
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(1))
                }
                Err(error) => return Err(error),
            }
        }
    }
    pub(super) fn finish(&mut self) -> std::io::Result<Value> {
        drop(self.input.take());
        let stopped = self.read();
        let status = self
            .wait()?
            .ok_or_else(|| std::io::Error::other("actual TLS child already consumed"))?;
        if !status.success() {
            return Err(std::io::Error::other(format!(
                "owned TLS fixture status={status}, observation={stopped:?}"
            )));
        }
        if std::fs::read_dir(self.lookup.path())?.count() != 0 {
            return Err(std::io::Error::from(std::io::ErrorKind::InvalidData));
        }
        stopped
    }
    fn wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        let Some(mut child) = self.child.take() else {
            return Ok(None);
        };
        loop {
            match child.wait() {
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                result => return result.map(Some),
            }
        }
    }
}
impl Drop for TlsFixture {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.wait();
        // Fields (and the exclusive lookup guard) retire only after the wait.
    }
}

pub(super) fn assert_stopped(stopped: &Value) {
    assert_eq!(stopped["phase"], "stopped");
    let state = &stopped["state"];
    for field in [
        "response_hold_observed",
        "response_hold_released",
        "threads_consumed",
        "lookup_empty",
    ] {
        assert_eq!(state[field], true, "actual TLS {field}");
    }
    assert_eq!(state["response_hold_timed_out"], false);
    assert_eq!(state["handler_errors"], 0);
    assert_eq!(state["requests"].as_array().unwrap().len(), 1);
    let request = &state["requests"][0];
    assert_eq!(request["method"], "POST");
    assert_eq!(request["tls"], "TLSv1.3");
    for field in [
        "path_matches",
        "host_matches",
        "body_matches",
        "content_type_matches",
        "authorization_matches",
    ] {
        assert_eq!(request[field], true, "actual TLS request {field}");
    }
    assert_eq!(request["credential_in_body"], false);
    println!("mailbox original TLS witness: exact actual full VM request/auth/host/path/body over TLS1.3; response hold observed, fixture EOF release/native child/thread cleanup; responses_written={}, post_http_disconnects={}; this fixture observation grants no original response/answer/usage/refund qualification",state["responses_written"],state["post_http_disconnects"]);
}
