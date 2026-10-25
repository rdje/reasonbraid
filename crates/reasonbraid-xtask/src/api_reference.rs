//! Generate only explicitly selected workspace library documentation.

use serde_json::Value;
use std::collections::HashSet;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const CACHE: &str = "target/api-reference-build";
const MARKER: &str = ".reasonbraid-rustdoc";
const OWNER: &[u8] = b"reasonbraid-rustdoc-v1\n";

#[derive(Debug)]
struct Library {
    id: String,
    package: String,
    target: String,
    version: String,
}

fn launcher(root: &Path, program: &str) -> Command {
    let mut command = Command::new("python3");
    command
        .args(["-B", "scripts/project_env.py", program])
        .current_dir(root);
    command
}

#[cfg(unix)]
pub(crate) fn device(metadata: &fs::Metadata) -> Result<u64, String> {
    use std::os::unix::fs::MetadataExt;
    Ok(metadata.dev())
}

#[cfg(not(unix))]
pub(crate) fn device(_: &fs::Metadata) -> Result<u64, String> {
    Err("API output checks currently require a Unix filesystem".to_owned())
}

fn same_device(expected: u64, actual: u64) -> Result<(), String> {
    if expected != actual {
        return Err("API output leaves the repository volume".to_owned());
    }
    Ok(())
}

pub(crate) fn check_entry(
    root_device: u64,
    path: &Path,
    directory: bool,
) -> Result<fs::Metadata, String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("inspect API output {}: {error}", path.display()))?;
    if metadata.file_type().is_symlink()
        || (directory && !metadata.is_dir())
        || (!directory && !metadata.is_file())
    {
        return Err(format!(
            "refusing unexpected API output type: {}",
            path.display()
        ));
    }
    same_device(root_device, device(&metadata)?)?;
    Ok(metadata)
}

fn no_git_boundary(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path.join(".git")) {
        Ok(_) => Err(format!(
            "refusing nested Git repository: {}",
            path.display()
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("inspect Git boundary: {error}")),
    }
}

fn create_directory(path: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

pub(crate) fn checked_directory(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    let root_device = device(&fs::metadata(root).map_err(|error| format!("repository: {error}"))?)?;
    let mut current = root.to_path_buf();
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err("API output must be repository-relative".to_owned());
        };
        current.push(name);
        match fs::symlink_metadata(&current) {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                match create_directory(&current) {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(format!("create API output directory: {error}")),
                }
            }
            Err(error) => return Err(format!("inspect API directory: {error}")),
        }
        check_entry(root_device, &current, true)?;
        no_git_boundary(&current)?;
    }
    Ok(current)
}

pub(crate) fn create_file(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn owned_cache(root: &Path) -> Result<PathBuf, String> {
    let parent = checked_directory(root, Path::new("target"))?;
    let cache = parent.join("api-reference-build");
    let created = match create_directory(&cache) {
        Ok(()) => true,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => false,
        Err(error) => return Err(format!("create API cache: {error}")),
    };
    let root_device = device(&fs::metadata(root).map_err(|error| format!("repository: {error}"))?)?;
    check_entry(root_device, &cache, true)?;
    no_git_boundary(&cache)?;
    let marker = cache.join(MARKER);
    if created {
        let mut file =
            create_file(&marker).map_err(|error| format!("create API owner marker: {error}"))?;
        file.write_all(OWNER)
            .and_then(|()| file.sync_all())
            .map_err(|error| format!("write API owner marker: {error}"))?;
    }
    check_entry(root_device, &marker, false)
        .map_err(|error| format!("refusing unowned API cache: {error}"))?;
    if fs::read(&marker).map_err(|error| format!("read API owner marker: {error}"))? != OWNER {
        return Err("refusing API cache with an unknown owner marker".to_owned());
    }
    Ok(cache)
}

pub(crate) fn check_tree(root_device: u64, path: &Path) -> Result<(), String> {
    check_entry(root_device, path, true)?;
    no_git_boundary(path)?;
    for entry in fs::read_dir(path).map_err(|error| format!("read API output: {error}"))? {
        let entry = entry.map_err(|error| format!("read API output entry: {error}"))?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| format!("inspect API output entry: {error}"))?;
        if metadata.is_dir() && !metadata.file_type().is_symlink() {
            check_tree(root_device, &path)?;
        } else {
            check_entry(root_device, &path, false)?;
        }
    }
    Ok(())
}

