use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

/// `std`'s `UnixStream`, with one promise `std` does not keep on every Unix:
/// **[`shutdown`](Self::shutdown) ends a read that another thread is waiting in**. The wire
/// link relies on this to stop its reader; the Windows stream makes the same guarantee.
///
/// macOS does not always keep it: a `shutdown` that lands while the reading thread is entering
/// `recv` leaves that thread waiting for good (about once in a thousand), and whoever joins it
/// waits with it. A thread waiting in `poll` is always woken by it. So a read first waits in `poll`
/// until the socket has something to say — data, its end, or its shutdown — and only then reads,
/// which then never waits.
///
/// * A clone is the same socket, not a duplicate of it, as on Windows.
/// * A read honours the read timeout as `std`'s does, ending with `WouldBlock` when it passes.
#[derive(Debug)]
pub(crate) struct UnixStream(Arc<net::UnixStream>);

impl UnixStream {
    pub(crate) fn connect(path: impl AsRef<Path>) -> io::Result<Self> {
        net::UnixStream::connect(path).map(Self::from)
    }

    #[cfg(test)]
    pub(crate) fn pair() -> io::Result<(Self, Self)> {
        net::UnixStream::pair().map(|(a, b)| (Self::from(a), Self::from(b)))
    }

    pub(crate) fn try_clone(&self) -> io::Result<Self> {
        Ok(Self(Arc::clone(&self.0)))
    }

    pub(crate) fn set_read_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.0.set_read_timeout(timeout)
    }

    pub(crate) fn set_write_timeout(&self, timeout: Option<Duration>) -> io::Result<()> {
        self.0.set_write_timeout(timeout)
    }

    pub(crate) fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        self.0.shutdown(how)
    }

    /// Wait until the socket has something to read, has ended or was shut down — or the read
    /// timeout passes, which ends with `WouldBlock` as `std`'s read does.
    fn wait_readable(&self) -> io::Result<()> {
        let timeout = self.0.read_timeout()?.map_or(-1, |t| {
            i32::try_from(t.as_millis().max(1)).unwrap_or(i32::MAX)
        });
        let mut socket = libc::pollfd {
            fd: self.0.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        loop {
            // SAFETY: `socket` is one live `pollfd`, and its descriptor is this stream's own for as
            // long as the call lasts.
            match unsafe { libc::poll(&mut socket, 1, timeout) } {
                0 => return Err(io::ErrorKind::WouldBlock.into()),
                n if n > 0 => return Ok(()),
                _ => {
                    let error = io::Error::last_os_error();
                    if error.kind() != io::ErrorKind::Interrupted {
                        return Err(error);
                    }
                }
            }
        }
    }
}

impl From<net::UnixStream> for UnixStream {
    fn from(stream: net::UnixStream) -> Self {
        Self(Arc::new(stream))
    }
}

impl Read for UnixStream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.wait_readable()?;
        (&*self.0).read(buffer)
    }
}

impl Write for UnixStream {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        (&*self.0).write(buffer)
    }
    fn flush(&mut self) -> io::Result<()> {
        (&*self.0).flush()
    }
}

#[derive(Debug)]
pub(crate) struct UnixListener(net::UnixListener);

impl UnixListener {
    pub(crate) fn bind(path: impl AsRef<Path>) -> io::Result<Self> {
        net::UnixListener::bind(path).map(Self)
    }

    pub(crate) fn incoming(&self) -> impl Iterator<Item = io::Result<UnixStream>> + '_ {
        self.0.incoming().map(|stream| stream.map(UnixStream::from))
    }
}

use super::FileIdentity;

/// Whether `path` is a socket itself, not a link to one.
pub(crate) fn is_socket(path: &Path) -> io::Result<bool> {
    Ok(std::fs::symlink_metadata(path)?.file_type().is_socket())
}

pub(crate) fn identity(path: &Path) -> io::Result<FileIdentity> {
    let metadata = std::fs::symlink_metadata(path)?;
    Ok((metadata.dev(), metadata.ino()))
}

/// Mode `0600`: the owner reads and writes, nobody else.
pub(crate) fn restrict_to_owner(path: &Path) -> io::Result<()> {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

/// Start `command` in a process group of its own, so the terminal's job control and its hang-up
/// signal do not reach it.
pub(crate) fn detach(command: &mut Command) -> &mut Command {
    command.process_group(0)
}
