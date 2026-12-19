use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use zeroize::Zeroizing;
pub mod realtime;

#[derive(Debug, Clone, Copy)]
pub struct Times {
    pub prompt: Duration,
    pub sign_in: Duration,
    pub run: Duration,
    pub disconnect: Duration,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            prompt: Duration::from_secs(30),
            sign_in: Duration::from_mins(15),
            run: Duration::from_secs(120),
            disconnect: Duration::from_secs(30),
        }
    }
}
