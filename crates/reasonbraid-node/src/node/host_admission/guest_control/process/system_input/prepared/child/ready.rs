//! Strict system Ready2 DATA from this original held child's sole control.
use super::*;
use crate::node::host_admission::control::HOST_CONTROL_FRAME_BYTES;

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuestSystemSourceReady {
    protocol: u8,
    kind: ReadyKind,
    scope_id: String,
    call_id: String,
    request_bytes: u64,
    output_tokens: u64,
    response_bytes: u64,
}
#[derive(Debug, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum ReadyKind {
    SystemReady,
}
impl GuestSystemSourceReady {
    pub fn scope_id(&self) -> &str {
        &self.scope_id
    }
    pub fn call_id(&self) -> &str {
        &self.call_id
    }
    pub fn request_bytes(&self) -> u64 {
        self.request_bytes
    }
    pub fn output_tokens(&self) -> u64 {
        self.output_tokens
    }
    pub fn response_bytes(&self) -> u64 {
        self.response_bytes
    }
}

fn parse_ready_data(
    bytes: &[u8],
    offer: &GuestSystemCallOffer,
    hold: &HostCallHold,
) -> io::Result<GuestSystemSourceReady> {
    let ready: GuestSystemSourceReady = serde_json::from_slice(bytes).map_err(|_| refused())?;
    ready.check(offer, hold)?;
    Ok(ready)
}
impl GuestSystemSourceReady {
    // Shared pure DATA checks, never original readiness/call ownership.
    pub(super) fn check(
        &self,
        offer: &GuestSystemCallOffer,
        hold: &HostCallHold,
    ) -> io::Result<()> {
        if self.protocol != 2
            || self.kind != ReadyKind::SystemReady
            || self.scope_id != hold.scope_id
            || offer.scope_id() != hold.scope_id
            || self.call_id != hold.call_id
            || self.request_bytes == 0
            || self.request_bytes != offer.request_bytes()
            || self.request_bytes > hold.maximum.request_bytes()
            || self.output_tokens == 0
            || self.output_tokens != offer.output_tokens()
            || Some(self.output_tokens) > hold.maximum.dimensions().output_tokens
            || self.response_bytes == 0
            || self.response_bytes > hold.maximum.response_bytes()
        {
            return Err(refused());
        }
        Ok(())
    }
}
impl GuestSystemSourceWorker<'_> {
    /// Claim once before I/O; validate the actual original scope/call/offer and
    /// held maximum before storing DATA. Any refusal closes both controls while
    /// retaining child/input custody. No Dispatch or provider authority follows.
    pub fn receive_ready(&mut self) -> io::Result<&GuestSystemSourceReady> {
        let prior = std::mem::replace(&mut self.ready_attempted, true);
        let result = (|| {
            if prior || self.child.is_none() || self.wait_lost {
                return Err(refused());
            }
            self.check_live()?;
            let channel = self.channel.as_ref().ok_or_else(refused)?;
            let mut prefix = [0; 4];
            channel.read_startup(&mut prefix, self.ready_cut)?;
            let length = u32::from_be_bytes(prefix) as usize;
            if !(1..=HOST_CONTROL_FRAME_BYTES).contains(&length) {
                return Err(refused());
            }
            let mut bytes = vec![0; length];
            channel.read_startup(&mut bytes, self.ready_cut)?;
            self.check_live()?;
            let p = self.prepared();
            let ready = parse_ready_data(&bytes, p.input.offer, p.hold())?;
            self.check_live()?;
            Ok(ready)
        })();
        match result {
            Ok(ready) => Ok(self.ready.insert(ready)),
            Err(error) => {
                self.close();
                Err(error)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn system_source_ready_data_refuses_fixture_fields_labels_and_extents() {
        // Pure typed DATA cannot manufacture the original child/control owner.
        let maximum = crate::HostBudgetLimits::new(
            reasonbraid_core::BudgetDimensions {
                calls: Some(1),
                input_tokens: Some(256),
                output_tokens: Some(64),
                wall_clock_seconds: Some(3),
            },
            128,
            1024,
        )
        .unwrap();
        let policy =
            HostGuestSystemCallPolicy::new("target/private/provider.json", maximum, 2000).unwrap();
        let offer=policy.parse_call_offer("original-scope",1,&serde_json::to_vec(&json!({
            "protocol":3,"kind":"guest_call","scope_id":"original-scope","sequence":1,
            "work":"target/private/call-1","request_bytes":128,"output_tokens":64,"request_sha256":"a".repeat(64),
        })).unwrap()).unwrap();
        let hold = HostCallHold {
            scope_id: "original-scope".into(),
            call_id: "original-call".into(),
            maximum,
        };
        let row = json!({"protocol":2,"kind":"system_ready","scope_id":"original-scope",
            "call_id":"original-call","request_bytes":128,"output_tokens":64,"response_bytes":1024});
        let encoded = serde_json::to_vec(&row).unwrap();
        let ready = parse_ready_data(&encoded, &offer, &hold).unwrap();
        assert_eq!(ready.request_bytes(), 128);
        assert_eq!(ready.output_tokens(), 64);
        assert_eq!(ready.response_bytes(), 1024);
        for (field, value) in [
            ("protocol", json!(1)),
            ("protocol", json!(true)),
            ("kind", json!("ready")),
            ("scope_id", json!("foreign")),
            ("call_id", json!("foreign")),
            ("request_bytes", json!(0)),
            ("request_bytes", json!(127)),
            ("request_bytes", json!(129)),
            ("request_bytes", json!(128.0)),
            ("output_tokens", json!(0)),
            ("output_tokens", json!(63)),
            ("response_bytes", json!(0)),
            ("response_bytes", json!(1025)),
            ("port", json!(12345)),
        ] {
            let mut changed = row.clone();
            changed[field] = value;
            assert!(
                parse_ready_data(&serde_json::to_vec(&changed).unwrap(), &offer, &hold).is_err(),
                "{field}"
            );
        }
        let duplicate = format!(
            "{},\"kind\":\"system_ready\"}}",
            std::str::from_utf8(&encoded[..encoded.len() - 1]).unwrap()
        );
        assert!(parse_ready_data(duplicate.as_bytes(), &offer, &hold).is_err());
    }
}
