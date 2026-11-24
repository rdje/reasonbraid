//! Source local clock must precede the Node's remaining-time calculation.
use std::io;
#[cfg(test)]
use std::os::unix::net::UnixStream;
use std::time::Instant;

use super::super::{read_until, refused, ControlIo};

// Fixed internal preface, not a timestamp, readiness or spending permission.
const SOURCE_CLOCK_STARTED: &[u8] = b"RB-SOURCE-CLOCK-1\n";

pub(in crate::node::host_admission) fn receive_source_clock(
    stream: &impl ControlIo,
    deadline: Instant,
) -> io::Result<()> {
    let mut bytes = [0; SOURCE_CLOCK_STARTED.len()];
    read_until(stream, &mut bytes, deadline)?;
    if bytes != SOURCE_CLOCK_STARTED {
        return Err(refused("fixed original source clock preface required"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::super::ControlChannel;
    use super::*;
    use std::io::Write;
    use std::time::Duration;

    #[test]
    fn original_source_clock_requires_exact_preface_before_the_existing_cut() {
        for (message, live, expected) in [
            (SOURCE_CLOCK_STARTED, true, true),
            (b"RB-SOURCE-CLOCK-2\n".as_slice(), true, false),
            (b"RB-SOURCE".as_slice(), true, false),
            (b"".as_slice(), true, false),
            (SOURCE_CLOCK_STARTED, false, false),
        ] {
            let (parent, mut source) = UnixStream::pair().unwrap();
            source.write_all(message).unwrap();
            // Exercise half-close here; raw full-peer-exit positives have
            // their own actual fixed-helper controls.
            source.shutdown(std::net::Shutdown::Write).unwrap();
            let now = Instant::now();
            let cut = if live {
                now + Duration::from_secs(1)
            } else {
                now
            };
            let parent = ControlChannel::legacy(parent);
            let result = receive_source_clock(&parent, cut);
            assert_eq!(result.is_ok(), expected, "preface {message:?}: {result:?}");
        }
    }
}