struct OutputLock {
    path: PathBuf,
    file: File,
    cleanup_attempted: bool,
}

impl OutputLock {
    fn acquire(cache: &Path) -> Result<Self, String> {
        let path = cache.join(".xtask-api.lock");
        let file = create_file(&path).map_err(|error| {
            format!("cannot lock API output; another writer or retained lock exists: {error}")
        })?;
        let mut lock = Self {
            path,
            file,
            cleanup_attempted: false,
        };
        writeln!(lock.file, "{}", std::process::id())
            .map_err(|error| format!("write API output lock: {error}"))?;
        Ok(lock)
    }

    fn release(&mut self) -> Result<(), String> {
        self.cleanup_attempted = true;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let held = self
                .file
                .metadata()
                .map_err(|error| format!("inspect held API lock: {error}"))?;
            let current = fs::symlink_metadata(&self.path)
                .map_err(|error| format!("inspect API lock path: {error}"))?;
            if !current.is_file()
                || current.file_type().is_symlink()
                || held.dev() != current.dev()
                || held.ino() != current.ino()
            {
                return Err("API lock was replaced; refusing to remove its successor".to_owned());
            }
        }
        fs::remove_file(&self.path).map_err(|error| format!("remove owned API lock: {error}"))?;
        Ok(())
    }
}

impl Drop for OutputLock {
    fn drop(&mut self) {
        if !self.cleanup_attempted {
            if let Err(error) = self.release() {
                eprintln!("xtask: {error}");
            }
        }
    }
}

fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Cargo metadata lacks string field {key}"))
}

fn array<'a>(value: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("Cargo metadata lacks array field {key}"))
}

