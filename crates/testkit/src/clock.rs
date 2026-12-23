use std::time::Duration;

#[derive(Debug)]
pub struct Stopped(());

impl Stopped {
    #[must_use]
    pub fn now() -> Self {
        tokio::time::pause();
        Self(())
    }

    pub async fn passes(&self, time: Duration) {
        tokio::time::advance(time).await;
    }
}

impl Drop for Stopped {
    fn drop(&mut self) {
        tokio::time::resume();
    }
}
