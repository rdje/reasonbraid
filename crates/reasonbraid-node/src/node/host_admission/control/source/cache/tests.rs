use super::*;
use crate::node::host_admission::control::program::WorkerProgram;
use crate::node::host_admission::control::source::{GuestWork, WorkerFiles};
use reasonbraid_core::fixture::Fixture;
use std::fs::{self, FileTimes};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;
use std::process::Command;

fn fixture() -> (Fixture, WorkerCache) {
    let fixture = Fixture::create("worker-bytecode-cache", "private").unwrap();
    let root_path = reasonbraid_core::repository_root().unwrap();
    let root = File::from(open(&root_path, DIRECTORY, Mode::empty()).unwrap());
    let work_path = fixture.join("work");
    fs::create_dir(&work_path).unwrap();
    fs::set_permissions(&work_path, fs::Permissions::from_mode(0o700)).unwrap();
    let relative = work_path.strip_prefix(root_path).unwrap().to_str().unwrap();
    let work = File::from(open(&work_path, DIRECTORY, Mode::empty()).unwrap());
    let cache = WorkerCache::create(&root, &work, relative).unwrap();
    (fixture, cache)
}

fn cache_path(cache: &WorkerCache) -> PathBuf {
    reasonbraid_core::repository_root()
        .unwrap()
        .join(&cache.work_relative)
        .join(&cache.name)
}

#[test]
fn private_bytecode_lookup_refuses_replacement_links_permissions_content_and_inheritance() {
    for case in [
        "replacement",
        "symlink",
        "mode",
        "content",
        "nested-git",
        "work",
        "inherit",
    ] {
        let (fixture, cache) = fixture();
        cache.check().unwrap();
        cache.check().unwrap();
        let path = cache_path(&cache);
        match case {
            "replacement" => {
                fs::rename(&path, fixture.join("original-cache")).unwrap();
                fs::create_dir(&path).unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            }
            "symlink" => {
                fs::rename(&path, fixture.join("original-cache")).unwrap();
                symlink("../original-cache", &path).unwrap();
            }
            "mode" => fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap(),
            "content" => fs::write(path.join("cached.pyc"), b"not trusted").unwrap(),
            "nested-git" => fs::create_dir(path.join(".git")).unwrap(),
            "work" => {
                fs::rename(fixture.join("work"), fixture.join("original-work")).unwrap();
                fs::create_dir(fixture.join("work")).unwrap();
                fs::set_permissions(fixture.join("work"), fs::Permissions::from_mode(0o700))
                    .unwrap();
                fs::create_dir(&path).unwrap();
                fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            }
            "inherit" => rustix::io::fcntl_setfd(&cache.cache, FdFlags::empty()).unwrap(),
            _ => unreachable!(),
        }
        assert!(cache.check().is_err(), "{case}");
        assert!(cache.argument().is_err(), "{case}");
    }
}

#[test]
fn actual_worker_environments_retain_one_cache_without_adoption_or_reprepare() {
    let (fixture, _cache) = fixture();
    let root = reasonbraid_core::repository_root().unwrap();
    let path = fixture.join("work");
    let mut files =
        WorkerFiles::source_fixture(path.strip_prefix(&root).unwrap().to_str().unwrap()).unwrap();
    assert!(files.cache_argument().is_err());
    files.prepare_cache().unwrap();
    let argument = files.cache_argument().unwrap();
    assert!(files.prepare_cache().is_err());
    assert_eq!(files.cache_argument().unwrap(), argument);
    files.check().unwrap();

    let mut work = GuestWork::create().unwrap();
    assert!(work.cache_argument().is_err());
    work.prepare_cache().unwrap();
    let argument = work.cache_argument().unwrap();
    assert!(work.prepare_cache().is_err());
    assert_eq!(work.cache_argument().unwrap(), argument);
    work.check().unwrap();
}

#[test]
fn actual_installed_python_private_lookup_loads_current_source_despite_valid_stale_bytecode() {
    let (fixture, cache) = fixture();
    let source = fixture.join("helper.py");
    fs::write(&source, b"VALUE = 'old'\n").unwrap();
    let times = fs::metadata(&source).unwrap();
    let program = WorkerProgram::find().unwrap();
    let compiled = Command::new(&program.path)
        .args(["-I", "-B", "-S", "-c", "import py_compile,sys; py_compile.compile(sys.argv[1],dfile='helper.py',doraise=True,invalidation_mode=py_compile.PycInvalidationMode.TIMESTAMP)"])
        .arg(&source)
        .output().unwrap();
    assert!(compiled.status.success(), "{:?}", compiled);
    assert!(compiled.stderr.is_empty());
    fs::write(&source, b"VALUE = 'new'\n").unwrap();
    File::open(&source)
        .unwrap()
        .set_times(FileTimes::new().set_modified(times.modified().unwrap()))
        .unwrap();
    assert_eq!(
        fs::metadata(&source).unwrap().modified().unwrap(),
        times.modified().unwrap()
    );
    let code = "import sys; assert sys.flags.isolated == sys.flags.dont_write_bytecode == sys.flags.no_site == 1; sys.path.insert(0,sys.argv[1]); import helper; print(helper.VALUE)";
    for (private, expected) in [(false, b"old\n".as_slice()), (true, b"new\n".as_slice())] {
        program.check().unwrap();
        cache.check().unwrap();
        let mut command = Command::new(&program.path);
        command.args(["-I", "-B", "-S"]);
        if private {
            command.arg("-X").arg(cache.argument().unwrap());
        }
        let output = command
            .args(["-c", code])
            .arg(fixture.path())
            .current_dir(fixture.join("work"))
            .env_clear()
            .env("PATH", &program.path_environment)
            .env("HOME", fixture.join("work"))
            .env("TMPDIR", fixture.join("work"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output);
        assert!(output.stderr.is_empty());
        assert_eq!(output.stdout, expected);
        program.check().unwrap();
        cache.check().unwrap(); // -B leaves the exclusive lookup empty.
    }
    println!("native Python bytecode witness: installed held interpreter, valid stale adjacent cache loads old under -I -B -S; actual private empty lookup loads new, remains empty, all 3 children consumed; loader control only, no VM/provider/source-origin qualification");
}