fn libraries(root: &Path, metadata: &Value) -> Result<Vec<Library>, String> {
    let workspace = Path::new(string(metadata, "workspace_root")?)
        .canonicalize()
        .map_err(|error| format!("Cargo workspace root: {error}"))?;
    if workspace
        != root
            .canonicalize()
            .map_err(|error| format!("repository root: {error}"))?
    {
        return Err("Cargo metadata describes another workspace".to_owned());
    }
    let members: HashSet<_> = array(metadata, "workspace_members")?
        .iter()
        .map(|id| {
            id.as_str()
                .ok_or_else(|| "invalid Cargo workspace member".to_owned())
        })
        .collect::<Result<_, _>>()?;
    if members.len() != array(metadata, "workspace_members")?.len() {
        return Err("duplicate Cargo workspace member".to_owned());
    }
    let mut seen = HashSet::new();
    let mut targets = HashSet::new();
    let mut result = Vec::new();
    for package in array(metadata, "packages")? {
        let id = string(package, "id")?;
        if !members.contains(id) {
            continue;
        }
        if !seen.insert(id) {
            return Err("duplicate Cargo workspace package".to_owned());
        }
        let manifest = Path::new(string(package, "manifest_path")?)
            .canonicalize()
            .map_err(|error| format!("workspace manifest: {error}"))?;
        if !manifest.starts_with(&workspace) {
            return Err("workspace member manifest leaves the repository".to_owned());
        }
        let package_targets = array(package, "targets")?;
        if package_targets.is_empty() {
            return Err("Cargo workspace package has no targets".to_owned());
        }
        for target in package_targets {
            let mut is_library = false;
            let kinds = array(target, "kind")?;
            if kinds.is_empty() {
                return Err("Cargo target has no kind".to_owned());
            }
            for kind in kinds {
                match kind.as_str() {
                    Some("lib" | "rlib" | "dylib" | "cdylib" | "staticlib" | "proc-macro") => {
                        is_library = true
                    }
                    Some("bin" | "example" | "test" | "bench" | "custom-build") => {}
                    _ => {
                        return Err(
                            "unsupported Cargo target kind; update the API inventory".to_owned()
                        )
                    }
                }
            }
            if !is_library {
                continue;
            }
            let name = string(target, "name")?;
            if name.is_empty()
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || !targets.insert(name.to_owned())
            {
                return Err("unsafe or colliding Rust library output name".to_owned());
            }
            result.push(Library {
                id: id.to_owned(),
                package: string(package, "name")?.to_owned(),
                target: name.to_owned(),
                version: string(package, "version")?.to_owned(),
            });
        }
    }
    if seen != members || result.is_empty() {
        return Err("Cargo inventory is incomplete or has no workspace libraries".to_owned());
    }
    result.sort_by(|a, b| a.package.cmp(&b.package));
    Ok(result)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn publish_index(doc: &Path, libraries: &[Library]) -> Result<(), String> {
    let mut html = String::from("<!doctype html>\n<html lang=\"en\"><meta charset=\"utf-8\">\n<title>ReasonBraid Rust API reference</title>\n<h1>Rust API reference</h1>\n<p>Workspace libraries with default features; dependency documentation and private items are excluded. Implementation and experimental libraries retain their own compatibility limits.</p>\n<ul>\n");
    for library in libraries {
        html.push_str(&format!(
            "<li><a href=\"{}/index.html\">{}</a> — {} ({})</li>\n",
            library.target,
            escape(&library.package),
            escape(&library.version),
            escape(&library.target)
        ));
    }
    html.push_str("</ul>\n<p>Use the mdBook for operational workflows and qualification limits, and the published schemas and protocols for wire contracts.</p>\n</html>\n");
    let temporary = doc.join(".reasonbraid-api-index.tmp");
    let mut file = create_file(&temporary).map_err(|error| format!("create API index: {error}"))?;
    file.write_all(html.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|error| format!("write API index: {error}"))?;
    fs::rename(&temporary, doc.join("index.html"))
        .map_err(|error| format!("publish API index: {error}"))
}

fn generate(root: &Path, cache: &Path) -> Result<ExitCode, String> {
    if env::var_os("CARGO_BUILD_TARGET").is_some_and(|target| !target.is_empty()) {
        return Err("unset CARGO_BUILD_TARGET for the native API reference layout".to_owned());
    }
    let output = launcher(root, "cargo")
        .args(["metadata", "--locked", "--no-deps", "--format-version", "1"])
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| format!("run Cargo metadata: {error}"))?;
    if !output.status.success() {
        if let Err(error) = std::io::stdout().write_all(&output.stdout) {
            eprintln!("xtask: forward Cargo output: {error}");
        }
        return Ok(super::exit_code(output.status));
    }
    let metadata: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("parse Cargo metadata: {error}"))?;
    let libraries = libraries(root, &metadata)?;
    let root_device = device(&fs::metadata(root).map_err(|error| format!("repository: {error}"))?)?;
    let doc = cache.join("doc");
    match fs::symlink_metadata(&doc) {
        Ok(_) => {
            check_tree(root_device, &doc)?;
            fs::remove_dir_all(&doc)
                .map_err(|error| format!("remove owned API documentation: {error}"))?;
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("inspect previous API documentation: {error}")),
    }
    // Rustdoc discovers local cross-crate links from existing output roots.
    // Prepare every selected library before Cargo chooses a rendering order.
    create_directory(&doc)
        .map_err(|error| format!("create API documentation directory: {error}"))?;
    for library in &libraries {
        create_directory(&doc.join(&library.target))
            .map_err(|error| format!("create API library directory: {error}"))?;
    }
    eprintln!(
        "Generating API reference for {} workspace libraries",
        libraries.len()
    );
    let mut command = launcher(root, "cargo");
    command
        .args([
            "doc",
            "--locked",
            "--no-deps",
            "--lib",
            "--target-dir",
            CACHE,
        ])
        .env_remove("CARGO_ENCODED_RUSTDOCFLAGS")
        .env_remove("CARGO_BUILD_RUSTDOCFLAGS")
        .env("RUSTDOCFLAGS", "-D warnings");
    for library in &libraries {
        command.args(["--package", &library.id]);
    }
    let status = command
        .status()
        .map_err(|error| format!("run Cargo documentation: {error}"))?;
    if !status.success() {
        return Ok(super::exit_code(status));
    }
    check_tree(root_device, &doc)?;
    for library in &libraries {
        check_entry(
            root_device,
            &doc.join(&library.target).join("index.html"),
            false,
        )?;
    }
    let code = crate::check_reference(root, "--prepare-api")?;
    if code != ExitCode::SUCCESS {
        return Ok(code);
    }
    publish_index(&doc, &libraries)?;
    println!("API reference: {CACHE}/doc/index.html");
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn build(root: &Path) -> Result<ExitCode, String> {
    with_generated(root, |_| Ok(ExitCode::SUCCESS))
}

