//! One fresh original Node execution grant; no provider Dispatch or root release.
use super::*;
use crate::node::host_admission::NodeState;

struct ExecutionAttempt<'worker> {
    worker: &'worker HostGuestWorker,
    armed: bool,
}
impl Drop for ExecutionAttempt<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.worker.close_channel();
        }
    }
}

fn execution_frame(scope: &str) -> io::Result<Vec<u8>> {
    let payload = serde_json::to_vec(&serde_json::json!({
        "protocol": 2, "kind": "execute_guest", "scope_id": scope,
    }))
    .map_err(|_| refused())?;
    if payload.is_empty() || payload.len() > HOST_CONTROL_FRAME_BYTES {
        return Err(refused());
    }
    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

impl HostGuestWorker {
    fn check_execution(&self) -> io::Result<()> {
        let untouched = match &self.mode {
            GuestLaunch::SourceBroker { .. } => {
                !self.call_state.receive_attempted.load(Ordering::SeqCst)
                    && !self.call_state.producer_attempted.load(Ordering::SeqCst)
            }
            GuestLaunch::SerialBroker { .. } | GuestLaunch::SystemTaskBroker { .. } => self
                .serial_calls
                .as_ref()
                .ok_or_else(refused)?
                .untouched()?,
            _ => false,
        };
        if !untouched || self.ready.get().is_none() || self.child.is_none() || self.wait_lost {
            return Err(refused());
        }
        self.check_call_sources()
    }

    async fn check_execution_admission(&self) -> io::Result<()> {
        let turn = self.turn();
        self.prepared()
            .control
            .guard_context_wait(async {
                let state = turn.node.state.read().await;
                if *state != NodeState::Schedulable {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "original guest node is not schedulable",
                    ));
                }
                turn.node
                    .journal
                    .check_admitted_host_startup(&turn.scope, turn.task_command.as_deref())
                    .await
                    .map_err(io::Error::other)?;
                Ok(())
            })
            .await
    }

    /// Claim one execution attempt on this original fixed source/serial broker,
    /// including the separately prepared system Task mode. Provider call and
    /// producer selection remain independent of this VM execution boundary.
    /// No caller command, scope, channel or replacement deadline is accepted.
    /// Fresh canonical startup admission and held sources/time are checked at
    /// this boundary, independently of the earlier child launch. This adds no
    /// call hold, provider Dispatch, completion or root-settlement fact.
    ///
    /// A canceled/failed attempt closes control while this actual root/child
    /// owner remains with the caller. Never retry or infer no peer consumption
    /// from an absent full-send diagnostic. Blocking transport belongs on the
    /// original owning blocking turn thread. Fixed VM coordination is separate.
    pub async fn grant_execution(&self) -> io::Result<()> {
        let mut attempt = ExecutionAttempt {
            worker: self,
            armed: true,
        };
        if self.execution_attempted.swap(true, Ordering::SeqCst) {
            return Err(refused());
        }
        self.check_execution()?;
        self.check_execution_admission().await?;
        // Preparation's full requested-duration predicate belongs before
        // launch. Here preserve the original live work cut without renewal.
        self.check_execution()?;
        let turn = self.turn();
        let frame = if matches!(
            &self.mode,
            GuestLaunch::SerialBroker { .. } | GuestLaunch::SystemTaskBroker { .. }
        ) {
            super::super::serial_wire::execution_frame(&turn.scope.scope_id)?
        } else {
            execution_frame(&turn.scope.scope_id)?
        };
        let cut = self.check_call_time()?;
        publish::publish_frame(self.channel()?, &frame, cut)?;
        if matches!(&self.mode, GuestLaunch::SystemTaskBroker { .. }) {
            // A full send can race revocation or Task replacement. Reinspect
            // original admission before recording the local publication flag.
            // Refusal/cancellation here retains possible peer consumption.
            self.check_execution_admission().await?;
        }
        self.check_execution()?;
        self.execution_published.store(true, Ordering::SeqCst);
        attempt.armed = false;
        Ok(())
    }

    /// Once-claimed state only, including errors/canceled admission futures.
    pub fn execution_grant_attempted(&self) -> bool {
        self.execution_attempted.load(Ordering::SeqCst)
    }

    /// Local full-send diagnostic only; no peer consumption, VM result, provider
    /// permission, known usage or cleanup follows from this flag.
    pub fn execution_grant_published(&self) -> bool {
        self.execution_published.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn original_execution_frame_matches_actual_python_scope_only_parser() {
        // Pure frame data, no manufactured original Node/readiness capability.
        let frame = execution_frame("original-scope").unwrap();
        let payload = &frame[4..];
        assert_eq!(
            u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize,
            payload.len()
        );
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(payload).unwrap(),
            serde_json::json!({"protocol":2,"kind":"execute_guest","scope_id":"original-scope"})
        );
        let mut child = Command::new("python3")
            .current_dir(reasonbraid_core::repository_root().unwrap())
            .args([
                "-I",
                "-B",
                "-S",
                "-c",
                r#"
import sys
from pathlib import Path
sys.path.insert(0,str(Path.cwd()/'scripts'))
from harness_guest_execution_grant import parse_execution_grant
data=sys.stdin.buffer.read(4101)
assert int.from_bytes(data[:4],'big')==len(data)-4
assert parse_execution_grant(data[4:])=='original-scope'
"#,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let sent = child.stdin.take().unwrap().write_all(&frame);
        let output = child.wait_with_output().unwrap();
        sent.unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(execution_frame(&"s".repeat(HOST_CONTROL_FRAME_BYTES)).is_err());
    }
}
