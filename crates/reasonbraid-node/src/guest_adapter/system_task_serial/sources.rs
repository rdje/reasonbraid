//! Original source loans remain on this owning stack through recovery.
use super::*;
use crate::{
    GuestSystemProducerReserveError, GuestSystemSerialSourcePhase, GuestSystemSourceCallCustody,
    HostBudgetError, HostGuestWorker,
};

pub(in crate::guest_adapter) struct SourceSignals<'a> {
    pub(in crate::guest_adapter) stop: &'a Stop,
    pub(in crate::guest_adapter) cut: Instant,
    pub(in crate::guest_adapter) observations:
        &'a observations::Sender<GuestSystemTaskSerialObservation>,
    pub(in crate::guest_adapter) retry: &'a mpsc::Receiver<()>,
    pub(in crate::guest_adapter) pending: &'a AtomicBool,
}

pub(in crate::guest_adapter) fn run_sources(
    worker: &HostGuestWorker,
    runtime: &tokio::runtime::Runtime,
    signals: SourceSignals<'_>,
    errors: &mut Vec<GuestSystemTaskSerialError>,
) -> usize {
    let SourceSignals {
        stop,
        cut,
        observations,
        retry,
        pending,
    } = signals;
    let mut pump = match worker.prepare_system_serial_source_run() {
        Ok(pump) => pump,
        Err(error) => {
            errors.push(GuestSystemTaskSerialError::Io(error));
            freeze_uncertainty(worker, runtime, errors);
            return 0;
        }
    };
    loop {
        // Observe abandonment before advancing another spending source. An
        // already running step still retains its actual owner and finite cut.
        if stop.requested() || observations.is_closed() || Instant::now() >= cut {
            errors.push(GuestSystemTaskSerialError::Io(interrupted()));
            break;
        }
        let phase = runtime.block_on(async {
            tokio::select! {
                phase = pump.step() => Ok(phase),
                () = stop_or_cut(stop, cut) => Err(interrupted()),
            }
        });
        let event = match phase {
            Ok(GuestSystemSerialSourcePhase::SourceReady) => {
                GuestSystemTaskSerialObservation::SourceReady {
                    count: pump.known_sources(),
                }
            }
            Ok(GuestSystemSerialSourcePhase::SourcePublished) => continue,
            Ok(GuestSystemSerialSourcePhase::ExecutionObserved) => {
                let observed = pump.observation().expect("original final retained");
                let event = GuestSystemTaskSerialObservation::ExecutionObserved {
                    sequence: observed.sequence(),
                    child_exit: observed.child_exit(),
                };
                if let Err(error) = runtime.block_on(observe(observations, event, stop, cut)) {
                    errors.push(GuestSystemTaskSerialError::Io(error));
                }
                break;
            }
            Ok(_) => break,
            Err(error) => {
                errors.push(GuestSystemTaskSerialError::Io(error));
                break;
            }
        };
        if let Err(error) = runtime.block_on(observe(observations, event, stop, cut)) {
            errors.push(GuestSystemTaskSerialError::Io(error));
            break;
        }
    }
    if pump.first_error().is_some() || !errors.is_empty() || pump.observation().is_none() {
        freeze_uncertainty(worker, runtime, errors);
    }
    let cleanup = runtime
        .block_on(async { tokio::time::timeout(Duration::from_secs(5), pump.cleanup()).await });
    if cleanup.is_err() {
        errors.push(GuestSystemTaskSerialError::Io(io::Error::new(
            io::ErrorKind::TimedOut,
            "original source cleanup metadata pending",
        )));
    }
    if !pump.cleanup_ready() {
        if worker.uncertainty().is_none() {
            freeze_uncertainty(worker, runtime, errors);
        }
        pending.store(true, Ordering::SeqCst);
        let mut pending_queued = false;
        // These original borrowing controllers cannot cross a static join result.
        // Keep the actual stack/handle here until explicit safe metadata recovery.
        // A lost native wait has no retry transition and keeps this scope pending.
        let mut first_storage = (0..pump.sources().len())
            .map(|_| None)
            .collect::<Vec<Option<HostBudgetError>>>();
        while !pump.cleanup_ready() {
            // Queue pressure must not permanently hide retained recovery state.
            // Retry only this data notification when the receiver makes space.
            if !pending_queued {
                pending_queued =
                    match observations.try_send(GuestSystemTaskSerialObservation::CleanupPending) {
                        Ok(()) | Err(observations::error::TrySendError::Closed(_)) => true,
                        Err(observations::error::TrySendError::Full(_)) => false,
                    };
            }
            // SQL pool release/maintenance tasks may belong to this runtime.
            // Keep driving it while idle; a synchronous receive would strand
            // those tasks and can make even another observer's acquire time out.
            let requested = runtime.block_on(async {
                tokio::time::sleep(Duration::from_millis(10)).await;
                retry.try_recv().is_ok()
            });
            if requested {
                for (index, source) in pump.sources_mut().iter_mut().enumerate() {
                    if let Some(error) = source.prepare_fact_retry() {
                        first_storage[index].get_or_insert(error);
                    }
                    if matches!(
                        source.phase(),
                        crate::GuestSystemSourceCallPhase::RecordingFact
                    ) {
                        let _ = runtime.block_on(async {
                            tokio::time::timeout(Duration::from_secs(5), source.record_fact()).await
                        });
                    }
                }
            }
        }
        pending.store(false, Ordering::SeqCst);
        errors.extend(
            first_storage
                .into_iter()
                .flatten()
                .map(GuestSystemTaskSerialError::Budget),
        );
    }
    let known = pump.known_sources();
    let (sources, first) = pump.into_parts().into_parts();
    if let Some(error) = first {
        errors.push(GuestSystemTaskSerialError::Source(error));
    }
    // All actual native/frozen metadata custody was checked before ending loans.
    // Preserve original causes from closed/unlaunched controllers in the result.
    for source in sources {
        match source.into_custody() {
            GuestSystemSourceCallCustody::ReservationFailed(error) => match *error {
                GuestSystemProducerReserveError::BeforeReserve(error, _) => {
                    errors.push(GuestSystemTaskSerialError::Io(error))
                }
                GuestSystemProducerReserveError::Reservation(error, _) => {
                    errors.push(GuestSystemTaskSerialError::Budget(error))
                }
                GuestSystemProducerReserveError::AfterReserve(error) => {
                    let (error, input) = error.into_parts();
                    errors.push(GuestSystemTaskSerialError::Io(error));
                    drop(input);
                }
            },
            GuestSystemSourceCallCustody::PreparationFailed(error) => {
                let (error, input) = error.into_parts();
                errors.push(GuestSystemTaskSerialError::Io(error));
                drop(input);
            }
            GuestSystemSourceCallCustody::FactRecorded { prior, .. } => {
                errors.extend(prior.map(GuestSystemTaskSerialError::Io))
            }
            GuestSystemSourceCallCustody::SourceConsumptionFailed { error, prior, .. } => {
                errors.extend(prior.map(GuestSystemTaskSerialError::Io));
                errors.push(GuestSystemTaskSerialError::Io(error));
            }
            GuestSystemSourceCallCustody::NotStarted(_)
            | GuestSystemSourceCallCustody::Reserving(_)
            | GuestSystemSourceCallCustody::Input(_)
            | GuestSystemSourceCallCustody::Prepared(_)
            | GuestSystemSourceCallCustody::Preparing(_) => (),
            _ => unreachable!("unresolved original source stays on owning execution stack"),
        }
    }
    known
}

// Freeze only the first original intent/root while actual source loans remain.
pub(super) fn freeze_uncertainty(
    worker: &crate::HostGuestWorker,
    runtime: &tokio::runtime::Runtime,
    errors: &mut Vec<GuestSystemTaskSerialError>,
) {
    let intent = worker.uncertainty().map(Ok).unwrap_or_else(|| {
        worker.prepare_uncertainty("system guest execution requires original host recovery".into())
    });
    match intent {
        Ok(intent) => match runtime
            .block_on(async { tokio::time::timeout(Duration::from_secs(5), intent.record()).await })
        {
            Ok(Ok(())) => (),
            Ok(Err(error)) => errors.push(GuestSystemTaskSerialError::Budget(error)),
            Err(_) => errors.push(GuestSystemTaskSerialError::Io(io::Error::new(
                io::ErrorKind::TimedOut,
                "original system uncertainty write pending",
            ))),
        },
        Err(error) => errors.push(GuestSystemTaskSerialError::Budget(error)),
    }
}
