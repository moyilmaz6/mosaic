use std::io;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use kiln_core::report::Run;
use notify::{Event, RecursiveMode, Watcher};

use crate::run::{bake, io_err};
use crate::{BakeOptions, Result};

const QUIET: Duration = Duration::from_millis(200);

// Re-bakes on every profile change, with the archive just written as the cache.
pub(crate) fn watch(opts: &BakeOptions, run: &mut Run) -> Result<()> {
    let Some(profile) = &opts.profile else {
        let nothing = io::Error::new(
            io::ErrorKind::InvalidInput,
            "the embedded profile never changes",
        );
        return Err(io_err("<embedded profile>".as_ref())(nothing));
    };
    let (tx, rx) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(tx)?;
    // The directory, so a save by rename is seen.
    let dir = profile
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(".".as_ref());
    watcher.watch(dir, RecursiveMode::NonRecursive)?;
    let name = profile.file_name();
    let touches = |event: &Event| {
        !event.kind.is_access() && event.paths.iter().any(|p| p.file_name() == name)
    };
    let opts = BakeOptions {
        cold: false,
        ..opts.clone()
    };
    loop {
        wait(&rx, &touches)?;
        if let Err(error) = bake(&opts, run) {
            eprintln!("kiln: {error}");
        }
    }
}

// Blocks until an event touches the profile, then until events stop for `QUIET`.
fn wait(rx: &Receiver<notify::Result<Event>>, touches: &impl Fn(&Event) -> bool) -> Result<()> {
    loop {
        if touches(&rx.recv().map_err(disconnected)??) {
            break;
        }
    }
    while let Ok(event) = rx.recv_timeout(QUIET) {
        event?;
    }
    Ok(())
}

fn disconnected(_: mpsc::RecvError) -> notify::Error {
    notify::Error::generic("the file watcher stopped")
}
