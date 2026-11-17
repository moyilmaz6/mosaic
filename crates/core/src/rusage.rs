#![allow(unsafe_code)] // the one getrusage call
#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

// Process CPU time (user + system) in seconds and peak RSS in bytes, from getrusage(RUSAGE_SELF).
pub(crate) fn usage() -> (f64, u64) {
    todo!()
}
