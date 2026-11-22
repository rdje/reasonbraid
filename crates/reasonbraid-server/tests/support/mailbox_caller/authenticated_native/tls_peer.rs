//! Owned fixed TLS fixture process. All observations are diagnostic DATA.
use super::*;
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

pub(super) struct TlsPeer {
    child: Option<Child>,
    input: Option<ChildStdin>,
    output: ChildStdout,
    pending: Vec<u8>,
    lookup: Fixture,
    work: PathBuf,
    port: u16,
}

impl TlsPeer {
    pub(super) fn start(work: &Path, response: &'static str) -> Self {
        assert!(matches!(response, "positive" | "mailbox-ceiling"));
        let lookup = Fixture::create("mailbox-authenticated-tls-lookup", "empty").unwrap();
        let log = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(work.join("tls-stderr.log"))
            .unwrap();
        let mut child = Command::new("python3")
            .args(["-I", "-B", "-S", "-X"])
            .arg(format!("pycache_prefix={}", lookup.path().display()))
            .args([
                "scripts/tests/mailbox_source_tls_fixture.py",
                &relative(work),
                response,
            ])
            .current_dir(reasonbraid_core::repository_root().unwrap())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(log)
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = child.stdout.take().unwrap();
        let mut owner = Self {
            child: Some(child),
            input,
            output,
            pending: Vec::new(),
            lookup,
            work: work.into(),
            port: 0,
        };
        use rustix::fs::{fcntl_getfl, fcntl_setfl, OFlags};
        fcntl_setfl(
            &owner.output,
            fcntl_getfl(&owner.output).unwrap() | OFlags::NONBLOCK,
        )
        .unwrap();
        // The same bounded pipe reader is driven synchronously only at startup,
        // before any Worker exists; no execution depends on this observation.
        let cut = std::time::Instant::now() + Duration::from_secs(15);
        let ready = loop {
            if let Some(value) = owner.read_available().unwrap() {
                break value;
            }
            assert!(std::time::Instant::now() < cut, "bounded TLS startup");
            std::thread::sleep(Duration::from_millis(1));
        };
        assert_eq!(ready["phase"], "ready");
        assert_eq!(
            ready["certificate"],
            relative(&work.join("certificate.pem"))
        );
        owner.port = u16::try_from(ready["port"].as_u64().unwrap()).unwrap();
        assert_ne!(owner.port, 0);
        owner
    }

    pub(super) fn port(&self) -> u16 {
        self.port
    }

    fn read_available(&mut self) -> std::io::Result<Option<Value>> {
        if let Some(index) = self.pending.iter().position(|byte| *byte == b'\n') {
            let line: Vec<_> = self.pending.drain(..=index).collect();
            return serde_json::from_slice(&line)
                .map(Some)
                .map_err(std::io::Error::other);
        }
        let mut bytes = [0; 4096];
        match self.output.read(&mut bytes) {
            Ok(0) => Err(std::io::ErrorKind::UnexpectedEof.into()),
            Ok(count) => {
                self.pending.extend_from_slice(&bytes[..count]);
                if self.pending.len() > 65536 {
                    return Err(std::io::ErrorKind::InvalidData.into());
                }
                Ok(None)
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    async fn read(&mut self) -> Value {
        let cut = tokio::time::Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(value) = self.read_available().unwrap() {
                return value;
            }
            assert!(
                tokio::time::Instant::now() < cut,
                "bounded actual TLS event"
            );
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }

    pub(super) async fn arm(&mut self, request: &[u8]) {
        assert!(
            !request.is_empty()
                && request.len() <= reasonbraid_node::MAX_MAILBOX_SOURCE_REQUEST_BYTES
        );
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(self.work.join("expected-request.json"))
            .unwrap();
        file.write_all(request).unwrap();
        file.sync_all().unwrap();
        let input = self.input.as_mut().unwrap();
        input.write_all(b"A").unwrap();
        input.flush().unwrap();
        assert_eq!(self.read().await, json!({"phase":"armed"}));
    }

    pub(super) async fn arrived(&mut self) {
        assert_eq!(self.read().await, json!({"phase":"post_arrived"}));
    }

    pub(super) fn release(&mut self) {
        drop(self.input.take());
    }

    pub(super) async fn finish(&mut self) -> Value {
        assert!(
            self.input.is_none(),
            "response must be released before joining"
        );
        let stopped = self.read().await;
        let status = loop {
            match self.child.as_mut().unwrap().wait() {
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                result => break result.unwrap(),
            }
        };
        self.child.take();
        assert!(status.success(), "actual TLS child status: {status}");
        assert_eq!(stopped["phase"], "stopped");
        assert_eq!(std::fs::read_dir(self.lookup.path()).unwrap().count(), 0);
        let state = &stopped["state"];
        for field in [
            "threads_consumed",
            "lookup_empty",
            "response_hold_observed",
            "response_hold_released",
        ] {
            assert_eq!(state[field], true, "actual TLS {field}");
        }
        assert_eq!(state["handler_errors"], 0);
        assert_eq!(state["response_hold_timed_out"], false);
        assert_eq!(state["requests"].as_array().unwrap().len(), 1);
        let request = &state["requests"][0];
        assert_eq!(request["tls"], "TLSv1.3");
        assert_eq!(request["method"], "POST");
        for field in [
            "path_matches",
            "host_matches",
            "body_matches",
            "content_type_matches",
            "authorization_matches",
        ] {
            assert_eq!(request[field], true, "actual TLS {field}");
        }
        assert_eq!(request["credential_in_body"], false);
        stopped
    }
}

impl Drop for TlsPeer {
    fn drop(&mut self) {
        drop(self.input.take());
        if let Some(mut child) = self.child.take() {
            while let Err(error) = child.wait() {
                if error.kind() != std::io::ErrorKind::Interrupted {
                    break;
                }
            }
        }
    }
}
