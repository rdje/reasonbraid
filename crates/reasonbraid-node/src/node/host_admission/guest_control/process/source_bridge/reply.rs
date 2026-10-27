//! Original anonymous pipe allocation only; no fd-based/caller constructor.
use super::*;
use rustix::fs::{fcntl_getfl, fcntl_setfl, fstat, FileType, OFlags};
use std::io::{PipeReader, PipeWriter};
use std::os::fd::AsFd;

pub(super) struct GuestReplyPipe {
    reader: Option<PipeReader>,
    writer: Mutex<Option<PipeWriter>>,
}

impl GuestReplyPipe {
    pub(super) fn create() -> io::Result<Self> {
        let (reader, writer) = std::io::pipe()?;
        for fd in [reader.as_fd(), writer.as_fd()] {
            fcntl_setfl(fd, fcntl_getfl(fd)? | OFlags::NONBLOCK)?;
        }
        let pipe = Self {
            reader: Some(reader),
            writer: Mutex::new(Some(writer)),
        };
        pipe.check()?;
        Ok(pipe)
    }

    pub(super) fn check(&self) -> io::Result<()> {
        if let Some(reader) = &self.reader {
            check_reader(reader)?;
        }
        let writer = self.writer.lock().map_err(|_| refused())?;
        if let Some(writer) = writer.as_ref() {
            check_writer(writer)?;
        }
        Ok(())
    }

    pub(super) fn take_reader(&mut self) -> io::Result<PipeReader> {
        check_reader(self.reader.as_ref().ok_or_else(refused)?)?;
        self.reader.take().ok_or_else(refused)
    }

    pub(super) fn take_writer(&self) -> io::Result<PipeWriter> {
        let mut writer = self.writer.lock().map_err(|_| refused())?;
        check_writer(writer.as_ref().ok_or_else(refused)?)?;
        writer.take().ok_or_else(refused)
    }
}

pub(super) fn check_reader(fd: &PipeReader) -> io::Result<()> {
    check_end(fd, OFlags::RDONLY)
}
pub(super) fn check_writer(fd: &PipeWriter) -> io::Result<()> {
    check_end(fd, OFlags::WRONLY)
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
        let mut pipe = GuestReplyPipe::create().unwrap();
        pipe.check().unwrap();
        let reader_flags = fcntl_getfl(pipe.reader.as_ref().unwrap()).unwrap();
        fcntl_setfl(
            pipe.reader.as_ref().unwrap(),
            reader_flags & !OFlags::NONBLOCK,
        )
        .unwrap();
        assert!(pipe.check().is_err());
        fcntl_setfl(pipe.reader.as_ref().unwrap(), reader_flags).unwrap();
        let writer_flags = {
            let writer = pipe.writer.lock().unwrap();
            let writer = writer.as_ref().unwrap();
            let flags = fcntl_getfd(writer).unwrap();
            fcntl_setfd(writer, flags & !FdFlags::CLOEXEC).unwrap();
            flags
        };
        assert!(pipe.check().is_err());
        fcntl_setfd(pipe.writer.lock().unwrap().as_ref().unwrap(), writer_flags).unwrap();
        pipe.check().unwrap();
        assert!(check_end(pipe.reader.as_ref().unwrap(), OFlags::WRONLY).is_err());
        assert!(check_end(
            pipe.writer.lock().unwrap().as_ref().unwrap(),
            OFlags::RDONLY
        )
        .is_err());
        let mut reader = pipe.take_reader().unwrap();
        let mut writer = pipe.take_writer().unwrap();
        assert!(pipe.take_reader().is_err());
        assert!(pipe.take_writer().is_err());
        pipe.check().unwrap();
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
