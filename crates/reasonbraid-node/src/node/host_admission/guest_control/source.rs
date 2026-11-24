//! Fixed entrypoint preparation only; imported code is not authenticated here.
use std::io;

use super::HostGuestConfig;
use crate::node::host_admission::control::WorkerSource;

/// Original held fixed guest entrypoint and its operator configuration data.
/// No turn, interpreter, process, VM or spending authority is created. This
/// validates only the entrypoint; it does not authenticate its import graph.
#[must_use = "retain original source preparation until its consumer finishes"]
pub struct GuestWorkerSources {
    config: HostGuestConfig,
    source: WorkerSource,
}
impl std::fmt::Debug for GuestWorkerSources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GuestWorkerSources { private original source preparation }")
    }
}
impl GuestWorkerSources {
    pub fn config(&self) -> &HostGuestConfig {
        &self.config
    }

    /// Revalidate the held entrypoint and its current protected names.
    /// Configuration paths remain data for later protected session preparation.
    pub fn check(&self) -> io::Result<()> {
        self.source.check()
    }

    pub(super) fn script(&self) -> &'static str {
        self.source.script()
    }
}
impl HostGuestConfig {
    /// Hold the separate fixed system Task main and mark original Task input.
    /// This opens no runtime/profile/artifact/key and grants no Node execution.
    /// The fixture launcher still refuses this source; system launch is separate.
    pub fn prepare_system_task_broker_sources(mut self) -> io::Result<GuestWorkerSources> {
        self.select_task_input()?;
        let source = WorkerSource::guest_system_task_broker()?;
        Ok(GuestWorkerSources {
            config: self,
            source,
        })
    }

    /// Hold only the fixed task-input serial entrypoint. This selects data and
    /// source preparation; only an actual original task can attach it later.
    /// No child, task input send, VM, provider or spending authority is created.
    pub fn prepare_task_broker_sources(mut self) -> io::Result<GuestWorkerSources> {
        self.select_task_input()?;
        let source = WorkerSource::guest_task_broker()?;
        Ok(GuestWorkerSources {
            config: self,
            source,
        })
    }

    /// Consume configuration into read-only fixed entrypoint preparation.
    /// Opens only protected repository/source objects, never the profile or
    /// artifacts, and accepts no alternative script or descriptor.
    pub fn prepare_sources(self) -> io::Result<GuestWorkerSources> {
        let source = WorkerSource::guest()?;
        Ok(GuestWorkerSources {
            config: self,
            source,
        })
    }

    /// Explicitly select the fixed protocol2 broker preparation entrypoint.
    /// Its imported code and runtime inputs are not authenticated by this hold;
    /// no process, VM, provider or spending authority is created.
    pub fn prepare_broker_sources(self) -> io::Result<GuestWorkerSources> {
        let source = WorkerSource::guest_broker()?;
        Ok(GuestWorkerSources {
            config: self,
            source,
        })
    }

    /// Explicitly hold the fixed source-bridge broker entrypoint. No alternative
    /// script/descriptor is accepted; this starts no child or spending authority.
    pub fn prepare_source_broker_sources(self) -> io::Result<GuestWorkerSources> {
        let source = WorkerSource::guest_source_broker()?;
        Ok(GuestWorkerSources {
            config: self,
            source,
        })
    }

    /// Hold the fixed protocol3 serial broker entrypoint for later preparation.
    /// Only this entrypoint is checked, not its imports. No child, slot, VM or
    /// provider starts, and this hold grants no execution or spending authority.
    pub fn prepare_serial_broker_sources(self) -> io::Result<GuestWorkerSources> {
        let source = WorkerSource::guest_serial_broker(self.requires_serial_actions())?;
        Ok(GuestWorkerSources {
            config: self,
            source,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_task_source_selects_fixed_main_without_opening_configured_inputs() {
        let config = HostGuestConfig::new(
            "target/private/absent-system-runtime.json",
            "target/private/absent-system-artifacts",
            1234,
            1500,
        )
        .unwrap();
        let fixture = config.clone().prepare_task_broker_sources().unwrap();
        let system = config.prepare_system_task_broker_sources().unwrap();
        fixture.check().unwrap();
        system.check().unwrap();
        assert_eq!(system.script(), "harness_system_task_broker_worker.py");
        assert_eq!(fixture.script(), "harness_task_broker_worker.py");
        assert!(system.config().requires_task_input());
        assert!(!system.config().requires_serial_actions());
        assert_eq!(system.config().host_control_port(), 1234);
        assert_eq!(system.config().lifetime_ms(), 1500);
        assert_eq!(
            system.config().runtime_profile(),
            fixture.config().runtime_profile()
        );
        assert_eq!(system.config().artifacts(), fixture.config().artifacts());
        assert!(!format!("{system:?}").contains(system.config().runtime_profile()));
    }

    #[test]
    fn bound_guest_sources_keep_original_fixed_entrypoint_and_private_labels() {
        let source =
            HostGuestConfig::new("target/private/runtime.json", "target/private/assets", 1, 1)
                .unwrap()
                .prepare_sources()
                .unwrap();
        source.check().unwrap();
        assert_eq!(
            source.config().runtime_profile(),
            "target/private/runtime.json"
        );
        assert_eq!(source.config().host_control_port(), 1);
        assert!(!format!("{source:?}").contains(source.config().runtime_profile()));
        let serial =
            HostGuestConfig::new("target/private/runtime.json", "target/private/assets", 1, 1)
                .unwrap()
                .prepare_serial_broker_sources()
                .unwrap();
        serial.check().unwrap();
        assert_eq!(serial.script(), "harness_serial_broker_worker.py");
    }
}
