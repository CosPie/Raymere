//! A bounded last-value mailbox per physical display, with independent
//! channels per VCP. A busy I²C bus never stalls UI submission or other buses.
use crate::hardware::{CONTRAST, Driver, LIGHT, Reading, SDR, VOLUME};
use parking_lot::{Condvar, Mutex};
use std::{
    collections::VecDeque,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

#[derive(Debug, Copy, Clone)]
pub struct Job {
    pub feature: u16,
    pub raw: Option<u32>,
    pub seq: u64,
}

pub struct Completed {
    pub job: Job,
    pub result: Result<Option<Reading>, String>,
    pub elapsed: Duration,
    pub retried: bool,
    pub verification: bool,
    pub interval_ms: u64,
}

#[derive(Default)]
struct Queue {
    items: VecDeque<Job>,
    stopped: bool,
    check: Option<(Instant, u64)>,
}

#[derive(Default)]
struct Mailbox {
    queue: Mutex<Queue>,
    ready: Condvar,
}

// Start-to-start budget. Fast, healthy buses can follow a high-refresh
// slider. Slow calls already consume their budget, so never sleep again
// for the duration of a blocking transfer. Back off after transport errors.
#[derive(Default)]
struct Pace {
    average_us: u64,
    penalty_ms: u64,
}
impl Pace {
    fn observe(&mut self, elapsed: Duration, failed: bool) -> u64 {
        let us = elapsed.as_micros().clamp(1, 100_000) as u64;
        self.average_us = if self.average_us == 0 {
            us
        } else {
            (3 * self.average_us + us) / 4
        };
        self.penalty_ms = if failed {
            (self.penalty_ms * 2).clamp(40, 160)
        } else {
            self.penalty_ms / 2
        };
        // Count time already spent in the blocking driver. Rounding up
        // can turn a few microseconds into a whole Windows timer tick.
        (self.average_us / 1000).clamp(8, 100).max(self.penalty_ms)
    }
}

pub struct Worker(Arc<Mailbox>);

impl Worker {
    pub fn start(mut driver: Box<dyn Driver>, notify: impl Fn(Completed) + Send + 'static) -> Self {
        let shared = Arc::new(Mailbox::default());
        let mailbox = shared.clone();
        thread::spawn(move || {
            let mut allowed = Instant::now();
            let mut pace = Pace::default();
            loop {
                let (job, verification) = {
                    let mut q = mailbox.queue.lock();
                    loop {
                        if q.stopped {
                            return;
                        }
                        if q.items.is_empty() {
                            if let Some((due, seq)) = q.check {
                                let deadline = due.max(allowed);
                                if Instant::now() >= deadline {
                                    q.check = None;
                                    break (
                                        Job {
                                            feature: LIGHT,
                                            raw: None,
                                            seq,
                                        },
                                        true,
                                    );
                                }
                                mailbox.ready.wait_until(&mut q, deadline);
                            } else {
                                mailbox.ready.wait(&mut q);
                            }
                        } else if Instant::now() < allowed {
                            mailbox.ready.wait_until(&mut q, allowed);
                        } else {
                            let index = q.items.iter().position(|j| j.raw.is_some()).unwrap_or(0);
                            break (q.items.remove(index).expect("non-empty queue"), false);
                        }
                    }
                };
                let start = Instant::now();
                let mut retried = false;
                let result = if let Some(value) = job.raw {
                    let mut result = driver.write(job.feature, value);
                    // Never repeat an input switch or power command. Only retry
                    // idempotent sliders when the user hasn't already moved on.
                    if result.is_err() && matches!(job.feature, LIGHT | SDR | VOLUME | CONTRAST) {
                        let should_retry = {
                            let mut q = mailbox.queue.lock();
                            if q.items.is_empty() && !q.stopped {
                                mailbox.ready.wait_for(&mut q, Duration::from_millis(65));
                            }
                            !q.stopped && q.items.is_empty()
                        };
                        if should_retry {
                            retried = true;
                            result = driver.write(job.feature, value);
                        }
                    }
                    result.map(|_| None)
                } else {
                    driver.read(job.feature).map(Some)
                };
                let elapsed = start.elapsed();
                let interval_ms = if job.raw.is_some()
                    && matches!(job.feature, LIGHT | SDR | VOLUME | CONTRAST)
                {
                    pace.observe(elapsed, retried || result.is_err())
                } else {
                    16
                };
                let budget = Duration::from_millis(interval_ms);
                allowed = if elapsed >= Duration::from_millis(8)
                    && elapsed.abs_diff(budget) < Duration::from_millis(2)
                    && pace.penalty_ms == 0
                {
                    start + elapsed
                } else {
                    start + budget
                };
                notify(Completed {
                    job,
                    result,
                    elapsed,
                    verification,
                    interval_ms,
                    retried,
                });
            }
        });
        Self(shared)
    }

    // No timer thread or periodic polling. Superseded checks are discarded
    // before touching the bus, and a new write always outranks a read.
    pub fn verify_later(&self, seq: Option<u64>) {
        let mut q = self.0.queue.lock();
        q.check = seq.map(|s| (Instant::now() + Duration::from_millis(320), s));
        self.0.ready.notify_one();
    }

    /// Return whether an older pending sample was coalesced.
    pub fn submit(&self, job: Job) -> bool {
        let mut q = self.0.queue.lock();
        if job.feature == LIGHT {
            q.check = None;
        }
        if let Some(item) = q.items.iter_mut().find(|item| item.feature == job.feature) {
            *item = job;
            return true;
        }
        q.items.push_back(job);
        self.0.ready.notify_one();
        false
    }
}

impl Worker {
    // Retire the handle on its owner thread before a display mode change.
    pub fn stop(&self) {
        self.0.queue.lock().stopped = true;
        self.0.ready.notify_one();
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::Simulated;
    use std::{collections::HashMap, sync::mpsc};

    fn worker(delay: u64, fail: bool) -> (Worker, mpsc::Receiver<Completed>) {
        let (tx, rx) = mpsc::channel();
        let values = HashMap::from([
            (
                LIGHT,
                Reading {
                    value: 1,
                    min: 0,
                    max: 100,
                },
            ),
            (
                VOLUME,
                Reading {
                    value: 5,
                    min: 0,
                    max: 100,
                },
            ),
        ]);
        let driver = Simulated {
            values,
            delay: Duration::from_millis(delay),
            fail,
        };
        (
            Worker::start(Box::new(driver), move |done| {
                let _ = tx.send(done);
            }),
            rx,
        )
    }

    #[test]
    fn adaptive_budget_recovers_from_bus_errors() {
        let mut fast = Pace::default();
        let mut slow = Pace::default();
        assert_eq!(fast.observe(Duration::from_millis(2), false), 8);
        assert_eq!(slow.observe(Duration::from_millis(60), false), 60);
        assert_eq!(fast.observe(Duration::from_millis(2), true), 40);
        for _ in 0..8 {
            fast.observe(Duration::from_millis(2), false);
        }
        assert_eq!(fast.observe(Duration::from_millis(2), false), 8);
    }

    #[test]
    fn newer_write_cancels_scheduled_check() {
        let (w, rx) = worker(1, false);
        w.verify_later(Some(1));
        w.submit(Job {
            feature: LIGHT,
            raw: Some(44),
            seq: 2,
        });
        let done = rx.recv_timeout(Duration::from_secs(1)).unwrap();
        assert!(!done.verification);
        w.verify_later(Some(2));
        let check = rx.recv_timeout(Duration::from_secs(1)).unwrap();
        assert!(check.verification);
        assert_eq!(check.job.seq, 2);
        assert_eq!(check.result.unwrap().unwrap().value, 44);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn latest_value_wins_without_dropping_other_controls() {
        let (w, rx) = worker(35, false);
        for seq in 1..=1000 {
            w.submit(Job {
                feature: LIGHT,
                raw: Some((seq % 101) as u32),
                seq,
            });
            if seq == 50 {
                w.submit(Job {
                    feature: VOLUME,
                    raw: Some(61),
                    seq,
                });
            }
        }
        let mut last = 0;
        let mut volume = false;
        let mut calls = 0;
        while last != 1000 || !volume {
            let msg = rx.recv_timeout(Duration::from_secs(2)).unwrap();
            assert!(msg.result.is_ok());
            calls += 1;
            if msg.job.feature == LIGHT {
                last = msg.job.seq;
            } else {
                volume = true;
            }
        }
        assert!(calls < 10, "{calls}");
    }

    #[test]
    fn reports_errors_after_single_retry() {
        let (w, rx) = worker(1, true);
        w.submit(Job {
            feature: LIGHT,
            raw: Some(10),
            seq: 1,
        });
        let msg = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(msg.retried && msg.result.is_err());
    }

    #[test]
    fn independent_writers_allow_a_fast_display_to_finish_first() {
        let (slow, s) = worker(180, false);
        let (fast, f) = worker(2, false);
        let job = Job {
            feature: LIGHT,
            raw: Some(41),
            seq: 1,
        };
        slow.submit(job);
        fast.submit(job);
        assert!(f.recv_timeout(Duration::from_secs(1)).is_ok());
        assert!(s.try_recv().is_err());
        assert!(s.recv_timeout(Duration::from_secs(1)).is_ok());
    }
}
