//! GAIA-TV OS — Pool de workers borné réutilisé avec arrêt propre (`src/http/pool.rs`, Lot 9.7).
//! Évite de créer un thread OS par requête HTTP et garantit un nombre de threads stable.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

struct SharedQueue<J> {
    queue: Mutex<VecDeque<J>>,
    cv: Condvar,
    shutdown: AtomicBool,
    max_queue: usize,
}

pub struct BoundedWorkerPool<J: Send + 'static> {
    shared: Arc<SharedQueue<J>>,
    handles: Mutex<Vec<JoinHandle<()>>>,
}

impl<J: Send + 'static> BoundedWorkerPool<J> {
    pub fn new<F>(name_prefix: &str, workers: usize, max_queue: usize, stack_bytes: usize, handler: F) -> Self
    where
        F: Fn(J) + Send + Sync + 'static,
    {
        let shared = Arc::new(SharedQueue {
            queue: Mutex::new(VecDeque::with_capacity(max_queue)),
            cv: Condvar::new(),
            shutdown: AtomicBool::new(false),
            max_queue: max_queue.max(1),
        });
        let handler = Arc::new(handler);
        let mut handles = Vec::with_capacity(workers);

        for idx in 0..workers.max(1) {
            let sh = shared.clone();
            let cb = handler.clone();
            let tname = format!("{}-{}", name_prefix, idx);
            if let Ok(h) = std::thread::Builder::new()
                .name(tname)
                .stack_size(stack_bytes.max(64 * 1024))
                .spawn(move || loop {
                    let job_opt = {
                        let mut q = sh.queue.lock().unwrap_or_else(|e| e.into_inner());
                        while q.is_empty() && !sh.shutdown.load(Ordering::Acquire) {
                            q = sh.cv.wait(q).unwrap_or_else(|e| e.into_inner());
                        }
                        if sh.shutdown.load(Ordering::Acquire) && q.is_empty() {
                            None
                        } else {
                            q.pop_front()
                        }
                    };
                    match job_opt {
                        Some(job) => cb(job),
                        None => break,
                    }
                })
            {
                handles.push(h);
            }
        }

        Self {
            shared,
            handles: Mutex::new(handles),
        }
    }

    /// Soumet un travail ; retourne `Err(job)` immédiatement si la file bornée est pleine
    /// ou si le pool est en cours d'arrêt (permet de répondre `503 Busy` sans bloquer l'accepteur).
    pub fn try_submit(&self, job: J) -> Result<(), J> {
        if self.shared.shutdown.load(Ordering::Acquire) {
            return Err(job);
        }
        let mut q = self.shared.queue.lock().unwrap_or_else(|e| e.into_inner());
        if q.len() >= self.shared.max_queue {
            return Err(job);
        }
        q.push_back(job);
        drop(q);
        self.shared.cv.notify_one();
        Ok(())
    }

    pub fn shutdown(&self) {
        self.shared.shutdown.store(true, Ordering::Release);
        self.shared.cv.notify_all();
        let mut guards = self.handles.lock().unwrap_or_else(|e| e.into_inner());
        for h in guards.drain(..) {
            let _ = h.join();
        }
    }
}

impl<J: Send + 'static> Drop for BoundedWorkerPool<J> {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    #[test]
    fn reuses_fixed_worker_threads_and_shuts_down_cleanly() {
        let count = Arc::new(AtomicUsize::new(0));
        let tids = Arc::new(Mutex::new(HashSet::new()));
        let c2 = count.clone();
        let t2 = tids.clone();

        let pool = BoundedWorkerPool::new("gaia-test-w", 3, 64, 128 * 1024, move |_job: u32| {
            t2.lock().unwrap().insert(std::thread::current().id());
            c2.fetch_add(1, Ordering::Relaxed);
        });

        for i in 0..40 {
            pool.try_submit(i).expect("queued");
        }
        for _ in 0..50 {
            if count.load(Ordering::Relaxed) == 40 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(count.load(Ordering::Relaxed), 40);
        assert!(tids.lock().unwrap().len() <= 3);
        pool.shutdown();
        assert!(pool.try_submit(99).is_err());
    }
}
