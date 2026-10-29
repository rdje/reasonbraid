//! Original serial owner under a labeled waitpid-boundary fault, never wait theft.
use super::*;
use reasonbraid_node::HostGuestWorker;

#[tokio::test]
#[ignore = "actual original serial Node/VM/source and labeled native wait boundary EIO; Darwin arm64 and qualified completion image required"]
async fn bound_native_serial_lost_wait_retains_original_owner() {
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD").as_deref() {
        Ok("serial-wait") => {
            super::serial::native_serial(2, 1, super::serial::SerialEnd::LostWait).await;
        }
        Err(_) => native_clock_arm(
            "serial_wait::bound_native_serial_lost_wait_retains_original_owner",
            "serial-wait",
            false,
            ClockChild::Serial,
        ),
        Ok(_) => panic!("fixed serial wait-fault arm required"),
    }
}

pub(super) fn build_instrument(root: &Path, python: &str) -> String {
    let built = std::process::Command::new(python)
        .args(["-I", "-B", "-S", "-c",
            "import sys;sys.path.insert(0,'scripts/tests');import native_wait_fault;print(native_wait_fault.build())"])
        .current_dir(root).output().unwrap();
    assert!(built.status.success(), "{:?}", built.stderr);
    assert!(built.stderr.is_empty());
    let work = String::from_utf8(built.stdout).unwrap().trim().to_owned();
    assert!(work.starts_with("target/native-wait-fault/") && !work.contains(".."));
    assert_eq!(Path::new(&work).components().count(), 3);
    work
}

pub(super) async fn finish_uncertain(worker: HostGuestWorker) {
    let root = reasonbraid_core::repository_root().unwrap();
    let pid = original_clock_child_pid(&root);
    let arm = root.join(std::env::var("REASONBRAID_WAIT_FAULT_ARM").unwrap());
    let count = root.join(std::env::var("REASONBRAID_WAIT_FAULT_COUNT").unwrap());
    assert!(std::fs::read(&count).unwrap().is_empty());
    let offer = std::ptr::from_ref(worker.received_broker_call().unwrap());
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&arm)
        .unwrap();
    writeln!(
        file,
        "{} {}",
        std::process::id(),
        pid.as_raw_nonzero().get()
    )
    .unwrap();
    drop(file);
    // Actual known source and direct VM wait have already ended. The broker is
    // this owner's exact unreaped zombie; no signal or other wait can take it.
    let (first, mut original) = worker.finish().unwrap_err().into_parts();
    assert_eq!(
        first.raw_os_error(),
        Some(rustix::io::Errno::IO.raw_os_error())
    );
    assert_eq!(std::fs::read(&count).unwrap(), b"EIO\n");
    assert!(std::ptr::eq(
        original.received_broker_call().unwrap(),
        offer
    ));
    assert!(original.received_execution_observation().is_none());
    let uncertainty = original
        .prepare_uncertainty("labeled native serial wait ownership lost".into())
        .unwrap();
    uncertainty.record().await.unwrap();
    assert!(uncertainty.recorded());
    drop(uncertainty);
    let mut later_errors = Vec::new();
    for _ in 0..2 {
        let (later, retained) = original.finish().unwrap_err().into_parts();
        original = retained;
        later_errors.push(later);
        assert_eq!(
            std::fs::read(&count).unwrap(),
            b"EIO\n",
            "lost wait must never reenter native waitpid"
        );
        assert_eq!(
            first.raw_os_error(),
            Some(rustix::io::Errno::IO.raw_os_error())
        );
        assert!(std::ptr::eq(
            original.received_broker_call().unwrap(),
            offer
        ));
        assert!(original.received_execution_observation().is_none());
        assert!(original.uncertainty().unwrap().recorded());
        assert!(original.receive_serial_event().is_err());
    }
    // Only this isolated test knows its injected wait did not enter the kernel.
    // Keep actual uncertain owner/first and later causes until process death;
    // no production cleanup success, cached status or wait retry is invented.
    std::mem::forget((first, later_errors, original));
    println!("actual original serial wait owner/Call/first EIO/uncertainty retained across two finish refusals; one labeled waitpid boundary entry, no retry/new event/final; held through isolated process exit");
}

pub(super) fn after_isolated_exit(root: &Path, pid_file: &Path, isolated_pid: u32, work: &str) {
    let text = std::fs::read_to_string(pid_file).unwrap();
    let ids: Vec<u32> = text
        .split_whitespace()
        .map(|item| item.parse().unwrap())
        .collect();
    assert_eq!(ids.len(), 2);
    assert_eq!(ids[1], isolated_pid);
    assert_eq!(
        std::fs::read(root.join(work).join("fault-count")).unwrap(),
        b"EIO\n"
    );
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let observed = std::process::Command::new("ps")
            .args(["-o", "pid=", "-p", &ids[0].to_string()])
            .output()
            .unwrap();
        assert!(observed.stderr.is_empty());
        if observed.status.code() == Some(1) && observed.stdout.is_empty() {
            break;
        }
        assert!(
            Instant::now() < until,
            "original zombie must be gone after isolated owning process exits"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("external original test parent consumed isolated Node and observes original broker gone; no stolen/retried wait, native entry ledger remains one");
}
