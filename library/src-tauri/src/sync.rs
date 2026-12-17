//! Poison-tolerant helpers for the few `std::sync::Mutex` guards that sit on the
//! Codex and MCP inter-process paths.
//!
//! Those guards protect short-lived bookkeeping (pending request tables, stderr
//! rings, reliable-event cursors). A panic while one of them is held used to
//! poison the mutex, after which *every* later lock attempt panicked as well —
//! turning a single transient fault into a permanently dead connection that only
//! an application restart could clear. The data behind these guards stays
//! well-formed across such a panic, so recovering the inner value is both safe
//! and strictly better than cascading the failure.
//!
//! Locks that guard cross-command application state live in `app_state` and use
//! `tokio::sync` primitives, which do not poison; they need no helper here.

use std::sync::{Mutex, MutexGuard};

pub trait LockExt<T> {
    /// Locks the mutex, recovering the guarded value if a previous holder
    /// panicked instead of propagating the poison.
    fn lock_recover(&self) -> MutexGuard<'_, T>;
}

impl<T> LockExt<T> for Mutex<T> {
    fn lock_recover(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::LockExt;
    use std::sync::{Arc, Mutex};

    #[test]
    fn recovers_from_a_poisoned_mutex() {
        let guarded = Arc::new(Mutex::new(vec![1_u32, 2, 3]));
        let poisoner = Arc::clone(&guarded);

        let panicked = std::thread::spawn(move || {
            let mut held = poisoner.lock().expect("first lock cannot be poisoned");
            held.push(4);
            panic!("simulated fault while the lock is held");
        })
        .join();
        assert!(panicked.is_err(), "the helper thread must have panicked");
        assert!(guarded.lock().is_err(), "the mutex must now be poisoned");

        let recovered = guarded.lock_recover();
        assert_eq!(*recovered, vec![1, 2, 3, 4]);
    }

    #[test]
    fn behaves_like_lock_when_healthy() {
        let guarded = Mutex::new(0_u32);
        *guarded.lock_recover() += 7;
        assert_eq!(*guarded.lock_recover(), 7);
    }
}
