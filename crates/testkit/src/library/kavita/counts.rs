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

    #[must_use]
    pub fn book_bytes_sent(&self) -> u64 {
        self.holdings.sent.load(Ordering::SeqCst)
    }

    pub fn send_only_whole_books(&self) {
        self.holdings.whole_only.store(true, Ordering::SeqCst);
    }

    #[must_use]
    pub fn downloads_asked(&self) -> u64 {
        self.holdings.downloads_asked.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn most_downloads_at_once(&self) -> u64 {
        self.holdings.most_downloads.load(Ordering::SeqCst)
    }

    pub fn answer_downloads(&self, status: u16) {
        self.holdings.download_answer.store(status, Ordering::SeqCst);
    }

    pub fn delay_downloads(&self, wait: Duration) {
        let millis = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
        self.holdings.download_wait.store(millis, Ordering::SeqCst);
    }
}
