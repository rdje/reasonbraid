//! Original fresh channels only. Slot ordinals supply no admission/cleanup proof.
use super::*;
use rustix::fs::{fcntl_getfl, OFlags};

pub(super) const MAX_SERIAL_SLOTS: usize = 8;

/// Unselected allocation before any broker/source builder owns these ends.
/// Splitting consumes the whole original pool; it never reconstructs a slot.
pub(super) struct SerialSourcePool {
    publishers: SerialPublishers,
    producers: SerialProducers,
}

/// One original startup batch. The later sender must retain it through failure.
pub(super) struct SerialPublishers {
    slots: Vec<GuestSourcePublisher>,
}

/// Original source ends, claimed once. This allocator grants no provider work.
pub(super) struct SerialProducers {
    slots: Mutex<Vec<Option<GuestSourceProducer>>>,
    capacity: usize,
}

fn capacity(original_maximum: Option<u64>) -> io::Result<usize> {
    let bounded = original_maximum
        .unwrap_or(MAX_SERIAL_SLOTS as u64)
        .min(MAX_SERIAL_SLOTS as u64);
    if bounded == 0 {
        return Err(refused());
    }
    usize::try_from(bounded).map_err(|_| refused())
}

fn check_socket(socket: &UnixStream) -> io::Result<()> {
    if !fcntl_getfd(socket)?.contains(FdFlags::CLOEXEC)
        || !fcntl_getfl(socket)?.contains(OFlags::NONBLOCK)
    {
        return Err(refused());
    }
    Ok(())
}

impl SerialSourcePool {
    pub(super) fn create(original_maximum: Option<u64>) -> io::Result<Self> {
        let capacity = capacity(original_maximum)?;
        let mut publishers = Vec::with_capacity(capacity);
        let mut producers = Vec::with_capacity(capacity);
        for _ in 0..capacity {
            // Creation failure starts no child. Every allocated/moved end stays
            // in an actual local owner until normal RAII release; that release
            // is not a native close-status or root-settlement receipt.
            let mut bridge = GuestSourceBridge::create()?;
            publishers.push(bridge.take_publisher()?);
            producers.push(Some(bridge.take_producer()?));
        }
        Ok(Self {
            publishers: SerialPublishers { slots: publishers },
            producers: SerialProducers {
                slots: Mutex::new(producers),
                capacity,
            },
        })
    }

    pub(super) fn into_parts(self) -> (SerialPublishers, SerialProducers) {
        (self.publishers, self.producers)
    }
}

impl SerialPublishers {
    pub(super) fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub(super) fn check(&self) -> io::Result<()> {
        for slot in &self.slots {
            check_socket(&slot.input)?;
            reply::check_reader(&slot.reply)?;
        }
        Ok(())
    }

    /// Move the original batch into its actual future bootstrap owner once.
    /// These are owned pairs, never caller-provided numeric descriptors/roles.
    #[cfg(test)]
    pub(super) fn into_slots(self) -> Vec<GuestSourcePublisher> {
        self.slots
    }

    pub(super) fn borrowed_slots(&self) -> &[GuestSourcePublisher] {
        &self.slots
    }
}

impl SerialProducers {
    pub(super) fn capacity(&self) -> usize {
        self.capacity
    }

    /// Inspect only actual still-held ends, never peer liveness or moved slots.
    pub(super) fn check(&self) -> io::Result<()> {
        let slots = self.slots.lock().map_err(|_| refused())?;
        if slots.len() != self.capacity() {
            return Err(refused());
        }
        for slot in slots.iter().flatten() {
            check_socket(&slot.input)?;
            slot.check()?;
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn take_producer(&self, sequence: u64) -> io::Result<GuestSourceProducer> {
        let index = sequence
            .checked_sub(1)
            .and_then(|index| usize::try_from(index).ok())
            .filter(|index| *index < self.capacity)
            .ok_or_else(refused)?;
        let mut slots = self.slots.lock().map_err(|_| refused())?;
        let original = slots[index].as_ref().ok_or_else(refused)?;
        check_socket(&original.input)?;
        original.check()?;
        // All fallible checks precede the move. Failure retains this same slot;
        // absence after success never permits reset or another source grant.
        slots[index].take().ok_or_else(refused)
    }
}

#[cfg(test)]
mod tests;
