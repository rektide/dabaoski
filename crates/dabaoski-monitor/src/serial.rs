//! Lightweight Linux `termios` (via `libc`, zero `libudev` dependency) serial
//! port wrapper and Baochip Dabao CDC-ACM port discovery.

use std::ffi::CString;
use std::fs;
use std::io;
use std::os::fd::RawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// Discover the default Baochip Dabao USB CDC-ACM serial device:
/// 1. First matching `/dev/serial/by-id/*Baochip*` entry (sorted).
/// 2. Fallback to `/dev/ttyACM0` if present.
pub fn discover_port() -> Option<PathBuf> {
    let by_id = Path::new("/dev/serial/by-id");
    if let Ok(entries) = fs::read_dir(by_id) {
        let mut matches: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .filter(|e| {
                let name = e.file_name();
                let lower = name.to_string_lossy().to_ascii_lowercase();
                lower.contains("baochip")
            })
            .map(|e| e.path())
            .collect();
        matches.sort();
        if let Some(first) = matches.into_iter().next() {
            return Some(first);
        }
    }

    let fallback = PathBuf::from("/dev/ttyACM0");
    if fallback.exists() {
        Some(fallback)
    } else {
        None
    }
}

/// Raw 115200 8N1 POSIX serial port backed by Linux `termios`.
pub struct SerialPort {
    fd: RawFd,
}

impl SerialPort {
    /// Open `path` in raw 115200 8N1 mode with no hardware/software flow control.
    pub fn open(path: &Path) -> io::Result<Self> {
        let cpath = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path contains NUL"))?;

        // Open non-blocking first so carrier-detect never stalls open(), then clear O_NONBLOCK.
        // SAFETY: `cpath` is a valid NUL-terminated path pointer.
        let fd = unsafe {
            libc::open(
                cpath.as_ptr(),
                libc::O_RDWR | libc::O_NOCTTY | libc::O_NONBLOCK,
            )
        };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }

