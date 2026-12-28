use std::sync::Arc;
use std::time::Duration;

use wordperch_providers_api::accounts::MayUseAi;

use super::ReaderProviders;

pub const GLANCE: Duration = Duration::from_secs(1);
pub const NOT_OFFERED: &str = "ai_provider_not_found";
pub const NOT_PERMITTED: &str = "permission_denied";

pub type OfferedFn = Arc<dyn Fn() -> bool + Send + Sync>;

impl ReaderProviders {
    #[must_use]
    pub fn while_offered(mut self, offered: OfferedFn) -> Self {
        self.offered = offered;
        self
    }

    #[must_use]
    pub fn while_permitted(mut self, permitted: MayUseAi) -> Self {
        self.permitted = permitted;
        self
    }

    pub fn offered(&self, reader: &str) -> bool {
        self.operated_by(reader) && (self.offered)()
    }

    pub(super) fn withheld(&self, reader: &str) -> Option<&'static str> {
        if !(self.permitted)(reader) {
            Some(NOT_PERMITTED)
        } else if self.offered(reader) {
            None
        } else {
            Some(NOT_OFFERED)
        }
    }

    pub(super) async fn withdrawn(&self, reader: &str) -> &'static str {
        loop {
            if let Some(why) = self.withheld(reader) {
                return why;
            }
            tokio::time::sleep(GLANCE).await;
        }
    }
}
