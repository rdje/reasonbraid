//! Exercise command behavior through the built tool and real environment launcher.

use std::process::Command;
#[cfg(unix)]
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

#[cfg(unix)]
struct Fixture(PathBuf);

#[cfg(unix)]
impl Fixture {
    fn new(root: &Path, task: &str) -> Self {
        let parent = root.join("target/xtask-controls");
        fs::create_dir_all(&parent).unwrap();
        // Exclusive creation keeps a previous failed fixture available for inspection.
        (0..)
            .find_map(|n| {
                let path = parent.join(format!("{task}-{}-{n}", std::process::id()));
                match fs::create_dir(&path) {
                    Ok(()) => Some(Self(path)),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => None,
                    Err(error) => panic!("create fixture: {error}"),
                }
            })
            .unwrap()
    }

    fn install(&self, name: &str, script: &str) {
        let path = self.0.join(name);
        fs::write(&path, script).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn command(&self, task: &str, cwd: &Path) -> Command {
        let inherited_path = env::var_os("PATH").unwrap();
        let paths = std::iter::once(self.0.clone()).chain(env::split_paths(&inherited_path));
        let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
        command
            .arg(task)
            .current_dir(cwd)
            .env("PATH", env::join_paths(paths).unwrap());
        command
    }
}

#[cfg(unix)]
impl Drop for Fixture {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
}

#[cfg(unix)]
fn repository_root() -> PathBuf {
    env::current_dir()
        .unwrap()
        .ancestors()
        .find(|path| path.join("scripts/project_env.py").is_file())
        .unwrap()
        .to_path_buf()
}

#[test]
fn help_succeeds_and_invalid_arguments_are_refused() {
    let help = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success());
    let tasks = String::from_utf8_lossy(&help.stdout);
    assert!(tasks.contains("book"));
    assert!(tasks.contains("check"));

    for args in [
        ["unknown"].as_slice(),
        ["book", "unexpected"].as_slice(),
        ["api", "unexpected"].as_slice(),
        ["check", "unexpected"].as_slice(),
        ["docs", "unexpected"].as_slice(),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&output.stderr).contains("unknown task"));
    }
}

#[cfg(unix)]
#[test]
fn book_preserves_child_status_streams_root_and_local_environment() {
    let root = repository_root();
    let fixture = Fixture::new(&root, "book");
    fixture.install(
        "mdbook",
        "#!/usr/bin/env python3\n\
import os, sys\n\
print('args=' + '|'.join(sys.argv[1:]))\n\
print('cwd=' + os.getcwd())\n\
print('cargo=' + os.environ['CARGO_HOME'])\n\
print('tmp=' + os.environ['TMPDIR'])\n\
print('child diagnostic', file=sys.stderr)\n\
sys.exit(37)\n",
    );
    let output = fixture
        .command("book", &root.join("crates/reasonbraid-xtask/src"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(37));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("args=build|docs/book\n"));
    assert!(stdout.contains(&format!("cwd={}\n", root.display())));
    assert!(stdout.contains(&format!(
        "cargo={}\n",
        root.join(".project-data/cargo").display()
    )));
    assert!(stdout.contains(&format!(
        "tmp={}\n",
        root.join(".project-data/tmp").display()
    )));
    assert!(String::from_utf8_lossy(&output.stderr).contains("child diagnostic"));

    fixture.install(
        "mdbook",
        "#!/usr/bin/env python3\nimport os, signal\nos.kill(os.getpid(), signal.SIGTERM)\n",
    );
    let signaled = fixture.command("book", &root).output().unwrap();
    assert_eq!(signaled.status.code(), Some(143));
}

#[cfg(unix)]
#[test]
fn check_delegates_to_make_and_preserves_its_observable_result() {
    let root = repository_root();
    let fixture = Fixture::new(&root, "check");
    fixture.install(
        "make",
        "#!/bin/sh\n\
         printf 'args=%s:%s\\n' \"$#\" \"$*\"\n\
         printf 'cwd=%s\\n' \"$PWD\"\n\
         printf 'make diagnostic\\n' >&2\n\
         if [ \"$XTASK_MAKE_FIXTURE_EXIT\" = terminated ]; then kill -TERM $$; fi\n\
         exit \"$XTASK_MAKE_FIXTURE_EXIT\"\n",
    );
    let nested = root.join("crates/reasonbraid-xtask/src");
    for (outcome, code) in [("0", 0), ("37", 37), ("terminated", 143)] {
        let output = fixture
            .command("check", &nested)
            .env("XTASK_MAKE_FIXTURE_EXIT", outcome)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code));
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            format!("args=1:check\ncwd={}\n", root.display())
        );
        assert_eq!(output.stderr, b"make diagnostic\n");
    }
    let extra = fixture
        .command("check", &nested)
        .arg("extra")
        .output()
        .unwrap();
    assert_eq!(extra.status.code(), Some(2));
    assert!(extra.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&extra.stderr).contains("make diagnostic"));
}
