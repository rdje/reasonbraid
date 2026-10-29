//! Original source preparation stays on its controller across task admission.
use super::*;

struct TaskLaunchAttempt<'turn> {
    worker: &'turn HostGuestWorker,
    armed: bool,
}
impl Drop for TaskLaunchAttempt<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.worker.cancel_guest();
        }
    }
}

impl GuestSourceCall<'_> {
    /// Launch the retained source once, freshly checking original task/Node
    /// admission before source-child/credential preparation. Generic sources
    /// keep their existing launch path. No caller data or deadline enters.
    /// A canceled SQL wait retains Launching with the whole prepared/pending/
    /// endpoint owner and closes guest control; repeated calls cannot retry it.
    pub async fn launch_checked(&mut self) -> GuestSourceCallPhase {
        if self.worker.turn().task_command.is_none() {
            return self.launch();
        }
        if !matches!(&self.custody, GuestSourceCallCustody::Prepared(_)) {
            return self.phase();
        }
        let mut attempt = TaskLaunchAttempt {
            worker: self.worker,
            armed: true,
        };
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSourceCallCustody::Prepared(prepared) = prior else {
            unreachable!("actual preparation retained without await")
        };
        self.custody = GuestSourceCallCustody::Launching(prepared);
        let GuestSourceCallCustody::Launching(prepared) = &mut self.custody else {
            unreachable!("original preparation installed before await")
        };
        let result = prepared.check_task_launch().await;
        let prior = std::mem::replace(
            &mut self.custody,
            GuestSourceCallCustody::Transitioning(self.worker),
        );
        let GuestSourceCallCustody::Launching(prepared) = prior else {
            unreachable!("actual preparation retained throughout await")
        };
        self.custody = match result {
            Ok(()) => match (*prepared).launch_claimed() {
                Ok(owner) => GuestSourceCallCustody::Running(Box::new(owner)),
                Err(error) => GuestSourceCallCustody::LaunchFailed(Box::new(error)),
            },
            Err(error) => {
                self.worker.cancel_guest();
                GuestSourceCallCustody::LaunchFailed(Box::new(
                    GuestSourceLaunchError::BeforeLaunch(error, prepared),
                ))
            }
        };
        attempt.armed = false;
        self.phase()
    }
}
