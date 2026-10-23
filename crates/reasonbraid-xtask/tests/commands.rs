//! Exercise command behavior through the built tool and real environment launcher.

use std::process::Command;

#[test]
fn help_succeeds_and_invalid_arguments_are_refused() {
    let help = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("book"));

    for args in [
        ["unknown"].as_slice(),
        ["book", "unexpected"].as_slice(),
        ["api", "unexpected"].as_slice(),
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
    use std::env;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            if !std::thread::panicking() {
                fs::remove_dir_all(&self.0).unwrap();
            }
        }
    }

    let cwd = env::current_dir().unwrap();
    let root = cwd
        .ancestors()
        .find(|p| p.join("scripts/project_env.py").is_file())
        .unwrap();
    let parent = root.join("target/xtask-controls");
    fs::create_dir_all(&parent).unwrap();
    // Exclusive creation: never overwrite or remove a previous failed fixture.
    let fixture = (0..)
        .find_map(|n| {
            let path = parent.join(format!("book-{}-{n}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => Some(Fixture(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(error) => panic!("create fixture: {error}"),
            }
        })
        .unwrap();
    let mdbook = fixture.0.join("mdbook");
    fs::write(
        &mdbook,
        "#!/usr/bin/env python3\n\
import os, sys\n\
print('args=' + '|'.join(sys.argv[1:]))\n\
print('cwd=' + os.getcwd())\n\
print('cargo=' + os.environ['CARGO_HOME'])\n\
print('tmp=' + os.environ['TMPDIR'])\n\
print('child diagnostic', file=sys.stderr)\n\
sys.exit(37)\n",
    )
    .unwrap();
    fs::set_permissions(&mdbook, fs::Permissions::from_mode(0o755)).unwrap();
    let mut paths = vec![fixture.0.clone()];
    paths.extend(env::split_paths(&env::var_os("PATH").unwrap()));
    let path = env::join_paths(paths).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("book")
        .current_dir(root.join("crates/reasonbraid-xtask/src"))
        .env("PATH", &path)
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

    fs::write(
        &mdbook,
        "#!/usr/bin/env python3\nimport os, signal\nos.kill(os.getpid(), signal.SIGTERM)\n",
    )
    .unwrap();
    let signaled = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("book")
        .current_dir(root)
        .env("PATH", &path)
        .output()
        .unwrap();
    assert_eq!(signaled.status.code(), Some(143));
}
