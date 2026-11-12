//! Shared protected operator DATA reader; descriptors confer no execution authority.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn refused() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "invalid protected operator configuration source",
    )
}
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub(crate) fn read(_relative: &str, _maximum: usize) -> std::io::Result<Vec<u8>> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "operator configuration file protection requires macOS or Linux",
    ))
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub(crate) struct HeldConfiguration;

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
impl HeldConfiguration {
    pub(crate) fn open(relative: &str, maximum: usize) -> std::io::Result<Self> {
        read(relative, maximum).map(|_| Self)
    }
    #[cfg(unix)]
    pub(crate) fn open_private(relative: &str, maximum: usize) -> std::io::Result<Self> {
        Self::open(relative, maximum)
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &[]
    }

    #[cfg(unix)]
    pub(crate) fn source_metadata(&self) -> std::io::Result<std::fs::Metadata> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "operator configuration file protection requires macOS or Linux",
        ))
    }

    pub(crate) fn check(&self) -> std::io::Result<()> {
        read("", 0).map(|_| ())
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) use supported::{read, HeldConfiguration};

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod supported {
    use std::fs::{File, Metadata};
    use std::io;
    use std::os::unix::fs::{FileExt, MetadataExt};

    use rustix::fs::{open, openat, statat, AtFlags, Mode, OFlags};

    use super::refused;

    const DIRECTORY: OFlags = OFlags::RDONLY
        .union(OFlags::DIRECTORY)
        .union(OFlags::NOFOLLOW)
        .union(OFlags::CLOEXEC);

    #[derive(PartialEq, Eq)]
    struct Stamp {
        device: u64,
        inode: u64,
        owner: u32,
        mode: u32,
        links: u64,
        length: u64,
        modified: (i64, i64),
        changed: (i64, i64),
    }

    impl From<&Metadata> for Stamp {
        fn from(m: &Metadata) -> Self {
            Self {
                device: m.dev(),
                inode: m.ino(),
                owner: m.uid(),
                mode: m.mode(),
                links: m.nlink(),
                length: m.len(),
                modified: (m.mtime(), m.mtime_nsec()),
                changed: (m.ctime(), m.ctime_nsec()),
            }
        }
    }

    fn protected(file: &File, device: u64) -> io::Result<Metadata> {
        let metadata = file.metadata()?;
        if metadata.dev() != device
            || metadata.uid() != rustix::process::geteuid().as_raw()
            || metadata.mode() & 0o022 != 0
        {
            return Err(refused());
        }
        crate::identity::check_no_extended_acl(file)?;
        Ok(metadata)
    }

    fn open_named(root: &File, relative: &str, device: u64, private: bool) -> io::Result<File> {
        let mut parent = root.try_clone()?;
        let mut parts = relative.split('/').peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_none() {
                if private && protected(&parent, device)?.mode() & 0o077 != 0 {
                    return Err(refused());
                }
                return Ok(File::from(openat(
                    &parent,
                    part,
                    OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
                    Mode::empty(),
                )?));
            }
            let directory = File::from(openat(&parent, part, DIRECTORY, Mode::empty())?);
            protected(&directory, device)?;
            match statat(&directory, ".git", AtFlags::SYMLINK_NOFOLLOW) {
                Ok(_) => return Err(refused()),
                Err(rustix::io::Errno::NOENT) => {}
                Err(error) => return Err(error.into()),
            }
            parent = directory;
        }
        Err(refused())
    }

    fn snapshot(file: &File, device: u64, maximum: usize, private: bool) -> io::Result<Metadata> {
        let metadata = protected(file, device)?;
        if !metadata.is_file()
            || metadata.nlink() != 1
            || metadata.len() == 0
            || metadata.len() > maximum as u64
            || private && metadata.mode() & 0o077 != 0
        {
            return Err(refused());
        }
        Ok(metadata)
    }

    /// Private filesystem custody only; never a host or execution owner.
    pub(crate) struct HeldConfiguration {
        root: File,
        file: File,
        relative: String,
        maximum: usize,
        private: bool,
        stamp: Stamp,
        bytes: Vec<u8>,
    }

    impl HeldConfiguration {
        pub(crate) fn open(relative: &str, maximum: usize) -> io::Result<Self> {
            Self::open_kind(relative, maximum, false)
        }
        /// Same protected reader, additionally requiring private file and final
        /// parent modes. This opens DATA only; no source or execution permit.
        pub(crate) fn open_private(relative: &str, maximum: usize) -> io::Result<Self> {
            Self::open_kind(relative, maximum, true)
        }
        fn open_kind(relative: &str, maximum: usize, private: bool) -> io::Result<Self> {
            crate::configuration_path::relative(relative)?;
            if maximum == 0 {
                return Err(refused());
            }
            let path = reasonbraid_core::repository_root()?;
            let root = File::from(open(&path, DIRECTORY, Mode::empty())?);
            let device = root.metadata()?.dev();
            protected(&root, device)?;
            let file = open_named(&root, relative, device, private)?;
            let before = snapshot(&file, device, maximum, private)?;
            let mut bytes = vec![0; before.len() as usize];
            file.read_exact_at(&mut bytes, 0)?;
            let held = Self {
                root,
                file,
                relative: relative.into(),
                maximum,
                private,
                stamp: Stamp::from(&before),
                bytes,
            };
            held.check()?;
            Ok(held)
        }

        pub(crate) fn bytes(&self) -> &[u8] {
            &self.bytes
        }

        /// Checked observation of the retained source, never a descriptor or
        /// permission. The original file remains owned by this guard.
        pub(crate) fn source_metadata(&self) -> io::Result<Metadata> {
            self.check()?;
            if rustix::fs::fcntl_getfl(&self.file)? & OFlags::ACCMODE != OFlags::RDONLY
                || !rustix::io::fcntl_getfd(&self.file)?.contains(rustix::io::FdFlags::CLOEXEC)
            {
                return Err(refused());
            }
            let metadata = self.file.metadata()?;
            self.check()?;
            Ok(metadata)
        }

        pub(crate) fn check(&self) -> io::Result<()> {
            let root_metadata = self.root.metadata()?;
            let device = root_metadata.dev();
            protected(&self.root, device)?;
            if Stamp::from(&snapshot(&self.file, device, self.maximum, self.private)?) != self.stamp
            {
                return Err(refused());
            }
            let mut bytes = vec![0; self.bytes.len()];
            self.file.read_exact_at(&mut bytes, 0)?;
            // Rediscover the root and every protected parent. Equal replacement
            // bytes cannot substitute another inode for the retained file.
            let path = reasonbraid_core::repository_root()?;
            let current_root = File::from(open(&path, DIRECTORY, Mode::empty())?);
            let current_metadata = protected(&current_root, device)?;
            let named = open_named(&current_root, &self.relative, device, self.private)?;
            if (current_metadata.dev(), current_metadata.ino())
                != (root_metadata.dev(), root_metadata.ino())
                || bytes != self.bytes
                || Stamp::from(&snapshot(&self.file, device, self.maximum, self.private)?)
                    != self.stamp
                || Stamp::from(&snapshot(&named, device, self.maximum, self.private)?) != self.stamp
            {
                return Err(refused());
            }
            Ok(())
        }
    }

    pub(crate) fn read(relative: &str, maximum: usize) -> io::Result<Vec<u8>> {
        Ok(HeldConfiguration::open(relative, maximum)?.bytes)
    }
}
