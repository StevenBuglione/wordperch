use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::lock;
use crate::SignIn;

pub(super) struct Flow {
    pub(super) owner: String,
    pub(super) sign_in: Arc<dyn SignIn>,
    pub(super) expires: i64,
}

pub(super) struct Handoff {
    pub(super) owner: String,
    pub(super) digest: [u8; 32],
    pub(super) expires: i64,
    pub(super) redeemed: bool,
    pub(super) flow: Option<String>,
    pub(super) ended: Option<&'static str>,
}

impl Handoff {
    pub(super) const fn open(&self) -> bool {
        !self.redeemed && self.ended.is_none()
    }
}

#[derive(Default)]
pub(super) struct Open {
    pub(super) flows: Mutex<HashMap<String, Flow>>,
    pub(super) handoffs: Mutex<HashMap<String, Handoff>>,
}

#[derive(Clone, Default)]
pub struct Begun(Arc<Mutex<HashMap<String, Arc<Open>>>>);

impl std::fmt::Debug for Begun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Begun")
    }
}

impl Begun {
    pub(super) fn of(&self, provider: &str) -> Arc<Open> {
        Arc::clone(lock(&self.0).entry(provider.to_owned()).or_default())
    }
}
