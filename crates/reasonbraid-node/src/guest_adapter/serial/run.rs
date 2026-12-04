//! Same original root and fixed guest preparation/execution gates.
use super::sources::{run_sources, SourceSignals};
use super::*;
use reasonbraid_core::UtcTimestamp;

pub(super) fn run_original(input: Input, stop: Stop) -> GuestFixtureSerialResult {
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
        Ok(GuestFixturePhase::Active) => (),
        Ok(_) => return attachment_result(attachment, None),
        Err(error) => return attachment_result(attachment, Some(error)),
    }
    let turn = attachment
        .into_active()
        .expect("consumed original active start");
    let worker = match prepare_guest_owned(
        turn,
        config,
        &runtime,
        cut.min(Instant::now() + Duration::from_secs(5)),
    ) {
        Ok(worker) => worker,
        Err(result) => {
            return GuestFixtureSerialResult {
                custody: GuestFixtureSerialCustody::Preparation(result),
                errors: Vec::new(),
                known_sources: 0,
            }
        }
    };
    let mut errors = Vec::new();
    let ready = worker.receive_ready().map(|_| ());
    let admitted = runtime.block_on(async {
        ready?;
        observe(
            &observations,
            GuestFixtureSerialObservation::Ready,
            &stop,
            cut,
        )
        .await?;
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
            errors.push(GuestFixtureSerialError::Io(error));
            freeze_uncertainty(&worker, &runtime, &mut errors);
            0
        }
    };
    worker.cancel_guest();
    let custody = match worker.finish() {
        Ok(stopped) => match stopped.into_uncertain() {
            Ok(uncertain) => GuestFixtureSerialCustody::Uncertain(Box::new(uncertain)),
            Err(stopped) => GuestFixtureSerialCustody::Stopped(stopped),
        },
        Err(error) => GuestFixtureSerialCustody::Process(error),
    };
    GuestFixtureSerialResult {
        custody,
        errors,
        known_sources,
    }
}

pub(in crate::guest_adapter) fn freeze_uncertainty(
    worker: &HostGuestWorker,
    runtime: &tokio::runtime::Runtime,
    errors: &mut Vec<GuestFixtureSerialError>,
) {
    let intent = worker.uncertainty().map(Ok).unwrap_or_else(|| {
        worker.prepare_uncertainty("fixed guest execution requires original host recovery".into())
    });
    match intent {
        Ok(intent) => match runtime
            .block_on(async { tokio::time::timeout(Duration::from_secs(5), intent.record()).await })
        {
            Ok(Ok(())) => (),
            Ok(Err(error)) => errors.push(GuestFixtureSerialError::Budget(error)),
            Err(_) => errors.push(GuestFixtureSerialError::Io(io::Error::new(
                io::ErrorKind::TimedOut,
                "original uncertainty write pending",
            ))),
        },
        Err(error) => errors.push(GuestFixtureSerialError::Budget(error)),
    }
}
