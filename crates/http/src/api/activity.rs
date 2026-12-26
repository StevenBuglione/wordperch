use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use axum::body::{Body, HttpBody as _};
use axum::http::{Method, header};
use axum::response::Response;
use http_body_util::BodyExt as _;
use wordperch_store::now;

const SMALL: [&str; 4] = ["text/", "image/", "application/json", "application/problem+json"];

#[derive(Debug, Clone, Copy)]
pub(super) struct OnlyNews;

#[derive(Debug, Clone)]
pub(super) struct Activity(Arc<Counts>);

#[derive(Debug)]
struct Counts {
    open: AtomicUsize,
    last: AtomicI64,
}

#[derive(Debug)]
pub(super) struct InUse {
    counts: Arc<Counts>,
    lasting: bool,
}

impl Default for Activity {
    fn default() -> Self {
        Self(Arc::new(Counts {
            open: AtomicUsize::new(0),
            last: AtomicI64::new(now()),
        }))
    }
}

impl Drop for InUse {
    fn drop(&mut self) {
        if self.lasting {
            self.counts.last.fetch_max(now(), Ordering::Relaxed);
        }
        self.counts.open.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Activity {
    fn begin(&self, lasting: bool) -> InUse {
        self.0.open.fetch_add(1, Ordering::Relaxed);
        InUse {
            counts: Arc::clone(&self.0),
            lasting,
        }
    }

    pub(super) fn talk(&self) -> InUse {
        self.begin(true)
    }

    pub(super) fn change(&self, method: &Method) -> Option<InUse> {
        (!method.is_safe()).then(|| self.begin(false))
    }

    pub(super) fn quiet_since(&self, moment: i64) -> bool {
        self.0.open.load(Ordering::Relaxed) == 0 && self.0.last.load(Ordering::Relaxed) <= moment
    }

    pub(super) fn sends(&self, reply: Response) -> Response {
        let kind = reply.headers().get(header::CONTENT_TYPE);
        let kind = kind.and_then(|kind| kind.to_str().ok()).unwrap_or("text/");
        let news = reply.extensions().get::<OnlyNews>().is_some();
        if news || SMALL.iter().any(|small| kind.starts_with(small)) || reply.body().is_end_stream() {
            return reply;
        }
        let in_use = self.begin(true);
        let (mut parts, body) = reply.into_parts();
        if let (Some(size), false) = (
            body.size_hint().exact(),
            parts.headers.contains_key(header::CONTENT_LENGTH),
        ) {
            parts.headers.insert(header::CONTENT_LENGTH, size.into());
        }
        let held = body.map_frame(move |frame| {
            let _: &InUse = &in_use;
            frame
        });
        Response::from_parts(parts, Body::new(held))
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Bytes;

    use super::*;

    fn reply(kind: &str, body: Body) -> Response {
        Response::builder()
            .header(header::CONTENT_TYPE, kind)
            .body(body)
            .unwrap()
    }

    fn music() -> Body {
        Body::from_stream(futures_util::stream::iter([
            Ok::<_, std::io::Error>(Bytes::from_static(b"one")),
            Ok(Bytes::from_static(b"two")),
        ]))
    }

    fn since(activity: &Activity, moment: i64) {
        activity.0.last.store(moment, Ordering::Relaxed);
    }

    #[tokio::test]
    async fn a_stream_counts_until_it_ends_and_as_use_afterwards() {
        let activity = Activity::default();
        since(&activity, 5);
        let sent = activity.sends(reply("audio/mpeg", music()));
        assert!(!activity.quiet_since(5));
        assert_eq!(sent.into_body().collect().await.unwrap().to_bytes(), "onetwo");
        assert!(!activity.quiet_since(5), "someone listened just now");
        assert!(activity.quiet_since(now() + 1));
    }

    #[test]
    fn a_download_that_is_given_up_no_longer_counts() {
        let activity = Activity::default();
        let sent = activity.sends(reply("application/epub+zip", Body::from("a book")));
        assert_eq!(sent.headers()[header::CONTENT_LENGTH], "6");
        assert!(!activity.quiet_since(i64::MAX));
        drop(sent);
        assert!(activity.quiet_since(now() + 1));
    }

    #[test]
    fn an_app_that_only_asks_for_news_keeps_nobody_waiting() {
        let activity = Activity::default();
        since(&activity, 5);
        let mut news = reply("application/x-ndjson", music());
        news.extensions_mut().insert(OnlyNews);
        let sent = [
            activity.sends(news),
            activity.sends(reply("application/json", music())),
            activity.sends(reply("text/event-stream", music())),
            activity.sends(reply("image/png", music())),
        ];
        assert!(activity.quiet_since(5));
        drop(sent);
        assert!(activity.quiet_since(5));
    }

    #[test]
    fn a_call_and_an_upload_count_while_they_last() {
        let activity = Activity::default();
        let call = activity.talk();
        assert!(!activity.quiet_since(i64::MAX));
        drop(call);
        assert!(activity.quiet_since(now() + 1));
        since(&activity, 5);
        assert!(activity.change(&Method::GET).is_none());
        let upload = activity.change(&Method::POST);
        assert!(!activity.quiet_since(i64::MAX));
        drop(upload);
        assert!(activity.quiet_since(5));
    }
}
