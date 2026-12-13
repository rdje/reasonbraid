//! Repository development tasks. The outer project_env launcher precedes Cargo.

mod api_reference;
mod book_reference;

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, ExitStatus};

const HELP: &str = "ReasonBraid development tasks\n\
Usage: python3 -B scripts/project_env.py cargo xtask <task>\n\
\n\
Tasks:\n\
  api     Build a fresh Rust library reference and derived index\n\
  book    Build the mdBook with the existing local environment\n\
  check   Check formatting, lint and run the workspace test workflow\n\
  docs    Build the book and complete linked Rust API reference\n\
  test    Build and run the workspace tests with the pinned browser\n\
  help    Show this help\n";

fn repository_root(start: &Path) -> Result<PathBuf, String> {
    start
        .ancestors()
        .find(|path| {
            path.join("Cargo.toml").is_file()
                && path.join("CLAUDE.md").is_file()
                && path.join("scripts/project_env.py").is_file()
        })
        .map(Path::to_path_buf)
        .ok_or_else(|| "run xtask inside the ReasonBraid checkout".to_owned())
}

fn exit_code(status: ExitStatus) -> ExitCode {
    if let Some(code) = status.code() {
        return ExitCode::from(u8::try_from(code).unwrap_or(1));
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return ExitCode::from(u8::try_from(128 + signal).unwrap_or(1));
        }
    }
    ExitCode::FAILURE
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => {
            print!("{HELP}");
            return Ok(ExitCode::SUCCESS);
        }
        [task] if task == "help" || task == "--help" || task == "-h" => {
            print!("{HELP}");
            return Ok(ExitCode::SUCCESS);
        }
        [task]
            if task == "book"
                || task == "api"
                || task == "docs"
                || task == "check"
                || task == "test" => {}
        _ => {
            eprintln!("xtask: unknown task or extra arguments\n\n{HELP}");
            return Ok(ExitCode::from(2));
        }
    }

    let cwd = env::current_dir().map_err(|error| format!("current directory: {error}"))?;
    let root = repository_root(&cwd)?;
    if args[0] == "api" {
        return api_reference::build(&root);
    }
    if args[0] == "docs" {
        return book_reference::build(&root);
    }
    if args[0] == "check" || args[0] == "test" {
        return check_workspace(&root, args[0] == "check");
    }
    build_book(&root)
}

fn check_workspace(root: &Path, check_code: bool) -> Result<ExitCode, String> {
    const CODE_CHECKS: &[(&str, &[&str])] = &[
        (
            "check formatting",
            &["cargo", "fmt", "--all", "--", "--check"],
        ),
        (
            "lint the workspace",
            &[
                "cargo",
                "clippy",
                "--all-targets",
                "--all-features",
                "--",
                "-D",
                "warnings",
            ],
        ),
    ];
    const WORKSPACE_TESTS: &[(&str, &[&str])] = &[
        (
            "build workspace binaries",
            &["cargo", "build", "--workspace", "--bins", "--locked"],
        ),
        (
            "build the test targets",
            &["cargo", "test", "--all", "--locked", "--no-run"],
        ),
        (
            "run the workspace tests",
            &[
                "python3",
                "-B",
                "scripts/ci_browser.py",
                "--timeout",
                "5400",
                "--",
                "cargo",
                "test",
                "--all",
                "--locked",
                "--no-fail-fast",
            ],
        ),
    ];
    let preliminary = if check_code { CODE_CHECKS } else { &[] };
    // Compile the tests before starting the browser wrapper's execution deadline.
    for (description, args) in preliminary.iter().chain(WORKSPACE_TESTS) {
        let status = Command::new("python3")
            .args(["-B", "scripts/project_env.py"])
            .args(*args)
            .current_dir(root)
            .status()
            .map_err(|error| format!("{description}: {error}"))?;
        if !status.success() {
            return Ok(exit_code(status));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn build_book(root: &Path) -> Result<ExitCode, String> {
    let prepared = Command::new("python3")
        .args([
            "-B",
            "scripts/project_env.py",
            "python3",
            "-B",
            "scripts/build_book_pages.py",
        ])
        .current_dir(root)
        .status()
        .map_err(|error| format!("prepare book views: {error}"))?;
    if !prepared.success() {
        return Ok(exit_code(prepared));
    }
    let status = Command::new("python3")
        .args([
            "-B",
            "scripts/project_env.py",
            "mdbook",
            "build",
            "docs/book",
        ])
        .current_dir(root)
        .status()
        .map_err(|error| format!("start book build: {error}"))?;
    Ok(exit_code(status))
}

fn check_reference(root: &Path, mode: &str) -> Result<ExitCode, String> {
    let status = Command::new("python3")
        .args([
            "-B",
            "scripts/project_env.py",
            "python3",
            "-B",
            "scripts/rustdoc_reference.py",
            mode,
        ])
        .current_dir(root)
        .status()
        .map_err(|error| format!("check rendered reference: {error}"))?;
    Ok(exit_code(status))
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("xtask: {error}");
            ExitCode::FAILURE
        }
    }
}
