//! Same original root and fixed guest preparation/execution gates.
use super::super::serial::run::freeze_uncertainty;
use super::super::serial::sources::{run_sources, SourceSignals};
use super::*;
use reasonbraid_core::UtcTimestamp;

pub(super) fn run_original(input: Input, stop: Stop) -> GuestTaskSerialResult {
    let Input {
        mut attachment,
        config,
        observations,
        retry,
        pending,
    } = input;
    if stop.requested() {
        return attachment_result(attachment, None);
    }
    let now = Instant::now();
    let remaining = attachment
        .run()
        .deadline()
        .checked_duration_since(UtcTimestamp::now())
        .unwrap_or_default();
    let Some(cut) = now.checked_add(remaining) else {
        return attachment_result(attachment, Some(interrupted()));
    };
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => return attachment_result(attachment, Some(error)),
    };
    let started = runtime.block_on(async {
        tokio::select! {
            phase = attachment.begin() => Ok(phase),
            () = stop_or_cut(&stop, cut) => Err(interrupted()),
        }
    });
    match started {
        Ok(GuestTaskPhase::Active) => (),
        Ok(_) => return attachment_result(attachment, None),
        Err(error) => return attachment_result(attachment, Some(error)),
    }
    let run = attachment.run().clone();
    let task = attachment
        .into_active()
        .expect("consumed original active start");
    let worker = match prepare_task_guest_owned(
        task,
        config,
        &runtime,
        cut.min(Instant::now() + Duration::from_secs(5)),
    ) {
        Ok(worker) => worker,
        Err(result) => {
            return GuestTaskSerialResult {
                run,
                answer: None,
                custody: GuestTaskSerialCustody::Preparation(result),
                errors: Vec::new(),
                known_sources: 0,
            }
        }
    };
    let mut errors = Vec::new();
    let ready = worker.receive_ready().map(|_| ());
    let admitted = runtime.block_on(async {
        ready?;
        observe(&observations, GuestTaskSerialObservation::Ready, &stop, cut).await?;
        tokio::select! {
            result = worker.grant_execution() => result,
            () = stop_or_cut(&stop, cut) => Err(interrupted()),
        }
    });
    let known_sources = match admitted {
        Ok(()) => run_sources(
            &worker,
            &runtime,
            SourceSignals {
                stop: &stop,
                cut,
                observations: &observations,
                retry: &retry,
                pending: &pending,
            },
            &mut errors,
        ),
        Err(error) => {
            errors.push(GuestTaskSerialError::Io(error));
            freeze_uncertainty(&worker, &runtime, &mut errors);
            0
        }
    };
    let answer = worker.received_task_answer().cloned();
    worker.cancel_guest();
    let custody = match worker.finish() {
        Ok(stopped) => match stopped.into_uncertain() {
            Ok(uncertain) => GuestTaskSerialCustody::Uncertain(Box::new(uncertain)),
            Err(stopped) => GuestTaskSerialCustody::Stopped(stopped),
        },
        Err(error) => GuestTaskSerialCustody::Process(error),
    };
    GuestTaskSerialResult {
        custody,
        errors,
        known_sources,
        run,
        answer,
    }
}
