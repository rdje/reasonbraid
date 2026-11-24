//! Separate fixed system producer configuration/source hold; no original call grant.
use std::io;

use super::source::{WorkerFiles, SYSTEM_SOURCE_SCRIPT};
use super::{offer::relative, refused};

/// Immutable system producer DATA, with no fixture CA/port or execution selector.
/// Construction opens no profile, work, request, credential or runtime.
#[derive(Clone)]
pub struct HostSystemSourceConfig {
    profile: String,
    work: String,
    lifetime_ms: u64,
}

impl std::fmt::Debug for HostSystemSourceConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HostSystemSourceConfig { private preparation DATA }")
    }
}

impl HostSystemSourceConfig {
    /// Canonical distinct repository-relative profile/work and 1..=30000ms.
    /// This is configuration only, with no scope/call/Task/FD/command inputs.
    pub fn new(profile: &str, work: &str, lifetime_ms: u64) -> io::Result<Self> {
        relative(profile)?;
        relative(work)?;
        if profile == work || !(1..=30000).contains(&lifetime_ms) {
            return Err(refused("invalid system source preparation configuration"));
        }
        Ok(Self {
            profile: profile.into(),
            work: work.into(),
            lifetime_ms,
        })
    }

    pub fn profile(&self) -> &str {
        &self.profile
    }

    pub fn work(&self) -> &str {
        &self.work
    }

    pub fn lifetime_ms(&self) -> u64 {
        self.lifetime_ms
    }

    /// Hold only the fixed system entrypoint and original private work directory.
    /// Configured profile/request/key/runtime remain unopened; this creates no
    /// original Call/source receipt, Node admission, child or launch permission.
    pub fn prepare_sources(self) -> io::Result<SystemSourceWorkerSources> {
        let files = WorkerFiles::system_source(&self.work)?;
        let sources = SystemSourceWorkerSources {
            config: self,
            files,
        };
        sources.check()?;
        Ok(sources)
    }
}

/// Original fixed source/work inspection, independent of actual Call custody.
/// No Clone, descriptor/command override, launch or grant method is available.
#[must_use = "retain the held system source and work while inspecting them"]
pub struct SystemSourceWorkerSources {
    config: HostSystemSourceConfig,
    files: WorkerFiles,
}

impl std::fmt::Debug for SystemSourceWorkerSources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SystemSourceWorkerSources { private fixed source/work }")
    }
}

impl SystemSourceWorkerSources {
    pub fn config(&self) -> &HostSystemSourceConfig {
        &self.config
    }

    /// Recheck original protected names/stamps without renewing any live cut.
    /// A successful inspection authenticates no worker, input, admission or grant.
    pub fn check(&self) -> io::Result<()> {
        if self.files.script() != SYSTEM_SOURCE_SCRIPT {
            return Err(refused("fixed system source family required"));
        }
        self.files.check()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reasonbraid_core::fixture::Fixture;
    use std::fs;
    use std::os::unix::fs::{symlink, PermissionsExt};

    #[test]
    fn system_source_config_data_refuses_paths_and_lifetime() {
        for path in [
            "",
            "/absolute",
            "target//work",
            "target/../work",
            "./work",
            "target/work/",
        ] {
            assert!(HostSystemSourceConfig::new(path, "target/work", 1).is_err());
            assert!(HostSystemSourceConfig::new("target/profile", path, 1).is_err());
        }
        assert!(HostSystemSourceConfig::new("target/work", "target/work", 1).is_err());
        for lifetime in [0, 30001, u64::MAX] {
            assert!(
                HostSystemSourceConfig::new("target/profile", "target/work", lifetime).is_err()
            );
        }
        for lifetime in [1, 30000] {
            let config = HostSystemSourceConfig::new(
                "target/absent-system-source-profile",
                "target/absent-system-source-work",
                lifetime,
            )
            .unwrap();
            assert_eq!(config.lifetime_ms(), lifetime);
            assert!(!format!("{config:?}").contains(config.profile()));
            assert!(!format!("{config:?}").contains(config.work()));
        }
    }

    #[test]
    fn system_source_hold_retains_original_fixed_source_and_private_work() {
        let fixture = Fixture::create("system-source-config-tests", "hold").unwrap();
        let root = reasonbraid_core::repository_root().unwrap();
        let work = fixture.join("work");
        fs::create_dir(&work).unwrap();
        fs::set_permissions(&work, fs::Permissions::from_mode(0o700)).unwrap();
        let relative = work.strip_prefix(&root).unwrap().to_str().unwrap();
        let profile = fixture.join("missing-provider.json");
        let profile_relative = profile.strip_prefix(&root).unwrap().to_str().unwrap();
        let config = HostSystemSourceConfig::new(profile_relative, relative, 5000).unwrap();
        let sources = config.clone().prepare_sources().unwrap();
        sources.check().unwrap();
        assert_eq!(sources.config().profile(), profile_relative);
        assert_eq!(sources.config().work(), relative);
        assert_eq!(sources.config().lifetime_ms(), 5000);
        assert_eq!(sources.files.script(), SYSTEM_SOURCE_SCRIPT);
        assert_ne!(
            WorkerFiles::source_fixture(relative).unwrap().script(),
            sources.files.script()
        );
        assert!(
            !profile.exists(),
            "source holding does not require the provider file"
        );
        assert!(fs::read_dir(&work).unwrap().next().is_none());

        fs::rename(&work, fixture.join("original-work")).unwrap();
        fs::create_dir(&work).unwrap();
        fs::set_permissions(&work, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            sources.check().is_err(),
            "same name cannot replace original work"
        );
        fs::set_permissions(&work, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(config.clone().prepare_sources().is_err());
        fs::remove_dir(&work).unwrap();
        symlink("original-work", &work).unwrap();
        assert!(sources.check().is_err());
        assert!(config.prepare_sources().is_err());
    }
}
