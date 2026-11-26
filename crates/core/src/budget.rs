use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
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
    // Queues whose head waits for the budget to drain until it fits; while any does, no other queue is granted.
    draining: usize,
}

// Held bytes, returned on drop.
struct Permit<'a> {
    budget: &'a Budget,
    bytes: u64,
}

// One `each` call's jobs not yet granted, as (cost clamped to the budget, job index).
struct Queue {
    // Jobs above a lane's share, ascending by (cost, descending index): the last is the largest, earliest.
    big: Vec<(u64, usize)>,
    // The others, in job order.
    rest: VecDeque<(u64, usize)>,
    // Jobs granted ahead of the head since it became the head.
    passed: usize,
    draining: bool,
}

enum Step {
    Grant(u64, usize),
    Wait,
    Exit,
}

impl Budget {
    pub fn new(total: u64) -> Budget {
        Budget {
            total: total.max(1),
            state: Mutex::new(State {
                used: 0,
                draining: 0,
            }),
            freed: Condvar::new(),
            pool: CURRENT.with(|c| c.borrow().clone()),
        }
    }

    // The order `each` starts jobs of these costs in when each fits as it comes up: the jobs above a lane's
    // share largest first, then the rest in job order.
    pub fn order(&self, costs: &[u64]) -> Vec<usize> {
        let q = self.queue(costs.iter().copied());
        q.big.iter().rev().chain(&q.rest).map(|&(_, i)| i).collect()
    }

    // Runs every job on a lane thread under a permit of its cost, in `order`; a head that does not fit lets
    // up to a lane count of smaller jobs start ahead of it, then waits for the budget to drain. Results in
    // job order, or the first error, after which no new job starts. Jobs' parallel work goes to the rayon
    // pool it was made in (the global one outside a `Pool`); call it from outside that pool, so no worker
    // waits for a permit.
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
        let lanes = self.lanes();
        let queue = Mutex::new(self.queue(jobs.iter().map(cost)));
        let failed = AtomicBool::new(false);
        let mut done: Vec<(usize, Result<T, E>)> = thread::scope(|s| {
            let threads: Vec<_> = (0..lanes.min(jobs.len()))
                .map(|_| {
                    s.spawn(|| {
                        let mut state = init();
                        let mut out = Vec::new();
                        while let Some((_permit, i)) = self.admit(&queue, lanes, &failed) {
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
            threads
                .into_iter()
                .flat_map(|l| l.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect()
        });
        done.sort_unstable_by_key(|d| d.0);
        done.into_iter().map(|d| d.1).collect()
    }

    fn lanes(&self) -> usize {
        self.pool
            .as_ref()
            .map_or_else(rayon::current_num_threads, |p| p.threads)
    }

    fn queue(&self, costs: impl Iterator<Item = u64>) -> Queue {
        let share = self.total / self.lanes().max(1) as u64;
        let (mut big, rest): (Vec<_>, Vec<_>) = costs
            .map(|c| c.min(self.total))
            .zip(0..)
            .partition(|&(c, _)| c > share);
        big.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
        Queue {
            big,
            rest: rest.into(),
            passed: 0,
            draining: false,
        }
    }

    // The next job of `queue` once it may start, under a permit of its cost; None when the queue is done or failed.
    fn admit(
        &self,
        queue: &Mutex<Queue>,
        lanes: usize,
        failed: &AtomicBool,
    ) -> Option<(Permit<'_>, usize)> {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            let draining = s.draining;
            let step = {
                let mut q = queue.lock().unwrap_or_else(PoisonError::into_inner);
                q.step(&mut s, self.total, lanes, failed.load(Ordering::Relaxed))
            };
            match step {
                Step::Grant(bytes, i) => {
                    self.freed.notify_all();
                    return Some((
                        Permit {
                            budget: self,
                            bytes,
                        },
                        i,
                    ));
                }
                Step::Exit => {
                    if s.draining != draining {
                        self.freed.notify_all();
                    }
                    return None;
                }
                Step::Wait => {
                    if s.draining != draining {
                        self.freed.notify_all();
                    }
                    s = self.freed.wait(s).unwrap_or_else(PoisonError::into_inner);
                }
            }
        }
    }
}

impl Queue {
    fn step(&mut self, s: &mut State, total: u64, lanes: usize, failed: bool) -> Step {
        if failed {
            self.undrain(s);
            return Step::Exit;
        }
        let Some(&(cost, i)) = self.big.last().or(self.rest.front()) else {
            return Step::Exit;
        };
        if s.draining > 0 && !self.draining {
            return Step::Wait;
        }
        let room = total - s.used;
        if cost <= room {
            if self.big.pop().is_none() {
                self.rest.pop_front();
            }
            self.passed = 0;
            self.undrain(s);
            s.used += cost;
            return Step::Grant(cost, i);
        }
        if !self.draining && self.passed < lanes {
            let below = &self.big[..self.big.len().saturating_sub(1)];
            let fit = below.partition_point(|&(c, _)| c <= room);
            let ahead = if fit > 0 {
                Some(self.big.remove(fit - 1))
            } else {
                let k = self.rest.iter().take(lanes).position(|&(c, _)| c <= room);
                k.and_then(|k| self.rest.remove(k))
            };
            if let Some((cost, i)) = ahead {
                self.passed += 1;
                s.used += cost;
                return Step::Grant(cost, i);
            }
        }
        if !self.draining {
            self.draining = true;
            s.draining += 1;
        }
        Step::Wait
    }

    fn undrain(&mut self, s: &mut State) {
        if self.draining {
            self.draining = false;
            s.draining -= 1;
        }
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

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    // Ingest runs a plain and a held `each` on one budget at once; an oversized head or a failure must stall neither.
    #[test]
    fn two_calls_with_an_oversized_job_and_a_failure_both_finish_in_job_order() {
        let budget = Budget::new(100);
        let sizes: Vec<u64> = vec![10, 250, 30, 60, 5, 100, 40, 80, 20];
        let ids: Vec<u64> = (0..24).collect();
        let pause = || thread::sleep(Duration::from_millis(2));
        let (sized, failing) = thread::scope(|s| {
            let sized = s.spawn(|| {
                budget.each(
                    &sizes,
                    |&c| c,
                    |&c| {
                        pause();
                        Ok::<u64, u64>(c)
                    },
                )
            });
            let failing = s.spawn(|| {
                budget.each(
                    &ids,
                    |_| 30,
                    |&j| {
                        pause();
                        if j == 7 { Err(j) } else { Ok(j) }
                    },
                )
            });
            (sized.join().unwrap(), failing.join().unwrap())
        });
        assert_eq!(sized, Ok(sizes));
        assert_eq!(failing, Err(7));
        let state = budget.state.lock().unwrap();
        assert_eq!((state.used, state.draining), (0, 0));
    }
}
