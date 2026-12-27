use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::watch;

#[derive(Debug)]
pub(crate) struct Moved {
    written: AtomicBool,
    told: watch::Sender<u64>,
}

impl Moved {
    pub(crate) const fn new(told: watch::Sender<u64>) -> Self {
        Self {
            written: AtomicBool::new(false),
            told,
        }
    }

    pub(crate) fn written(&self) {
        self.written.store(true, Ordering::Release);
    }

    pub(crate) fn tell(&self) {
        if self.written.swap(false, Ordering::AcqRel) {
            self.told.send_modify(|times| *times = times.wrapping_add(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_was_written_is_told_and_only_once() {
        let told = watch::Sender::new(0);
        let moved = Moved::new(told.clone());
        moved.tell();
        assert_eq!(*told.borrow(), 0);
        moved.written();
        moved.written();
        moved.tell();
        moved.tell();
        assert_eq!(*told.borrow(), 1);
    }
}
