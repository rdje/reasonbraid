//! Original protected-input churn, with actual child and conservative call custody.
use super::*;
use reasonbraid_node::{GuestSourceCall, HostBudgetError, HostGuestWorker};

#[tokio::test]
#[ignore = "actual original VM/source Ready, work identity/mode churn and valid TLS calibration; native runtime required"]
async fn bound_guest_native_source_work_custody() {
    match std::env::var("REASONBRAID_SOURCE_CLOCK_CHILD") {
        Ok(mode)
            if matches!(
                mode.as_str(),
                "work-custody-positive" | "work-custody-replaced" | "work-custody-mode"
            ) =>
        {
            native_exchange(Some(&mode)).await
        }
        Err(_) => {
            for mode in [
                "work-custody-positive",
                "work-custody-replaced",
                "work-custody-mode",
            ] {
                native_clock_arm(
                    "custody::bound_guest_native_source_work_custody",
                    mode,
                    false,
                    ClockChild::Guest,
                );
            }
        }
        Ok(_) => panic!("fixed original work custody arm required"),
    }
}

fn work_cause(error: &std::io::Error, mode: &str) -> bool {
    error.to_string()
        == if mode == "work-custody-replaced" {
            "original fixed worker source or work changed"
        } else {
            "owned local protected fixture directory required"
        }
}

// Do not repair the namespace merely to make the stopped no-grant proof pass.
// Keep both the held original directory and the replacement for actual cleanup.
fn change_work(work: &Path, mode: &str) {
    if mode == "work-custody-mode" {
        std::fs::set_permissions(work, std::fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    assert_eq!(mode, "work-custody-replaced");
    let original = work.with_extension("original");
    assert!(!original.try_exists().unwrap());
    let entries: Vec<_> = std::fs::read_dir(work)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            assert!(entry.file_type().unwrap().is_file());
            let bytes = std::fs::read(entry.path()).unwrap();
            (entry.file_name(), bytes)
        })
        .collect();
    assert!(!entries.is_empty());
    std::fs::rename(work, &original).unwrap();
    std::fs::create_dir(work).unwrap();
    std::fs::set_permissions(work, std::fs::Permissions::from_mode(0o700)).unwrap();
    for (name, bytes) in entries {
        let destination = work.join(&name);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&destination)
            .unwrap();
        file.write_all(&bytes).unwrap();
        assert_eq!(std::fs::read(&destination).unwrap(), bytes);
        use std::os::unix::fs::MetadataExt;
        assert_ne!(
            std::fs::metadata(original.join(name)).unwrap().ino(),
            file.metadata().unwrap().ino()
        );
    }
}

pub(super) async fn refuse_work(
    source: &mut GuestSourceCall<'_>,
    worker: &HostGuestWorker,
    node: &Node,
    mode: &str,
    work: &Path,
) -> Vec<String> {
    let scope = worker.turn().scope().scope_id.clone();
    let GuestSourceCallCustody::Ready(owner) = source.custody() else {
        unreachable!("original source Ready checked before work mutation")
    };
    let id = owner.hold().call_id.clone();
    assert!(!owner.grant_attempted() && owner.dispatch_fact().is_none());
    let held = node.journal().host_budget_held(&scope).await.unwrap();
    change_work(work, mode);
    let mut failures = Vec::new();
    let phase = source.grant().await;
    if phase != GuestSourceCallPhase::GrantFailed
        || !matches!(source.custody(), GuestSourceCallCustody::GrantFailed { error, owner }
            if work_cause(error, mode) && owner.grant_attempted()
                && owner.dispatch_fact().is_none() && owner.hold().call_id == id)
    {
        failures.push(format!(
            "original work grant refusal: {:?}",
            source.custody()
        ));
    }
    if source.grant().await != phase {
        failures.push("original work grant attempt changed on repeat".into());
    }
    let uncertainty = worker
        .prepare_uncertainty("protected source work changed; outer work unresolved".into())
        .unwrap();
    if let Err(error) = uncertainty.record().await {
        failures.push(format!("original outer uncertainty: {error}"));
    }
    assert_eq!(
        source.finish(),
        GuestSourceCallPhase::Stopped,
        "{:?}",
        source.custody()
    );
    if !matches!(source.custody(), GuestSourceCallCustody::Stopped { owner, prior }
        if owner.was_started() && owner.exit_status().is_some()
            && owner.completion().is_none() && owner.hold().call_id == id
            && owner.grant_attempted() && owner.dispatch_fact().is_none()
            && prior.as_ref().is_some_and(|error| work_cause(error, mode)))
    {
        failures.push("original stopped work/refusal custody changed".into());
    }
    if source.record_fact().await != GuestSourceCallPhase::FactRecordFailed
        || !matches!(source.custody(), GuestSourceCallCustody::FactRecordFailed { error, owner, prior }
            if matches!(error, HostBudgetError::Refused("stopped source custody changed"))
                && owner.exit_status().is_some() && owner.hold().call_id == id
                && prior.as_ref().is_some_and(|error| work_cause(error, mode)))
    {
        failures.push(format!(
            "changed stopped custody proof: {:?}",
            source.custody()
        ));
    }
    if !node
        .journal()
        .host_call_facts(&id)
        .await
        .unwrap()
        .is_empty()
    {
        failures.push("changed work minted a call fact".into());
    }
    if node.journal().host_budget_held(&scope).await.unwrap() != held {
        failures.push("original held call maxima changed".into());
    }
    drop(uncertainty);
    failures
}
