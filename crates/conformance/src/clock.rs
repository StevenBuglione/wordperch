use std::time::Duration;

#[expect(
    clippy::disallowed_methods,
    reason = "the conformance client is synchronous and waits on its own thread"
)]
pub fn pause(duration: Duration) {
    std::thread::sleep(duration);
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::pause;

    #[test]
    fn pause_waits_at_least_as_long_as_asked() {
        let started = Instant::now();
        pause(Duration::from_millis(30));
        assert!(started.elapsed() >= Duration::from_millis(30));
        pause(Duration::ZERO);
    }
}
