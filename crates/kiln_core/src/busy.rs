use std::fs::TryLockError;
use std::io::{self, Error, ErrorKind};

// The outcome of a try_lock, with `message` when another run holds it; a file system without locks lets every run through.
pub fn unless_busy(locked: Result<(), TryLockError>, message: &str) -> io::Result<()> {
    match locked {
        Err(TryLockError::WouldBlock) => Err(Error::new(ErrorKind::ResourceBusy, message)),
        Err(TryLockError::Error(e)) if e.kind() != ErrorKind::Unsupported => Err(e),
        _ => Ok(()),
    }
}
