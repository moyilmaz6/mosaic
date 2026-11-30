use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

// Paths removed when their guard drops, or by the panic hook before a `panic = "abort"` build aborts.
static PATHS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

pub struct RemoveOnExit(PathBuf);

impl RemoveOnExit {
    pub fn new(path: PathBuf) -> RemoveOnExit {
        lock().push(path.clone());
        RemoveOnExit(path)
    }
}

impl Drop for RemoveOnExit {
    fn drop(&mut self) {
        let mut paths = lock();
        if let Some(i) = paths.iter().rposition(|p| *p == self.0) {
            paths.swap_remove(i);
        }
        drop(paths);
        remove(&self.0);
    }
}

// Chains a hook that removes every guarded path after the previous hook reports the panic.
pub fn remove_on_panic() {
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        report(info);
        if let Ok(paths) = PATHS.try_lock() {
            paths.iter().for_each(|p| remove(p));
        }
    }));
}

fn lock() -> std::sync::MutexGuard<'static, Vec<PathBuf>> {
    PATHS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn remove(path: &Path) {
    let _ = match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => fs::remove_dir_all(path),
        _ => fs::remove_file(path),
    };
}
