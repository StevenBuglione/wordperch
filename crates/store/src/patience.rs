use std::time::{Duration, Instant};

use crate::StoreError;

const PAUSE: Duration = Duration::from_millis(20);

#[expect(
    clippy::disallowed_methods,
    reason = "this blocks a thread that serves nobody yet, while another process holds the database"
)]
pub fn block_until_free<T>(
    patience: Duration,
    mut attempt: impl FnMut() -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    let begun = Instant::now();
    loop {
        match attempt() {
            Err(error) if error.is_busy() && begun.elapsed() < patience => std::thread::sleep(PAUSE),
            ended => return ended,
        }
    }
}
