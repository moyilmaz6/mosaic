use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;

use rayon::{ThreadPool, ThreadPoolBuildError, ThreadPoolBuilder};

thread_local! {
    static CURRENT: RefCell<Option<Arc<Shared>>> = const { RefCell::new(None) };
}

struct Shared {
    pool: ThreadPool,
    threads: usize,
}

// A rayon pool of its own; a `Budget` made inside `install` sends its lane threads' parallel work back to it.
pub struct Pool(Arc<Shared>);

impl Pool {
    // One worker more than `threads`: the worker running `install`'s closure blocks while a budget's lanes work.
    pub fn new(threads: usize) -> Result<Pool, ThreadPoolBuildError> {
        let pool = ThreadPoolBuilder::new().num_threads(threads + 1).build()?;
        Ok(Pool(Arc::new(Shared { pool, threads })))
    }

    pub fn install<R: Send>(&self, f: impl FnOnce() -> R + Send) -> R {
        let shared = Arc::clone(&self.0);
        self.0.pool.install(move || {
            struct Reset;
            impl Drop for Reset {
                fn drop(&mut self) {
                    CURRENT.with(|c| *c.borrow_mut() = None);
                }
            }
            CURRENT.with(|c| *c.borrow_mut() = Some(shared));
            let _reset = Reset;
            f()
        })
    }
}

// Bytes that work in flight may hold at once.
pub struct Budget {
    total: u64,
    state: Mutex<State>,
    freed: Condvar,
    pool: Option<Arc<Shared>>,
}

struct State {
    used: u64,
    // Tickets: permits are granted in the order they were asked for.
    next: u64,
    serving: u64,
}

// Held bytes, returned on drop.
pub struct Permit<'a> {
    budget: &'a Budget,
    bytes: u64,
}

impl Budget {
    pub fn new(total: u64) -> Budget {
        Budget {
            total: total.max(1),
            state: Mutex::new(State {
                used: 0,
                next: 0,
                serving: 0,
            }),
            freed: Condvar::new(),
            pool: CURRENT.with(|c| c.borrow().clone()),
        }
    }

    // Blocks until every earlier request is granted and `bytes` fit; more than the whole budget waits for all of it.
    pub fn acquire(&self, bytes: u64) -> Permit<'_> {
        let bytes = bytes.min(self.total);
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let ticket = s.next;
        s.next += 1;
        while s.serving != ticket || s.used + bytes > self.total {
            s = self.freed.wait(s).unwrap_or_else(PoisonError::into_inner);
        }
        s.used += bytes;
        s.serving += 1;
        self.freed.notify_all();
        Permit {
            budget: self,
            bytes,
        }
    }

    // Runs every job on its own lane thread, largest cost first, each under a permit of its cost; results
    // in job order, or the first error, after which no new job starts. Jobs' parallel work goes to the
    // rayon pool it was made in (the global one outside a `Pool`); call it from outside that pool, so no worker waits for a permit.
    pub fn each<J: Sync, T: Send, E: Send>(
        &self,
        jobs: &[J],
        cost: impl Fn(&J) -> u64 + Sync,
        run: impl Fn(&J) -> Result<T, E> + Sync,
    ) -> Result<Vec<T>, E> {
        self.each_with(jobs, cost, || (), |_, j| run(j))
    }

    // As `each`, with state made once per lane and lent to each of its jobs.
    pub fn each_with<J: Sync, S: Send, T: Send, E: Send>(
        &self,
        jobs: &[J],
        cost: impl Fn(&J) -> u64 + Sync,
        init: impl Fn() -> S + Sync,
        run: impl Fn(&mut S, &J) -> Result<T, E> + Sync,
    ) -> Result<Vec<T>, E> {
        let mut order: Vec<(u64, usize)> = jobs.iter().map(&cost).zip(0..).collect();
        order.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let next = AtomicUsize::new(0);
        let failed = AtomicBool::new(false);
        let lanes = self
            .pool
            .as_ref()
            .map_or_else(rayon::current_num_threads, |p| p.threads)
            .min(jobs.len());
        let mut done: Vec<(usize, Result<T, E>)> = thread::scope(|s| {
            let lanes: Vec<_> = (0..lanes)
                .map(|_| {
                    s.spawn(|| {
                        let mut state = init();
                        let mut out = Vec::new();
                        while !failed.load(Ordering::Relaxed)
                            && let Some(&(bytes, i)) =
                                order.get(next.fetch_add(1, Ordering::Relaxed))
                        {
                            let _permit = self.acquire(bytes);
                            if failed.load(Ordering::Relaxed) {
                                break;
                            }
                            let r = match &self.pool {
                                Some(shared) => shared.pool.install(|| run(&mut state, &jobs[i])),
                                None => run(&mut state, &jobs[i]),
                            };
                            if r.is_err() {
                                failed.store(true, Ordering::Relaxed);
                            }
                            out.push((i, r));
                        }
                        out
                    })
                })
                .collect();
            lanes
                .into_iter()
                .flat_map(|l| l.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect()
        });
        done.sort_unstable_by_key(|d| d.0);
        done.into_iter().map(|d| d.1).collect()
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        let mut s = self
            .budget
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        s.used -= self.bytes;
        self.budget.freed.notify_all();
    }
}
