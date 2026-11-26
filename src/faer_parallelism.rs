use faer::Par;
use std::sync::{Mutex, OnceLock};

#[cfg(test)]
use std::{
    cell::RefCell,
    sync::mpsc::{Receiver, Sender},
};

#[cfg(test)]
thread_local! {
    static GUARD_BOUNDARY_OBSERVER: RefCell<Option<GuardBoundaryObserverForTest>> = const { RefCell::new(None) };
}

#[cfg(test)]
struct GuardBoundaryObserverForTest {
    observer: Sender<bool>,
    proceed: Option<Receiver<()>>,
    reported: bool,
}

/// Test-only registration for observing whether a caller reaches the shared
/// guard while another caller owns it. The registration is thread-local so
/// concurrent tests cannot observe or block one another.
#[cfg(test)]
pub(crate) struct FaerGuardBoundaryObserverForTest {
    previous: Option<GuardBoundaryObserverForTest>,
}

#[cfg(test)]
pub(crate) fn observe_faer_guard_boundary_for_test(
    observer: Sender<bool>,
) -> FaerGuardBoundaryObserverForTest {
    install_guard_boundary_observer_for_test(GuardBoundaryObserverForTest {
        observer,
        proceed: None,
        reported: false,
    })
}

/// Registers a scoped test hook that holds its caller at the shared-guard
/// boundary after reporting whether the mutex was already held. This lets a
/// regression prove multiple callers reached the common boundary before it
/// changes the guard owner. The hook is test-only and thread-local.
#[cfg(test)]
pub(crate) fn observe_and_pause_faer_guard_boundary_for_test(
    observer: Sender<bool>,
    proceed: Receiver<()>,
) -> FaerGuardBoundaryObserverForTest {
    install_guard_boundary_observer_for_test(GuardBoundaryObserverForTest {
        observer,
        proceed: Some(proceed),
        reported: false,
    })
}

#[cfg(test)]
fn install_guard_boundary_observer_for_test(
    observer: GuardBoundaryObserverForTest,
) -> FaerGuardBoundaryObserverForTest {
    let previous = GUARD_BOUNDARY_OBSERVER.with(|slot| slot.replace(Some(observer)));
    FaerGuardBoundaryObserverForTest { previous }
}

#[cfg(test)]
impl Drop for FaerGuardBoundaryObserverForTest {
    fn drop(&mut self) {
        GUARD_BOUNDARY_OBSERVER.with(|slot| {
            slot.replace(self.previous.take());
        });
    }
}

fn global_parallelism_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

struct RestoreParallelism(Par);

impl Drop for RestoreParallelism {
    fn drop(&mut self) {
        faer::set_global_parallelism(self.0);
    }
}

/// Runs every faer factorization or solve under an explicit, process-wide
/// setting. faer 0.24.4 reads this setting internally, so callers must share
/// this guard rather than changing it independently.
pub(crate) fn with_faer_parallelism<T>(parallelism: Par, operation: impl FnOnce() -> T) -> T {
    let lock = global_parallelism_lock();
    #[cfg(test)]
    let observer = GUARD_BOUNDARY_OBSERVER.with(|slot| {
        let mut slot = slot.borrow_mut();
        let observer = slot.as_mut()?;
        if observer.reported {
            None
        } else {
            observer.reported = true;
            Some((observer.observer.clone(), observer.proceed.take()))
        }
    });
    #[cfg(test)]
    if let Some((observer, proceed)) = observer {
        let blocked = lock.try_lock().is_err();
        if observer.send(blocked).is_ok() {
            if let Some(proceed) = proceed {
                let _ = proceed.recv();
            }
        }
    }
    let _lock = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = faer::get_global_parallelism();
    faer::set_global_parallelism(parallelism);
    let _restore = RestoreParallelism(previous);
    operation()
}

#[cfg(test)]
pub(crate) fn current_faer_parallelism_for_test() -> Par {
    let _lock = global_parallelism_lock()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    faer::get_global_parallelism()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc::channel, thread};

    #[test]
    fn guard_boundary_observer_is_thread_local_and_restored_on_drop() {
        // Break caught: test-only guard observers must not leak into another
        // thread or survive a scoped registration, which would make unrelated
        // parallel tests observe stale synchronization events.
        let (outer_tx, outer_rx) = channel();
        let outer = observe_faer_guard_boundary_for_test(outer_tx);

        thread::spawn(|| with_faer_parallelism(Par::Seq, || ()))
            .join()
            .expect("a thread without a registration can use the shared guard");
        assert!(
            outer_rx.try_recv().is_err(),
            "the observer remains local to the registering test thread"
        );

        let (inner_tx, inner_rx) = channel();
        let (inner_proceed_tx, inner_proceed_rx) = channel();
        drop(inner_proceed_tx);
        {
            let _inner = observe_and_pause_faer_guard_boundary_for_test(inner_tx, inner_proceed_rx);
            with_faer_parallelism(Par::Seq, || ());
            let _ = inner_rx
                .recv()
                .expect("the nested registration observes its own guard boundary");
        }

        with_faer_parallelism(Par::Seq, || ());
        let _ = outer_rx
            .recv()
            .expect("dropping the nested registration restores the outer observer");
        drop(outer);

        with_faer_parallelism(Par::Seq, || ());
        assert!(
            outer_rx.try_recv().is_err(),
            "dropping the outer registration removes the test-only observer"
        );
    }
}