/// Keep the cache writer lock through a consumer's publication phase.
pub(crate) fn with_generated(
    root: &Path,
    publish: impl FnOnce(&Path) -> Result<ExitCode, String>,
) -> Result<ExitCode, String> {
    let cache = owned_cache(root)?;
    let mut lock = OutputLock::acquire(&cache)?;
    let result = generate(root, &cache).and_then(|code| {
        if code == ExitCode::SUCCESS {
            publish(&cache.join("doc"))
        } else {
            Ok(code)
        }
    });
    if let Err(error) = lock.release() {
        if result.as_ref().is_ok_and(|code| *code == ExitCode::SUCCESS) {
            return Err(error);
        }
        eprintln!("xtask: {error}");
    }
    result
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root = crate::repository_root(&env::current_dir().unwrap()).unwrap();
            let parent = root.join("target/xtask-controls");
            fs::create_dir_all(&parent).unwrap();
            for number in 0.. {
                let path = parent.join(format!("api-unit-{}-{number}", std::process::id()));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(error) => panic!("create fixture: {error}"),
                }
            }
            unreachable!()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            if !std::thread::panicking() {
                fs::remove_dir_all(&self.0).unwrap();
            }
        }
    }

    #[test]
    fn held_lock_excludes_writers_and_preserves_a_replaced_path() {
        let fixture = Fixture::new();
        let mut held = OutputLock::acquire(&fixture.0).unwrap();
        let original = fs::read(&held.path).unwrap();
        let threads: Vec<_> = (0..16)
            .map(|_| {
                let directory = fixture.0.clone();
                std::thread::spawn(move || assert!(OutputLock::acquire(&directory).is_err()))
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(fs::read(&held.path).unwrap(), original);
        held.release().unwrap();
        assert!(!held.path.exists());
        let mut replaced = OutputLock::acquire(&fixture.0).unwrap();
        fs::remove_file(&replaced.path).unwrap();
        fs::write(&replaced.path, b"successor").unwrap();
        assert!(replaced.release().is_err());
        drop(replaced);
        assert_eq!(
            fs::read(fixture.0.join(".xtask-api.lock")).unwrap(),
            b"successor"
        );
    }

    #[test]
    fn output_tree_checks_real_device_and_refuses_links_git_and_special_files() {
        use std::os::unix::fs::symlink;
        let fixture = Fixture::new();
        let doc = fixture.0.join("doc");
        fs::create_dir(&doc).unwrap();
        fs::write(doc.join("page.html"), b"page").unwrap();
        let actual_device = device(&fs::metadata(&fixture.0).unwrap()).unwrap();
        check_tree(actual_device, &doc).unwrap();
        assert!(same_device(actual_device, actual_device.wrapping_add(1)).is_err());
        fs::write(fixture.0.join("outside"), b"preserved").unwrap();
        symlink("../outside", doc.join("link")).unwrap();
        assert!(check_tree(actual_device, &doc).is_err());
        fs::remove_file(doc.join("link")).unwrap();
        fs::create_dir(doc.join(".git")).unwrap();
        assert!(check_tree(actual_device, &doc).is_err());
        fs::remove_dir(doc.join(".git")).unwrap();
        let fifo = doc.join("fifo");
        let result = Command::new("python3")
            .args(["-B", "-c", "import os,sys; os.mkfifo(sys.argv[1], 0o600)"])
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(result.success());
        assert!(check_tree(actual_device, &doc).is_err());
        assert_eq!(fs::read(fixture.0.join("outside")).unwrap(), b"preserved");
    }
}
