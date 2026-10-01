//! `rb-node`'s retired secret (`PHASE-8.6.4.5.2`): since channel version 6 the
//! node enrols with no secret and proves itself with its workload certificate.
//! `--node-secret` is still accepted, warned about and ignored until channel
//! version 5 leaves the server's window, so an operator's script that passes it
//! keeps working through the upgrade.

use std::process::Command;

use reasonbraid_core::fixture::Fixture;

const BIN: &str = env!("CARGO_BIN_EXE_rb-node");

/// The warning `rb-node` prints when it is given the retired flag.
const WARNING: &str = "rb-node: --node-secret is ignored since channel version 6";

/// What `rb-node` writes to stderr when started on an empty journal directory
/// with `extra` arguments. With no enrolment token it has no workload
/// certificate, so it stops before any connection, after reading its arguments.
fn stderr_of(fixture: &str, extra: &[&str]) -> String {
    let fixture = Fixture::create("journal-tests", fixture).expect("the fixture directory is new");
    let output = Command::new(BIN)
        .arg("--journal")
        .arg(fixture.join("node.db"))
        .args(["--server", "http://127.0.0.1:9"])
        .args(["--node-id", "nod_00000000-0000-7000-8000-000000000661"])
        .args(["--fake-script", r#"[{"step":"complete"}]"#])
        .args(extra)
        .output()
        .expect("rb-node runs");
    let stderr = String::from_utf8(output.stderr).expect("stderr is UTF-8");
    assert!(
        stderr.contains("missing cert.der"),
        "rb-node got past its arguments to the certificate: {stderr}"
    );
    stderr
}

#[test]
fn the_retired_node_secret_is_accepted_with_a_warning() {
    let stderr = stderr_of("rb-node-secret", &["--node-secret", "from-an-old-script"]);
    assert!(
        stderr.contains(WARNING),
        "the flag is accepted and warned about: {stderr}"
    );
}

#[test]
fn without_the_flag_nothing_is_said_about_it() {
    let stderr = stderr_of("rb-node-no-secret", &[]);
    assert!(!stderr.contains("--node-secret"), "{stderr}");
}

#[test]
fn the_help_says_the_secret_is_ignored() {
    let output = Command::new(BIN)
        .arg("--help")
        .output()
        .expect("rb-node prints its help");
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).expect("the help is UTF-8");
    let entry = help
        .split("--node-secret")
        .nth(1)
        .expect("the help lists --node-secret");
    assert!(
        entry.contains("Ignored since channel version 6"),
        "the help says the flag is ignored: {help}"
    );
}
