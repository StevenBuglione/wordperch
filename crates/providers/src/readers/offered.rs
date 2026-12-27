use std::sync::Arc;
use std::time::Duration;

use super::ReaderProviders;

pub const GLANCE: Duration = Duration::from_secs(1);
pub const NOT_OFFERED: &str = "ai_provider_not_found";

pub type OfferedFn = Arc<dyn Fn() -> bool + Send + Sync>;

impl ReaderProviders {
    #[must_use]
    pub fn while_offered(mut self, offered: OfferedFn) -> Self {
        self.offered = offered;
        self
    }

    pub fn offered(&self, reader: &str) -> bool {
        self.operated_by(reader) && (self.offered)()
    }

    pub(super) async fn withdrawn(&self, reader: &str) {
        while self.offered(reader) {
            tokio::time::sleep(GLANCE).await;
        }
    }
}
