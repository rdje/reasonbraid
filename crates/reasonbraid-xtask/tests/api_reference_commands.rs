//! Public API-task behavior using the real launcher and an explicit local toolchain control.
#![cfg(unix)]

use std::env;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;
use std::process::{Command, Output};

struct Fixture {
    root: PathBuf,
    toolchain: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let current = env::current_dir().unwrap();
        let repository = current
            .ancestors()
            .find(|p| p.join("scripts/project_env.py").is_file())
            .unwrap();
        let parent = repository.join("target/xtask-controls");
        fs::create_dir_all(&parent).unwrap();
        let root = (0..)
            .find_map(|number| {
                let path = parent.join(format!("api-command-{}-{number}", std::process::id()));
                match fs::create_dir(&path) {
                    Ok(()) => Some(path),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => None,
                    Err(error) => panic!("create fixture: {error}"),
                }
            })
            .unwrap();
        fs::create_dir(root.join("scripts")).unwrap();
        // The renderer is a stand-in below. Require the preceding view producer
        // to run too, without copying the real book into this command fixture.
        fs::write(
            root.join("scripts/build_book_pages.py"),
            b"from pathlib import Path\nPath('views-prepared').write_text('prepared\\n')\n",
        )
        .unwrap();
        fs::copy(
            repository.join("scripts/project_env.py"),
            root.join("scripts/project_env.py"),
        )
        .unwrap();
        fs::copy(
            repository.join("rust-toolchain.toml"),
            root.join("rust-toolchain.toml"),
        )
        .unwrap();
        fs::copy(
            repository.join("scripts/rustdoc_reference.py"),
            root.join("scripts/rustdoc_reference.py"),
        )
        .unwrap();
        fs::write(
            root.join("Cargo.toml"),
            b"[workspace]\nmembers = [\"crates/*\"]\n",
        )
        .unwrap();
        fs::write(
            root.join("CLAUDE.md"),
            b"Controlled fixture, not a Git repository.\n",
        )
        .unwrap();
        for package in ["alpha", "beta", "runner"] {
            let directory = root.join("crates").join(package);
            fs::create_dir_all(&directory).unwrap();
            fs::write(directory.join("Cargo.toml"), b"fixture manifest\n").unwrap();
        }
        let selected = PathBuf::from(
            env::var_os("RB_READONLY_TOOLCHAIN").expect("run tests through project_env or ci_env"),
        );
        let toolchain = root.join("toolchains").join(selected.file_name().unwrap());
        fs::create_dir_all(toolchain.join("bin")).unwrap();
        for name in ["rustc", "rustdoc", "rustfmt", "cargo-clippy"] {
            fs::write(
                toolchain.join("bin").join(name),
                b"read-only control; never invoked\n",
            )
            .unwrap();
        }
        let cargo = toolchain.join("bin/cargo");
        fs::write(&cargo, CARGO).unwrap();
        fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
        let mdbook = root.join(".project-data/cargo/bin/mdbook");
        fs::create_dir_all(mdbook.parent().unwrap()).unwrap();
        fs::write(&mdbook, MDBOOK).unwrap();
        fs::set_permissions(&mdbook, fs::Permissions::from_mode(0o755)).unwrap();
        Self { root, toolchain }
    }

    fn run(&self, mode: &str) -> Output {
        self.run_task("api", mode)
    }

    fn run_task(&self, task: &str, mode: &str) -> Output {
        let mut paths = vec![self.root.join(".project-data/cargo/bin")];
        paths.extend(env::split_paths(&env::var_os("PATH").unwrap()));
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .arg(task)
            .current_dir(self.root.join("crates/alpha"))
            .env("RB_READONLY_TOOLCHAIN", &self.toolchain)
            .env("API_CONTROL_MODE", mode)
            .env("XTASK_CONTROL_BINARY", env!("CARGO_BIN_EXE_xtask"))
            .env("PATH", env::join_paths(paths).unwrap())
            .env("RUSTDOCFLAGS", "--cap-lints allow")
            .env("CARGO_ENCODED_RUSTDOCFLAGS", "--cap-lints\u{1f}allow")
            .env("CARGO_BUILD_RUSTDOCFLAGS", "--cap-lints allow")
            .env_remove("CARGO_BUILD_TARGET")
            .output()
            .unwrap()
    }

    fn cache(&self) -> PathBuf {
        self.root.join("target/api-reference-build")
    }

    fn seed(&self, owned: bool) {
        fs::create_dir_all(self.cache().join("doc/removed_library")).unwrap();
        fs::write(
            self.cache().join("doc/removed_library/index.html"),
            b"old API",
        )
        .unwrap();
        fs::write(self.cache().join("doc/index.html"), b"old index").unwrap();
        fs::write(
            self.cache().join("compiler-sentinel"),
            b"preserve compiler cache",
        )
        .unwrap();
        if owned {
            fs::write(
                self.cache().join(".reasonbraid-rustdoc"),
                b"reasonbraid-rustdoc-v1\n",
            )
            .unwrap();
        }
    }

    fn publication(&self) -> PathBuf {
        self.root.join("docs/book/book/api")
    }

    fn seed_publication(&self, owned: bool) {
        fs::create_dir_all(self.publication().join("removed_library")).unwrap();
        fs::write(
            self.publication().join("removed_library/index.html"),
            b"stale",
        )
        .unwrap();
        fs::write(self.publication().join("index.html"), b"old publication").unwrap();
        if owned {
            fs::write(
                self.publication().join("reasonbraid-api-owner.txt"),
                b"reasonbraid-api-publication-v1\n",
            )
            .unwrap();
        }
    }

    fn unlocked(&self) {
        assert!(!self.cache().join(".xtask-api.lock").exists());
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            fs::remove_dir_all(&self.root).unwrap();
        }
    }
}

