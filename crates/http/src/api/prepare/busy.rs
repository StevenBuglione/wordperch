use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::body::Body;
use axum::response::Response;
use futures_util::StreamExt as _;

#[derive(Debug, Default)]
pub(in crate::api) struct Busy {
    readers: AtomicUsize,
}

#[derive(Debug)]
pub(in crate::api) struct Reading(Arc<Busy>);

impl Busy {
    pub(in crate::api) fn reading(self: &Arc<Self>) -> Reading {
        self.readers.fetch_add(1, Ordering::SeqCst);
        Reading(Arc::clone(self))
    }

    pub(in crate::api) fn anyone(&self) -> bool {
        self.readers.load(Ordering::SeqCst) > 0
    }
}

impl Reading {
    pub(in crate::api) fn until_sent(self, reply: Response) -> Response {
        reply.map(|body| {
            Body::from_stream(body.into_data_stream().map(move |chunk| {
                let _still = &self;
                chunk
            }))
        })
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        self.0.readers.fetch_sub(1, Ordering::SeqCst);
    }
}
