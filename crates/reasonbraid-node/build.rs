fn main() {
    // The node embeds its own journal schema, independently of server migrations.
    let manifest = std::path::PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo supplies the crate directory"),
    );
    let root = manifest.ancestors().nth(2).expect("workspace crate layout");
    println!(
        "cargo:rerun-if-changed={}",
        root.join("crates/reasonbraid-node/migrations").display()
    );
    // These are generated custody contracts, never checked-in build inputs.
    // The launcher isolates Python bytecode lookup and all writable stores.
    let status = std::process::Command::new("python3")
        .arg("-B")
        .arg(root.join("scripts/project_env.py"))
        .args(["python3", "-B"])
        .arg(root.join(".githooks/generate_mailbox_sources.py"))
        .arg(std::env::var_os("OUT_DIR").expect("Cargo supplies the output directory"))
        .current_dir(root)
        .status()
        .expect("run the reviewed mailbox contract generator (Python 3.11+ and Git required)");
    assert!(
        status.success(),
        "reviewed mailbox contract generation refused"
    );
}
