use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tauri_plugin_shell::process::CommandChild;
use tokio::sync::{Mutex, Notify};

pub struct ActiveTask {
    pub child: Option<CommandChild>,
    pub pid: u32,
    pub paused: bool,
    pub cancelled: bool,
    pub target_dir: String,
}

pub struct ConcurrencyGuard {
    state: Arc<ConcurrencyLimiter>,
}

impl Drop for ConcurrencyGuard {
    fn drop(&mut self) {
        self.state.active.fetch_sub(1, Ordering::SeqCst);
        self.state.notify.notify_one();
    }
}

pub struct ConcurrencyLimiter {
    active: AtomicUsize,
    max: AtomicUsize,
    notify: Notify,
}

impl ConcurrencyLimiter {
    pub fn new(max: usize) -> Self {
        Self {
            active: AtomicUsize::new(0),
            max: AtomicUsize::new(max.clamp(1, 5)),
            notify: Notify::new(),
        }
    }

    pub fn set_max(&self, max: usize) {
        self.max.store(max.clamp(1, 5), Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub async fn acquire(self: &Arc<Self>) -> ConcurrencyGuard {
        loop {
            let current = self.active.load(Ordering::SeqCst);
            let limit = self.max.load(Ordering::SeqCst);
            if current < limit {
                if self
                    .active
                    .compare_exchange(current, current + 1, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
                {
                    return ConcurrencyGuard {
                        state: Arc::clone(self),
                    };
                }
            } else {
                self.notify.notified().await;
            }
        }
    }
}

pub struct QueueState {
    pub tasks: Mutex<HashMap<String, ActiveTask>>,
    pub limiter: Arc<ConcurrencyLimiter>,
}

impl QueueState {
    pub fn new() -> Self {
        Self {
            tasks: Mutex::new(HashMap::new()),
            limiter: Arc::new(ConcurrencyLimiter::new(5)),
        }
    }
}
