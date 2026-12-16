//! Background job manager: a de-duplicating queue served by worker threads.
//! Every job can report progress and be cancelled; finished jobs are kept for the dashboard.

use std::collections::VecDeque;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
}

impl JobStatus {
    pub fn label(&self) -> &'static str {
        match self {
            JobStatus::Queued => "Queued",
            JobStatus::Running => "Running",
            JobStatus::Done => "Done",
            JobStatus::Failed => "Failed",
            JobStatus::Cancelled => "Cancelled",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Low = 0,
    Normal = 1,
    High = 2,
}

#[derive(Clone, Debug)]
pub struct JobInfo {
    pub id: u64,
    pub key: String,
    pub kind: String,
    pub title: String,
    pub status: JobStatus,
    pub progress: f32,
    pub message: String,
    pub queued_at: chrono::DateTime<chrono::Local>,
    pub started: Option<Instant>,
    pub elapsed: Duration,
    cancel: Arc<AtomicBool>,
}

type JobFn = Box<dyn FnOnce(&JobCtx) -> Result<String, String> + Send>;

struct Queued {
    info: JobInfo,
    priority: Priority,
    run: JobFn,
}

#[derive(Default)]
struct State {
    queue: VecDeque<Queued>,
    running: Vec<JobInfo>,
    finished: VecDeque<JobInfo>,
    shutdown: bool,
}

#[derive(Clone)]
pub struct JobManager {
    state: Arc<(Mutex<State>, Condvar)>,
    next_id: Arc<AtomicU64>,
    on_finish: Arc<Mutex<Option<Box<dyn Fn(&JobInfo) + Send>>>>,
}

/// Handed to a running job.
pub struct JobCtx {
    pub id: u64,
    cancel: Arc<AtomicBool>,
    state: Arc<(Mutex<State>, Condvar)>,
}

impl JobCtx {
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Returns `Err("Cancelled")` once the user has cancelled the job.
    pub fn check(&self) -> Result<(), String> {
        if self.is_cancelled() {
            Err("Cancelled".into())
        } else {
            Ok(())
        }
    }

    pub fn progress(&self, done: usize, total: usize) {
        let p = if total == 0 {
            0.0
        } else {
            done as f32 / total as f32
        };
        self.update(|j| j.progress = p.clamp(0.0, 1.0));
    }

    pub fn message(&self, msg: impl Into<String>) {
        let m = msg.into();
        self.update(|j| j.message = m);
    }

    fn update(&self, f: impl FnOnce(&mut JobInfo)) {
        let mut st = self.state.0.lock().unwrap();
        if let Some(j) = st.running.iter_mut().find(|j| j.id == self.id) {
            f(j);
        }
    }

    /// A context for running job code directly (tests, command line).
    pub fn detached() -> JobCtx {
        JobCtx {
            id: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            state: Arc::new((Mutex::new(State::default()), Condvar::new())),
        }
    }
}

pub struct Snapshot {
    pub running: Vec<JobInfo>,
    pub queued: Vec<JobInfo>,
    pub finished: Vec<JobInfo>,
}

impl JobManager {
    pub fn new(workers: usize) -> JobManager {
        let m = JobManager {
            state: Arc::new((Mutex::new(State::default()), Condvar::new())),
            next_id: Arc::new(AtomicU64::new(1)),
            on_finish: Arc::new(Mutex::new(None)),
        };
        for n in 0..workers.max(1) {
            let mm = m.clone();
            std::thread::Builder::new()
                .name(format!("job-worker-{n}"))
                .spawn(move || mm.worker())
                .expect("spawn worker");
        }
        m
    }

    pub fn set_on_finish(&self, f: impl Fn(&JobInfo) + Send + 'static) {
        *self.on_finish.lock().unwrap() = Some(Box::new(f));
    }

    /// Queues a job. Returns None when a job with the same key is already queued or running.
    pub fn submit(
        &self,
        key: impl Into<String>,
        kind: &str,
        title: impl Into<String>,
        priority: Priority,
        run: impl FnOnce(&JobCtx) -> Result<String, String> + Send + 'static,
    ) -> Option<u64> {
        let key = key.into();
        let (lock, cv) = &*self.state;
        let mut st = lock.lock().unwrap();
        if st.shutdown
            || st.queue.iter().any(|q| q.info.key == key)
            || st.running.iter().any(|r| r.key == key)
        {
            return None;
        }
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let info = JobInfo {
            id,
            key,
            kind: kind.to_string(),
            title: title.into(),
            status: JobStatus::Queued,
            progress: 0.0,
            message: String::new(),
            queued_at: chrono::Local::now(),
            started: None,
            elapsed: Duration::ZERO,
            cancel: Arc::new(AtomicBool::new(false)),
        };
        // Higher priority jobs go before lower ones; equal priorities keep FIFO order.
        let pos = st
            .queue
            .iter()
            .position(|q| q.priority < priority)
            .unwrap_or(st.queue.len());
        st.queue.insert(
            pos,
            Queued {
                info,
                priority,
                run: Box::new(run),
            },
        );
        cv.notify_one();
        Some(id)
    }

    pub fn cancel(&self, id: u64) {
        let (lock, _) = &*self.state;
        let mut st = lock.lock().unwrap();
        if let Some(pos) = st.queue.iter().position(|q| q.info.id == id) {
            let q = st.queue.remove(pos).unwrap();
            let mut info = q.info;
            info.status = JobStatus::Cancelled;
            st.finished.push_front(info);
        }
        if let Some(j) = st.running.iter().find(|j| j.id == id) {
            j.cancel.store(true, Ordering::SeqCst);
        }
    }

