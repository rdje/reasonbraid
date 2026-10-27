//! Original anonymous pipe allocation only; no fd-based/caller constructor.
use super::*;
use rustix::fs::{fcntl_getfl, fcntl_setfl, fstat, FileType, OFlags};
use std::io::{PipeReader, PipeWriter};
use std::os::fd::AsFd;

pub(super) struct GuestReplyPipe {
    reader: PipeReader,
    writer: PipeWriter,
}

impl GuestReplyPipe {
    pub(super) fn create() -> io::Result<Self> {
        let (reader, writer) = std::io::pipe()?;
        for fd in [reader.as_fd(), writer.as_fd()] {
            fcntl_setfl(fd, fcntl_getfl(fd)? | OFlags::NONBLOCK)?;
        }
        let pipe = Self { reader, writer };
        pipe.check()?;
        Ok(pipe)
    }

    pub(super) fn check(&self) -> io::Result<()> {
        check_end(&self.reader, OFlags::RDONLY)?;
        check_end(&self.writer, OFlags::WRONLY)
    }
}

fn check_end(fd: impl AsFd, expected: OFlags) -> io::Result<()> {
    let flags = fcntl_getfl(&fd)?;
    if !fcntl_getfd(&fd)?.contains(FdFlags::CLOEXEC)
        || !flags.contains(OFlags::NONBLOCK)
        || flags & OFlags::ACCMODE != expected
        || FileType::from_raw_mode(fstat(fd)?.st_mode) != FileType::Fifo
    {
        return Err(refused());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustix::io::fcntl_setfd;
    use std::io::{Read, Write};

    #[test]
    fn guest_source_bridge_reply_pipe_checks_actual_roles_flags_transport_and_eof() {
        let pipe = GuestReplyPipe::create().unwrap();
        pipe.check().unwrap();
        let reader_flags = fcntl_getfl(&pipe.reader).unwrap();
        fcntl_setfl(&pipe.reader, reader_flags & !OFlags::NONBLOCK).unwrap();
        assert!(pipe.check().is_err());
        fcntl_setfl(&pipe.reader, reader_flags).unwrap();
        let writer_flags = fcntl_getfd(&pipe.writer).unwrap();
        fcntl_setfd(&pipe.writer, writer_flags & !FdFlags::CLOEXEC).unwrap();
        assert!(pipe.check().is_err());
        fcntl_setfd(&pipe.writer, writer_flags).unwrap();
        pipe.check().unwrap();
        assert!(check_end(&pipe.reader, OFlags::WRONLY).is_err());
        assert!(check_end(&pipe.writer, OFlags::RDONLY).is_err());
        let GuestReplyPipe {
            mut reader,
            mut writer,
        } = pipe;
        assert_eq!(
            reader.read(&mut [0; 1]).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        writer.write_all(b"original reply").unwrap();
        let mut received = [0; 14];
        reader.read_exact(&mut received).unwrap();
        assert_eq!(&received, b"original reply");
        drop(writer);
        assert_eq!(reader.read(&mut [0; 1]).unwrap(), 0);
    }
}
