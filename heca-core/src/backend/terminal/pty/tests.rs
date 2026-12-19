use super::{PtyError, PtyOperation};
use std::error::Error;
use std::io;

use super::read_ends_the_reader;

/// **An interrupted read must not end the reader thread**.
///
/// The thread owns the only cloned read handle on the PTY master. When it returns, that handle
/// drops, the kernel hangs up the terminal and the child's process group gets `SIGHUP` — so
/// ending the thread *kills whatever is running in the pane*, and heca then closes the pane
/// because its child exited.
///
/// `EINTR` is routine: a signal arriving while a read is blocked interrupts it and the caller
/// reads again. Resizing a PTY raises `SIGWINCH`, and a mouse divider drag resizes on every
/// frame — so a pane would vanish mid-drag after a few attempts, while the keyboard resize
/// never did it.
#[test]
fn an_interrupted_read_does_not_end_the_reader() {
    assert!(
        !read_ends_the_reader(&io::Error::from(io::ErrorKind::Interrupted)),
        "EINTR means read again — ending here SIGHUPs the user's shell",
    );
    assert!(
        !read_ends_the_reader(&io::Error::from(io::ErrorKind::WouldBlock)),
        "nothing to read yet is not the end of the terminal",
    );
}

/// The other half: a genuinely broken master still ends the reader, so a dead PTY does not
/// leave a thread spinning on it forever.
#[test]
fn a_real_read_failure_still_ends_the_reader() {
    for kind in [
        io::ErrorKind::BrokenPipe,
        io::ErrorKind::PermissionDenied,
        io::ErrorKind::Other,
    ] {
        assert!(
            read_ends_the_reader(&io::Error::from(kind)),
            "{kind:?} is not recoverable — the reader must stop",
        );
    }
}

#[test]
fn pty_error_preserves_operation_and_source() {
    let err = PtyError::new(PtyOperation::Resize, io::Error::other("boom"));

    assert_eq!(err.operation(), PtyOperation::Resize);
    assert_eq!(err.to_string(), "failed to resize PTY: boom");
    assert_eq!(
        err.source()
            .expect("pty error should expose a source")
            .to_string(),
        "boom"
    );
}
