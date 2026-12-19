use std::time::{Duration, Instant};

pub fn pause(duration: Duration) {
    let started = Instant::now();
    while let Some(left) = duration.checked_sub(started.elapsed())
        && !left.is_zero()
    {
        std::thread::park_timeout(left);
    }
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
