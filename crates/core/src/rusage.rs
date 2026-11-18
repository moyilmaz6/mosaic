#![allow(unsafe_code)] // the getrusage and sysconf calls

// Process CPU time (user + system) in seconds and peak RSS in bytes, from getrusage(RUSAGE_SELF).
pub fn usage() -> (f64, u64) {
    let mut ru = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: `ru` is a valid out pointer for one rusage, and RUSAGE_SELF is always valid.
    if unsafe { libc::getrusage(libc::RUSAGE_SELF, ru.as_mut_ptr()) } != 0 {
        return (0.0, 0);
    }
    // SAFETY: getrusage succeeded and filled the struct.
    let ru = unsafe { ru.assume_init() };
    let secs = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 * 1e-6;
    let unit = if cfg!(target_vendor = "apple") {
        1
    } else {
        1024
    };
    (
        secs(ru.ru_utime) + secs(ru.ru_stime),
        u64::try_from(ru.ru_maxrss).unwrap_or(0) * unit,
    )
}

// CPU time of the calling thread in seconds.
pub fn thread_cpu_s() -> f64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid out pointer, and CLOCK_THREAD_CPUTIME_ID is supported here.
    if unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) } != 0 {
        return 0.0;
    }
    ts.tv_sec as f64 + ts.tv_nsec as f64 * 1e-9
}

// Installed RAM in bytes; 8 GiB when the system does not say.
pub(crate) fn physical_memory_bytes() -> u64 {
    // SAFETY: sysconf takes a plain integer name and has no memory effects.
    let (pages, size) = unsafe {
        (
            libc::sysconf(libc::_SC_PHYS_PAGES),
            libc::sysconf(libc::_SC_PAGESIZE),
        )
    };
    match (u64::try_from(pages), u64::try_from(size)) {
        (Ok(pages), Ok(size)) if pages > 0 && size > 0 => pages * size,
        _ => 8 << 30,
    }
}