    pub fn cancel_all(&self) {
        let ids: Vec<u64> = {
            let st = self.state.0.lock().unwrap();
            st.queue
                .iter()
                .map(|q| q.info.id)
                .chain(st.running.iter().map(|r| r.id))
                .collect()
        };
        for id in ids {
            self.cancel(id);
        }
    }

    pub fn clear_finished(&self) {
        self.state.0.lock().unwrap().finished.clear();
    }

    pub fn snapshot(&self) -> Snapshot {
        let st = self.state.0.lock().unwrap();
        let mut running = st.running.clone();
        for r in running.iter_mut() {
            if let Some(s) = r.started {
                r.elapsed = s.elapsed();
            }
        }
        Snapshot {
            running,
            queued: st.queue.iter().map(|q| q.info.clone()).collect(),
            finished: st.finished.iter().cloned().collect(),
        }
    }

    pub fn busy(&self) -> bool {
        let st = self.state.0.lock().unwrap();
        !st.queue.is_empty() || !st.running.is_empty()
    }

    /// Waits until the queue is empty and nothing runs (tests and `--screenshot` start-up).
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if !self.busy() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    pub fn shutdown(&self) {
        let (lock, cv) = &*self.state;
        let mut st = lock.lock().unwrap();
        st.shutdown = true;
        for r in &st.running {
            r.cancel.store(true, Ordering::SeqCst);
        }
        cv.notify_all();
    }

    fn worker(&self) {
        loop {
            let job = {
                let (lock, cv) = &*self.state;
                let mut st = lock.lock().unwrap();
                loop {
                    if st.shutdown {
                        return;
                    }
                    if let Some(q) = st.queue.pop_front() {
                        let mut info = q.info.clone();
                        info.status = JobStatus::Running;
                        info.started = Some(Instant::now());
                        st.running.push(info);
                        break q;
                    }
                    st = cv.wait(st).unwrap();
                }
            };
            let ctx = JobCtx {
                id: job.info.id,
                cancel: job.info.cancel.clone(),
                state: self.state.clone(),
            };
            log::info!(target: "comicscache::jobs", "Started job {} ({})", job.info.title, job.info.kind);
            let result = std::panic::catch_unwind(AssertUnwindSafe(|| (job.run)(&ctx)));
            let (status, message) = match result {
                Ok(Ok(msg)) => (JobStatus::Done, msg),
                Ok(Err(e)) if ctx.is_cancelled() => (JobStatus::Cancelled, e),
                Ok(Err(e)) => (JobStatus::Failed, e),
                Err(_) => (
                    JobStatus::Failed,
                    "The job crashed; see the log for details".to_string(),
                ),
            };
            let finished = {
                let mut st = self.state.0.lock().unwrap();
                let pos = st.running.iter().position(|r| r.id == ctx.id);
                let mut info = pos.map(|p| st.running.remove(p)).unwrap_or(job.info);
                info.status = status;
                if !message.is_empty() {
                    info.message = message;
                }
                if status == JobStatus::Done {
                    info.progress = 1.0;
                }
                info.elapsed = info.started.map(|s| s.elapsed()).unwrap_or_default();
                st.finished.push_front(info.clone());
                while st.finished.len() > 200 {
                    st.finished.pop_back();
                }
                info
            };
            match status {
                JobStatus::Failed => {
                    log::warn!(target: "comicscache::jobs", "Job {} failed: {}", finished.title, finished.message)
                }
                _ => {
                    log::info!(target: "comicscache::jobs", "Job {} {}: {}", finished.title, status.label(), finished.message)
                }
            }
            if let Some(cb) = self.on_finish.lock().unwrap().as_ref() {
                cb(&finished);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_dedups_and_cancels() {
        let jm = JobManager::new(1);
        let gate = Arc::new(AtomicBool::new(false));
        let g = gate.clone();
        let a = jm.submit("slow", "test", "slow job", Priority::Normal, move |ctx| {
            while !g.load(Ordering::SeqCst) {
                ctx.check()?;
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok("ok".into())
        });
        assert!(a.is_some());
        assert!(jm
            .submit("slow", "test", "dup", Priority::Normal, |_| Ok(
                String::new()
            ))
            .is_none());
        let b = jm
            .submit("other", "test", "other", Priority::High, |_| {
                Ok("done".into())
            })
            .unwrap();
        std::thread::sleep(Duration::from_millis(50));
        jm.cancel(a.unwrap());
        assert!(jm.wait_idle(Duration::from_secs(5)));
        let snap = jm.snapshot();
        let fa = snap.finished.iter().find(|j| j.id == a.unwrap()).unwrap();
        assert_eq!(fa.status, JobStatus::Cancelled);
        let fb = snap.finished.iter().find(|j| j.id == b).unwrap();
        assert_eq!(fb.status, JobStatus::Done);
        gate.store(true, Ordering::SeqCst);
    }

    #[test]
    fn panics_become_failures() {
        let jm = JobManager::new(1);
        let id = jm
            .submit("p", "test", "panics", Priority::Normal, |_| panic!("boom"))
            .unwrap();
        assert!(jm.wait_idle(Duration::from_secs(5)));
        let snap = jm.snapshot();
        assert_eq!(
            snap.finished.iter().find(|j| j.id == id).unwrap().status,
            JobStatus::Failed
        );
    }
}