        let port = Self { fd };
        port.configure_raw_115200()?;
        Ok(port)
    }

    fn configure_raw_115200(&self) -> io::Result<()> {
        // Clear O_NONBLOCK so writes complete reliably while reads use poll() timeouts.
        // SAFETY: `self.fd` is an open file descriptor owned by `self`.
        let flags = unsafe { libc::fcntl(self.fd, libc::F_GETFL) };
        if flags < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: clearing O_NONBLOCK on our open fd.
        if unsafe { libc::fcntl(self.fd, libc::F_SETFL, flags & !libc::O_NONBLOCK) } < 0 {
            return Err(io::Error::last_os_error());
        }

        // SAFETY: zero-initialized termios filled immediately by tcgetattr.
        let mut tio: libc::termios = unsafe { std::mem::zeroed() };
        if unsafe { libc::tcgetattr(self.fd, &mut tio) } != 0 {
            return Err(io::Error::last_os_error());
        }

        // SAFETY: standard POSIX/glibc cfmakeraw + speed configuration.
        unsafe {
            libc::cfmakeraw(&mut tio);
            libc::cfsetispeed(&mut tio, libc::B115200);
            libc::cfsetospeed(&mut tio, libc::B115200);
        }

        // 8N1, ignore modem status lines, enable receiver, disable flow control.
        tio.c_cflag &= !(libc::PARENB | libc::CSTOPB | libc::CSIZE | libc::CRTSCTS);
        tio.c_cflag |= libc::CS8 | libc::CLOCAL | libc::CREAD;
        tio.c_iflag &= !(libc::IXON | libc::IXOFF | libc::IXANY);

        // Non-blocking VMIN=0 / VTIME=1 (100 ms) so poll()+read() never hangs.
        tio.c_cc[libc::VMIN] = 0;
        tio.c_cc[libc::VTIME] = 1;

        if unsafe { libc::tcsetattr(self.fd, libc::TCSANOW, &tio) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // Flush any stale boot-time or pre-open bytes sitting in the kernel tty
        // RX/TX queues so command #1 starts cleanly aligned.
        // SAFETY: `self.fd` is an open tty file descriptor owned by `self`.
        if unsafe { libc::tcflush(self.fd, libc::TCIOFLUSH) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Wait up to `timeout_ms` for readable bytes and read into `buf`.
    /// Returns `Ok(0)` on timeout.
    pub fn read_timeout(&mut self, buf: &mut [u8], timeout_ms: i32) -> io::Result<usize> {
        let mut pfd = libc::pollfd {
            fd: self.fd,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: valid pointer to single pollfd struct.
        let ready = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if ready < 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted {
                return Ok(0);
            }
            return Err(err);
        }
        if ready == 0 {
            return Ok(0);
        }
        if (pfd.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL)) != 0
            && (pfd.revents & libc::POLLIN) == 0
        {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "serial device disconnected",
            ));
        }
        // SAFETY: `buf` is valid for `buf.len()` bytes.
        let n = unsafe { libc::read(self.fd, buf.as_mut_ptr().cast(), buf.len()) };
        if n < 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::WouldBlock || err.kind() == io::ErrorKind::Interrupted {
                return Ok(0);
            }
            return Err(err);
        }
        Ok(n as usize)
    }

    /// Drain any stale bytes already queued in the kernel RX buffer without
    /// blocking, passing each drained chunk to `on_chunk`.
    pub fn drain_rx(&mut self, mut on_chunk: impl FnMut(&[u8])) -> io::Result<()> {
        let mut buf = [0u8; 512];
        for _ in 0..16 {
            let n = self.read_timeout(&mut buf, 0)?;
            if n == 0 {
                break;
            }
            on_chunk(&buf[..n]);
        }
        Ok(())
    }

    /// Write all bytes in `data` to the serial port, guarding each chunk with a
    /// 100 ms `POLLOUT` timeout so stalled/non-reading USB CDC-ACM ports return
    /// `io::ErrorKind::TimedOut` instead of blocking the caller indefinitely.
    pub fn write_all(&mut self, mut data: &[u8]) -> io::Result<()> {
        while !data.is_empty() {
            let mut pfd = libc::pollfd {
                fd: self.fd,
                events: libc::POLLOUT,
                revents: 0,
            };
            // SAFETY: valid pointer to single pollfd struct.
            let ready = unsafe { libc::poll(&mut pfd, 1, 100) };
            if ready < 0 {
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(err);
            }
            if ready == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "serial write timed out (device not reading)",
                ));
            }
            if (pfd.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL)) != 0
                && (pfd.revents & libc::POLLOUT) == 0
            {
                return Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "serial device disconnected during write",
                ));
            }
            // SAFETY: `data` is valid for `data.len()` bytes.
            let n = unsafe { libc::write(self.fd, data.as_ptr().cast(), data.len()) };
            if n < 0 {
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(err);
            }
            if n == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "serial write returned zero bytes",
                ));
            }
            data = &data[n as usize..];
        }
        Ok(())
    }
}

impl Drop for SerialPort {
    fn drop(&mut self) {
        // SAFETY: `self.fd` is owned exclusively by `self`.
        unsafe {
            libc::close(self.fd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_all_times_out_when_peer_does_not_read() {
        let mut fds = [-1 as libc::c_int; 2];
        // SAFETY: valid 2-element array for libc::pipe.
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let read_fd = fds[0];
        let write_fd = fds[1];

        // Fill the kernel pipe buffer non-blockingly so POLLOUT stops asserting.
        // SAFETY: valid write_fd owned by this test.
        let flags = unsafe { libc::fcntl(write_fd, libc::F_GETFL) };
        assert!(flags >= 0);
        assert_eq!(
            unsafe { libc::fcntl(write_fd, libc::F_SETFL, flags | libc::O_NONBLOCK) },
            0
        );
        let filler = [0xAAu8; 4096];
        loop {
            let n = unsafe { libc::write(write_fd, filler.as_ptr().cast(), filler.len()) };
            if n <= 0 {
                break;
            }
        }
        // Restore blocking mode like SerialPort::configure_raw_115200 does.
        assert_eq!(unsafe { libc::fcntl(write_fd, libc::F_SETFL, flags) }, 0);

        let mut port = SerialPort { fd: write_fd };
        let err = port
            .write_all(b"ping")
            .expect_err("write to full stalled pipe must time out");
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);

        drop(port);
        // SAFETY: read_fd is owned by this test.
        unsafe {
            libc::close(read_fd);
        }
    }
}
