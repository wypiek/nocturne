// The Windows desktop client exposes the same framed RPC stream on named pipes.
use std::{
    cell::Cell,
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    ptr::null_mut,
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::System::Pipes::PeekNamedPipe;

pub(super) struct Pipe {
    file: File,
    timeout: Cell<Duration>,
}

impl Pipe {
    pub fn open(index: u8) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(0) // SECURITY_ANONYMOUS
            .open(format!(r"\\.\pipe\discord-ipc-{index}"))?;
        Ok(Self {
            file,
            timeout: Cell::new(Duration::from_secs(2)),
        })
    }

    pub fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.timeout.set(timeout.unwrap_or(Duration::MAX));
        Ok(())
    }
}

impl Read for Pipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let start = Instant::now();
        loop {
            let mut available = 0;
            // SAFETY: File owns the live handle, and the sole output pointer
            // refers to a writable u32. No buffer is passed for the peek.
            let ok = unsafe {
                PeekNamedPipe(
                    self.file.as_raw_handle(),
                    null_mut(),
                    0,
                    null_mut(),
                    &mut available,
                    null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            if available > 0 {
                let count = buf.len().min(available as usize);
                return self.file.read(&mut buf[..count]);
            }
            if start.elapsed() >= self.timeout.get() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Write for Pipe {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.file.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}