const CARGO: &str = r#"#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
root = Path.cwd()
mode = os.environ['API_CONTROL_MODE']
args = sys.argv[1:]
with (root/'calls.jsonl').open('a') as log:
    log.write(json.dumps(args)+'\n')
assert Path(os.environ['CARGO_HOME']) == root/'.project-data/cargo'
assert Path(os.environ['TMPDIR']) == root/'.project-data/tmp'
assert (root/'target/api-reference-build/.xtask-api.lock').is_file()
if args[0] == 'metadata':
    assert args == ['metadata', '--locked', '--no-deps', '--format-version', '1']
    if mode == 'metadata_failure':
        print('metadata stdout')
        print('metadata stderr', file=sys.stderr)
        sys.exit(37)
    packages = []
    for name, kind, target in [('alpha', 'rlib', 'alpha_api'), ('beta', 'proc-macro', 'beta_api'), ('runner', 'bin', 'runner')]:
        if mode == 'unsafe_target' and name == 'alpha':
            target = '../escaped'
        if mode == 'collision' and name == 'beta':
            target = 'alpha_api'
        packages.append(dict(id=name+'@0.1.0', name=name, version='0.1.0',
            manifest_path=str(root/'crates'/name/'Cargo.toml'),
            targets=[dict(name=target, kind=[kind])]))
    workspace = root/'crates' if mode == 'wrong_workspace' else root
    print(json.dumps(dict(workspace_root=str(workspace),
        workspace_members=[p['id'] for p in packages], packages=packages)))
elif args[0] == 'doc':
    assert args[:7] == ['doc', '--locked', '--no-deps', '--lib', '--target-dir', 'target/api-reference-build', '--package']
    assert args[7:] == ['alpha@0.1.0', '--package', 'beta@0.1.0']
    assert os.environ['RUSTDOCFLAGS'] == '-D warnings'
    assert 'CARGO_ENCODED_RUSTDOCFLAGS' not in os.environ
    assert 'CARGO_BUILD_RUSTDOCFLAGS' not in os.environ
    doc = root/'target/api-reference-build/doc'
    assert doc.is_dir(), 'selected library roots must exist before Cargo'
    assert sorted(path.name for path in doc.iterdir()) == ['alpha_api', 'beta_api']
    assert all(path.is_dir() and not any(path.iterdir()) for path in doc.iterdir())
    for target in ['alpha_api', 'beta_api']:
        if mode == 'missing_page' and target == 'beta_api':
            continue
        (doc/target).mkdir(parents=True, exist_ok=True)
        (doc/target/'index.html').write_text('<title>'+target+'</title>')
    for name, content in [('static.files/control.css', 'asset control'), ('src/alpha_api/lib.rs.html', 'source control')]:
        asset = doc/name
        asset.parent.mkdir(parents=True, exist_ok=True)
        asset.write_text(content)
    if mode == 'publication_collision':
        (doc/'reasonbraid-api-owner.txt').write_text('collision')
    if mode == 'broken_api_link':
        (doc/'alpha_api/index.html').write_text('<a href="missing.html">missing</a>')
    print('doc stdout')
    print('doc stderr', file=sys.stderr)
    if mode == 'doc_failure':
        sys.exit(37)
else:
    raise AssertionError(args)
"#;

const MDBOOK: &str = r#"#!/usr/bin/env python3
import os, subprocess, sys
from pathlib import Path
root = Path.cwd()
mode = os.environ['API_CONTROL_MODE']
assert sys.argv[1:] == ['build', 'docs/book']
assert (root/'views-prepared').read_text() == 'prepared\n'
assert (root/'target/api-reference-build/.xtask-api.lock').is_file()
contender = subprocess.run([os.environ['XTASK_CONTROL_BINARY'], 'api'], capture_output=True)
assert contender.returncode == 1 and b'cannot lock API output' in contender.stderr
(root/'book-called').write_text('renderer entered while API lock held\n')
print('book stdout')
print('book stderr', file=sys.stderr)
if mode == 'book_failure':
    sys.exit(37)
