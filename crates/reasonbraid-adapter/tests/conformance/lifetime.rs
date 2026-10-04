//! A test-owned FIFO endpoint ends a blocked stub without signalling a PID.
//! Linux documents read/write FIFO opens; Darwin is qualified by the native
//! probe. This is test machinery, not an adapter or a production sandbox.

use std::fs::{File, OpenOptions};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::process::Command;

use reasonbraid_core::fixture::Fixture;

pub struct Lifetime {
    // Fields drop in declaration order: close the endpoint before the fixture.
    endpoint: Option<File>,
    fixture: Fixture,
}

impl Lifetime {
    pub fn new(name: &str) -> Self {
        assert!(!name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'));
        let root = reasonbraid_core::repository_root().expect("runtime repository root");
        let root_metadata = std::fs::metadata(&root).expect("repository metadata");
        let target = root.join("target");
        let target_metadata = std::fs::symlink_metadata(&target).expect("local target");
        assert!(target_metadata.is_dir() && !target_metadata.file_type().is_symlink());
        assert_eq!(target_metadata.dev(), root_metadata.dev());
        let parent = target.join("adapter-lifetimes");
        if let Err(error) = std::fs::DirBuilder::new().mode(0o700).create(&parent) {
            assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        }
        let parent_metadata = std::fs::symlink_metadata(&parent).expect("private family directory");
        assert!(parent_metadata.is_dir() && !parent_metadata.file_type().is_symlink());
        assert_eq!(parent_metadata.dev(), root_metadata.dev());
        assert_eq!(parent_metadata.uid(), root_metadata.uid());
        assert_eq!(parent_metadata.permissions().mode() & 0o777, 0o700);
        assert!(
            matches!(std::fs::symlink_metadata(parent.join(".git")), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
        );
        let fixture = Fixture::create("adapter-lifetimes", name).expect("new private fixture");
        assert_eq!(
            std::fs::metadata(fixture.path()).unwrap().dev(),
            root_metadata.dev()
        );
        let path = fixture.join("lifetime.fifo");
        let result = Command::new("mkfifo")
            .args(["-m", "600"])
            .arg(&path)
            .output()
            .expect("the installed public mkfifo runs");
        assert!(result.status.success(), "new lifetime FIFO created");
        assert!(result.stdout.is_empty() && result.stderr.is_empty());
        let named = std::fs::symlink_metadata(&path).expect("new FIFO metadata");
        assert!(named.file_type().is_fifo());
        assert_eq!(named.permissions().mode() & 0o777, 0o600);
        assert_eq!(named.nlink(), 1);
        assert_eq!(
            named.dev(),
            std::fs::metadata(fixture.path()).unwrap().dev()
        );
        let endpoint = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .expect("qualified read/write FIFO open");
        let held = endpoint.metadata().expect("held FIFO metadata");
        assert!(held.file_type().is_fifo());
        assert_eq!((held.dev(), held.ino()), (named.dev(), named.ino()));
        Self {
            endpoint: Some(endpoint),
            fixture,
        }
    }

    pub fn prompt(&self) -> String {
        assert!(self.endpoint.is_some(), "a live endpoint is required");
        format!(
            "guard-abandon:{}",
            self.fixture
                .join("lifetime.fifo")
                .to_str()
                .expect("UTF-8 path")
        )
    }

    pub fn close(&mut self) {
        drop(self.endpoint.take());
    }
}
