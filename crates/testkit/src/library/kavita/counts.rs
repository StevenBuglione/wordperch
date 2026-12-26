use std::sync::atomic::Ordering;
use std::time::Duration;

use super::FakeKavita;

impl FakeKavita {
    #[must_use]
    pub fn covers_sent(&self) -> u64 {
        self.holdings.covers_sent.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn asked(&self) -> u64 {
        self.holdings.asked.load(Ordering::SeqCst)
    }

    pub fn delay_downloads(&self, wait: Duration) {
        let millis = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
        self.holdings.download_wait.store(millis, Ordering::SeqCst);
    }
}
