//! Private original control cuts; time data is never an execution permit.
use std::io;
use std::time::{Duration, Instant};

use crate::node::host_admission::control::MAX_WAIT;

pub(super) struct GuestControlClock {
    startup: Instant,
    work: Option<Instant>,
}

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::TimedOut,
        "original guest control time refused",
    )
}

impl GuestControlClock {
    pub(super) fn new(startup: Instant) -> Self {
        Self {
            startup,
            work: None,
        }
    }

    /// Claim once before spawn. `now` precedes the original root elapsed read,
    /// so computing this contained cut cannot add the measurement's latency.
    pub(super) fn begin(
        &mut self,
        now: Instant,
        configured: Duration,
        remaining_root: Duration,
    ) -> io::Result<()> {
        self.check_at(now)?;
        if self.work.is_some()
            || configured.is_zero()
            || configured > Duration::from_secs(30)
            || remaining_root.is_zero()
        {
            return Err(refused());
        }
        self.work = Some(
            now.checked_add(configured.min(remaining_root))
                .ok_or_else(refused)?,
        );
        Ok(())
    }

    pub(super) fn readiness_deadline(&self) -> Instant {
        self.work
            .map_or(self.startup, |work| work.min(self.startup))
    }

    pub(super) fn work_deadline(&self) -> io::Result<Instant> {
        self.work.ok_or_else(refused)
    }

    pub(super) fn check_at(&self, now: Instant) -> io::Result<()> {
        let remaining = self.readiness_deadline().saturating_duration_since(now);
        if remaining.is_zero() || remaining > MAX_WAIT {
            return Err(refused());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guest_control_clock_keeps_original_startup_guest_and_root_cuts() {
        let now = Instant::now();
        let mut clock = GuestControlClock::new(now + Duration::from_secs(5));
        clock.check_at(now).unwrap();
        clock
            .begin(
                now + Duration::from_secs(1),
                Duration::from_secs(2),
                Duration::from_secs(1),
            )
            .unwrap();
        let original_work = now + Duration::from_secs(2);
        assert_eq!(clock.work, Some(original_work));
        assert_eq!(clock.readiness_deadline(), original_work);
        clock
            .check_at(original_work - Duration::from_nanos(1))
            .unwrap();
        assert!(clock.check_at(original_work).is_err());
        assert!(clock
            .check_at(original_work + Duration::from_secs(1))
            .is_err());
        assert!(clock
            .begin(
                now + Duration::from_secs(1),
                Duration::from_secs(30),
                Duration::from_secs(30)
            )
            .is_err());
        assert_eq!(clock.work, Some(original_work));

        let mut shorter_startup = GuestControlClock::new(now + Duration::from_secs(1));
        shorter_startup
            .begin(now, Duration::from_secs(30), Duration::from_secs(60))
            .unwrap();
        assert_eq!(shorter_startup.work, Some(now + Duration::from_secs(30)));
        assert_eq!(
            shorter_startup.readiness_deadline(),
            now + Duration::from_secs(1)
        );
        assert!(shorter_startup
            .check_at(now + Duration::from_secs(1))
            .is_err());

        for (startup, configured, root) in [
            (now, Duration::from_secs(1), Duration::from_secs(1)),
            (
                now + Duration::from_secs(6),
                Duration::from_secs(1),
                Duration::from_secs(1),
            ),
            (
                now + Duration::from_secs(5),
                Duration::ZERO,
                Duration::from_secs(1),
            ),
            (
                now + Duration::from_secs(5),
                Duration::from_secs(31),
                Duration::from_secs(60),
            ),
            (
                now + Duration::from_secs(5),
                Duration::from_secs(1),
                Duration::ZERO,
            ),
        ] {
            let mut invalid = GuestControlClock::new(startup);
            assert!(invalid.begin(now, configured, root).is_err());
            assert!(invalid.work.is_none());
        }
    }
}
