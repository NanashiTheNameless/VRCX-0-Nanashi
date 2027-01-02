use std::time::{Duration, Instant};

// Waits up to `total`, parked so an idle poller costs no wakeups in between.
// To end the wait early, make `keep_waiting` false and then unpark the waiting
// thread; without the unpark it only notices at the end of `total`.
// `keep_waiting` intentionally mirrors the caller's outer loop condition so an
// in-flight wait bails early - that duplication is the point, not redundancy.
pub fn sleep_interruptibly(total: Duration, mut keep_waiting: impl FnMut() -> bool) {
    let deadline = Instant::now() + total;
    while keep_waiting() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        std::thread::park_timeout(remaining);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    use super::*;

    #[test]
    fn unpark_after_the_stop_flag_ends_the_wait_early() {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop);
        let started = Instant::now();
        let handle = std::thread::spawn(move || {
            sleep_interruptibly(Duration::from_secs(30), || {
                !stop_for_thread.load(Ordering::Acquire)
            });
        });

        stop.store(true, Ordering::Release);
        handle.thread().unpark();
        handle.join().unwrap();

        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_stray_unpark_does_not_shorten_the_wait() {
        let total = Duration::from_millis(60);
        std::thread::current().unpark();
        let started = Instant::now();

        sleep_interruptibly(total, || true);

        assert!(started.elapsed() >= total);
    }
}
