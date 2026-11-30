#![allow(unsafe_code)] // the getrusage and sysconf calls

// What getrusage(RUSAGE_SELF) says about the whole process so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    pub user_s: f64,
    pub system_s: f64,
    pub peak_rss_bytes: u64,
    pub minor_faults: u64,
    pub major_faults: u64,
}

impl Usage {
    pub fn cpu_s(&self) -> f64 {
        self.user_s + self.system_s
    }
}

// All zero when the call fails.
pub fn usage() -> Usage {
    let mut ru = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: `ru` is a valid out pointer for one rusage, and RUSAGE_SELF is always valid.
    // SAFETY: `ru` is a valid out pointer for one rusage, and RUSAGE_SELF is always valid.
    // SAFETY: `ru` is a valid out pointer for one rusage, and RUSAGE_SELF is always valid.
    // SAFETY: `ru` is a valid out pointer for one rusage, and RUSAGE_SELF is always valid.
    if unsafe { libc::getrusage(libc::RUSAGE_SELF, ru.as_mut_ptr()) } != 0 {
        return Usage::default();
    }
    // SAFETY: getrusage succeeded and filled the struct.
    // SAFETY: getrusage succeeded and filled the struct.
    // SAFETY: getrusage succeeded and filled the struct.
    // SAFETY: getrusage succeeded and filled the struct.
    let ru = unsafe { ru.assume_init() };
    let secs = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 * 1e-6;
    let unit = if cfg!(target_vendor = "apple") {
        1
    } else {
        1024
    };
    let count = |n: libc::c_long| u64::try_from(n).unwrap_or(0);
    Usage {
        user_s: secs(ru.ru_utime),
        system_s: secs(ru.ru_stime),
        peak_rss_bytes: count(ru.ru_maxrss) * unit,
        minor_faults: count(ru.ru_minflt),
        major_faults: count(ru.ru_majflt),
    }
}

// CPU time of the calling thread in seconds.
pub fn thread_cpu_s() -> f64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid out pointer, and CLOCK_THREAD_CPUTIME_ID is supported here.
    // SAFETY: `ts` is a valid out pointer, and CLOCK_THREAD_CPUTIME_ID is supported here.
    // SAFETY: `ts` is a valid out pointer, and CLOCK_THREAD_CPUTIME_ID is supported here.
    // SAFETY: `ts` is a valid out pointer, and CLOCK_THREAD_CPUTIME_ID is supported here.
    if unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) } != 0 {
        return 0.0;
    }
    ts.tv_sec as f64 + ts.tv_nsec as f64 * 1e-9
}

// Installed RAM in bytes; 8 GiB when the system does not say.
pub(crate) fn physical_memory_bytes() -> u64 {
    // SAFETY: sysconf takes a plain integer name and has no memory effects.
    // SAFETY: sysconf takes a plain integer name and has no memory effects.
    // SAFETY: sysconf takes a plain integer name and has no memory effects.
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
