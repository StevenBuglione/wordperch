use std::sync::{Arc, Mutex};

use wordperch_providers_api::gate::{Outcome, Receipt};

pub(super) struct Settling<'a> {
    pub(super) receipt: &'a dyn Receipt<wordperch_store::Sqlite>,
    pub(super) reference: Arc<Mutex<Option<String>>>,
    pub(super) recorded: bool,
    pub(super) called: bool,
    pub(super) settled: bool,
}

impl<'a> Settling<'a> {
    pub(super) fn new(receipt: &'a dyn Receipt<wordperch_store::Sqlite>) -> Self {
        Self {
            receipt,
            reference: Arc::default(),
            recorded: false,
            called: false,
            settled: false,
        }
    }

    pub(super) fn settle(&mut self, outcome: Outcome) {
        if !self.settled {
            self.settled = true;
            self.receipt.settle(outcome);
        }
    }
}
