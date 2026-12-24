use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use wordperch_intelligence_api::providers::BoxFuture;
use wordperch_intelligence_api::providers::turns::{Opened, ToolFn, Turn, Turns};

pub const ADDRESS: &str = "10.89.0.3";
pub const TOKEN: &str = "wpt_test";

#[derive(Debug, Default)]
pub struct OneTurn {
    opened: Mutex<Vec<Turn>>,
    closed: Mutex<Vec<String>>,
    renewed: AtomicUsize,
}

impl OneTurn {
    pub fn shared() -> Arc<dyn Turns> {
        Arc::new(Self::default())
    }

    pub fn opened(&self) -> Vec<Turn> {
        self.opened.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn renewed(&self) -> usize {
        self.renewed.load(Ordering::Acquire)
    }

    pub fn closed(&self) -> Vec<String> {
        self.closed.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl Turns for OneTurn {
    fn open(&self, turn: Turn, _used: ToolFn) -> Opened {
        self.opened.lock().unwrap_or_else(PoisonError::into_inner).push(turn);
        Opened {
            token: TOKEN.to_owned(),
            names: vec!["search_book".to_owned(), "read_conversation".to_owned()],
        }
    }

    fn renew(&self, _token: &str) {
        self.renewed.fetch_add(1, Ordering::AcqRel);
    }

    fn close(&self, token: &str) {
        let mut closed = self.closed.lock().unwrap_or_else(PoisonError::into_inner);
        closed.push(token.to_owned());
    }

    fn answer(&self, _authorization: String, _body: String) -> BoxFuture<'static, (u16, String)> {
        Box::pin(async { (503, String::new()) })
    }
}