book = root/'docs/book/book'
book.mkdir(parents=True, exist_ok=True)
if mode != 'missing_book_index':
    (book/'index.html').write_text('<a href="api/index.html">API reference</a>')
if mode == 'broken_book_link':
    (book/'index.html').write_text('<a href="missing.html">missing</a>')
api = book/'api'
api.mkdir()
(api/'index.html').write_text('<title>fallback</title>')
if mode != 'missing_book_owner':
    (api/'reasonbraid-api-owner.txt').write_text('reasonbraid-api-publication-v1\n')
"#;

#[test]
fn api_discovers_library_kinds_clears_stale_pages_and_preserves_build_data() {
    let fixture = Fixture::new();
    fixture.seed(true);
    let output = fixture.run("success");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let index = fs::read_to_string(fixture.cache().join("doc/index.html")).unwrap();
    assert!(index.contains("href=\"alpha_api/index.html\""));
    assert!(index.contains("href=\"beta_api/index.html\""));
    assert!(!index.contains("runner"));
    assert!(!index.contains(fixture.root.to_str().unwrap()));
    assert!(!fixture.cache().join("doc/removed_library").exists());
    assert_eq!(
        fs::read(fixture.cache().join("compiler-sentinel")).unwrap(),
        b"preserve compiler cache"
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("doc stdout"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("doc stderr"));
    fixture.unlocked();
}

#[test]
fn failed_children_keep_status_and_streams_and_never_publish_a_partial_index() {
    for mode in ["metadata_failure", "doc_failure"] {
        let fixture = Fixture::new();
        fixture.seed(true);
        let output = fixture.run(mode);
        assert_eq!(
            output.status.code(),
            Some(37),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let label = if mode == "metadata_failure" {
            "metadata"
        } else {
            "doc"
        };
        assert!(String::from_utf8_lossy(&output.stdout).contains(&format!("{label} stdout")));
        assert!(String::from_utf8_lossy(&output.stderr).contains(&format!("{label} stderr")));
        if mode == "metadata_failure" {
            assert_eq!(
                fs::read(fixture.cache().join("doc/index.html")).unwrap(),
                b"old index"
            );
        } else {
            assert!(!fixture.cache().join("doc/index.html").exists());
            assert!(!fixture.cache().join("doc/removed_library").exists());
        }
        fixture.unlocked();
    }
    for mode in ["missing_page", "broken_api_link"] {
        let fixture = Fixture::new();
        fixture.seed(true);
        let output = fixture.run(mode);
        assert_eq!(output.status.code(), Some(1));
        if mode == "broken_api_link" {
            assert!(String::from_utf8_lossy(&output.stderr).contains("missing target"));
        }
        assert!(!fixture.cache().join("doc/index.html").exists());
        fixture.unlocked();
    }
}

#[test]
fn ambiguous_inventory_and_ownership_refuse_before_removing_previous_output() {
    for mode in ["unsafe_target", "collision", "wrong_workspace"] {
        let fixture = Fixture::new();
        fixture.seed(true);
        assert_eq!(fixture.run(mode).status.code(), Some(1));
        assert_eq!(
            fs::read(fixture.cache().join("doc/index.html")).unwrap(),
            b"old index"
        );
        let calls = fs::read_to_string(fixture.root.join("calls.jsonl")).unwrap();
        assert_eq!(calls.lines().count(), 1);
        fixture.unlocked();
    }
    let fixture = Fixture::new();
    fixture.seed(false);
    assert_eq!(fixture.run("success").status.code(), Some(1));
    assert_eq!(
        fs::read(fixture.cache().join("doc/index.html")).unwrap(),
        b"old index"
    );
    assert!(!fixture.root.join("calls.jsonl").exists());
    fixture.unlocked();
}

#[test]
fn symlinks_nested_git_and_existing_writer_preserve_their_contents() {
    let fixture = Fixture::new();
    fixture.seed(true);
    let outside = fixture.root.join("outside");
    fs::write(&outside, b"preserved").unwrap();
    symlink(&outside, fixture.cache().join("doc/link")).unwrap();
    assert_eq!(fixture.run("success").status.code(), Some(1));
    assert_eq!(fs::read(&outside).unwrap(), b"preserved");
    assert_eq!(
        fs::read(fixture.cache().join("doc/index.html")).unwrap(),
        b"old index"
    );
    fixture.unlocked();
    fs::remove_file(fixture.cache().join("doc/link")).unwrap();
    fs::create_dir(fixture.cache().join("doc/.git")).unwrap();
    assert_eq!(fixture.run("success").status.code(), Some(1));
    assert_eq!(
        fs::read(fixture.cache().join("doc/index.html")).unwrap(),
        b"old index"
    );
    fixture.unlocked();
    fs::remove_dir(fixture.cache().join("doc/.git")).unwrap();
    fs::write(fixture.cache().join(".xtask-api.lock"), b"existing writer").unwrap();
    assert_eq!(fixture.run("success").status.code(), Some(1));
    assert_eq!(
        fs::read(fixture.cache().join(".xtask-api.lock")).unwrap(),
        b"existing writer"
    );
    assert_eq!(
        fs::read(fixture.cache().join("doc/index.html")).unwrap(),
        b"old index"
    );
}

#[test]
fn docs_publish_complete_fresh_assets_with_a_book_backlink_under_the_api_lock() {
    let fixture = Fixture::new();
    fixture.seed(true);
    fixture.seed_publication(true);
    let output = fixture.run_task("docs", "success");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let index = fs::read_to_string(fixture.publication().join("index.html")).unwrap();
    for href in [
        "alpha_api/index.html",
        "beta_api/index.html",
        "../index.html",
    ] {
        assert!(index.contains(&format!("href=\"{href}\"")));
    }
    assert_eq!(
        fs::read(fixture.publication().join("static.files/control.css")).unwrap(),
        b"asset control"
    );
    assert_eq!(
        fs::read(fixture.publication().join("src/alpha_api/lib.rs.html")).unwrap(),
        b"source control"
    );
    assert!(!fixture.publication().join("removed_library").exists());
    assert!(!fs::read_to_string(fixture.cache().join("doc/index.html"))
        .unwrap()
        .contains("href=\"../index.html\""));
    assert_eq!(
        fs::read(fixture.cache().join("compiler-sentinel")).unwrap(),
        b"preserve compiler cache"
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("book stdout"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("book stderr"));
    assert!(fixture.root.join("book-called").is_file());
    fixture.unlocked();
}

#[test]
fn docs_preserve_child_status_and_do_not_publish_after_failed_generation_or_rendering() {
    for mode in ["metadata_failure", "doc_failure", "book_failure"] {
        let fixture = Fixture::new();
        fixture.seed(true);
        fixture.seed_publication(true);
        let output = fixture.run_task("docs", mode);
        assert_eq!(
            output.status.code(),
            Some(37),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        if mode == "book_failure" {
            assert!(fixture.root.join("book-called").is_file());
            assert!(!fixture.publication().join("index.html").exists());
            assert!(String::from_utf8_lossy(&output.stdout).contains("book stdout"));
            assert!(String::from_utf8_lossy(&output.stderr).contains("book stderr"));
        } else {
            assert!(!fixture.root.join("book-called").exists());
            assert_eq!(
                fs::read(fixture.publication().join("index.html")).unwrap(),
                b"old publication"
            );
        }
        fixture.unlocked();
    }
}

#[test]
fn docs_refuse_unsafe_outputs_and_leave_the_fallback_until_publication_is_complete() {
    let fixture = Fixture::new();
    fixture.seed_publication(false);
    assert_eq!(fixture.run_task("docs", "success").status.code(), Some(1));
    assert_eq!(
        fs::read(fixture.publication().join("index.html")).unwrap(),
        b"old publication"
    );
    assert!(!fixture.root.join("book-called").exists());
    fixture.unlocked();

    for boundary in ["link", "git"] {
        let fixture = Fixture::new();
        fixture.seed_publication(true);
        fs::write(fixture.root.join("outside"), b"preserved").unwrap();
        if boundary == "link" {
            symlink(
                fixture.root.join("outside"),
                fixture.root.join("docs/book/book/link"),
            )
            .unwrap();
        } else {
            fs::create_dir(fixture.root.join("docs/book/book/.git")).unwrap();
        }
        assert_eq!(fixture.run_task("docs", "success").status.code(), Some(1));
        assert_eq!(
            fs::read(fixture.root.join("outside")).unwrap(),
            b"preserved"
        );
        assert_eq!(
            fs::read(fixture.publication().join("index.html")).unwrap(),
            b"old publication"
        );
        assert!(!fixture.root.join("book-called").exists());
        fixture.unlocked();
    }

    for mode in [
        "missing_book_index",
        "missing_book_owner",
        "publication_collision",
        "broken_book_link",
    ] {
        let fixture = Fixture::new();
        let output = fixture.run_task("docs", mode);
        assert_eq!(
            output.status.code(),
            Some(1),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            fs::read(fixture.publication().join("index.html")).unwrap(),
            b"<title>fallback</title>"
        );
        fixture.unlocked();
    }
}
