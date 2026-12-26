use std::io::Write as _;

use axum::body::{Body, HttpBody as _, to_bytes};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use flate2::Compression;
use flate2::write::GzEncoder;

use super::account::Mine;
use super::routes::{Assisted, Library, Route};
use super::support::is_json;
use super::{
    account, adding, ai, annotations, assistant, books, catalog, detail, edition, helpers, home, prepare, reading,
};

const SMALLEST: u64 = 1_400;
const INLINE: usize = 64 * 1024;
const LEVEL: u32 = 4;

pub(super) const fn readable(route: &Route) -> bool {
    match route {
        Route::Library(library) => shown(library),
        Route::Assisted(Assisted::Assistant(route)) => matches!(
            route,
            assistant::Route::Xray { .. } | assistant::Route::ChapterPeople { .. }
        ),
        Route::Assisted(Assisted::Ai(route)) => {
            matches!(route, ai::Route::Threads { .. } | ai::Route::Thread { .. })
        }
        Route::Assisted(Assisted::Helpers(route)) => {
            matches!(
                route,
                helpers::Route::List | helpers::Route::One(_) | helpers::Route::History(_)
            )
        }
        Route::Assisted(
            Assisted::Ask(_)
            | Assisted::AiAccounts(_)
            | Assisted::Voice(_)
            | Assisted::AiSettings(_)
            | Assisted::StudyOps(_)
            | Assisted::CatchUp(_)
            | Assisted::TestMe(_)
            | Assisted::ChapterQuestion(_),
        )
        | Route::Setup(_)
        | Route::Devices(_)
        | Route::Keys(_)
        | Route::AgentAccess(_)
        | Route::SignIn(_)
        | Route::SignedIn(_)
        | Route::AdminAccess(_)
        | Route::NewPassword
        | Route::Linked(_) => false,
    }
}

const fn shown(route: &Library) -> bool {
    match route {
        Library::Home(route) => matches!(route, home::Route::Reader | home::Route::Display),
        Library::Catalog(route) => matches!(
            route,
            catalog::Route::Books { .. }
                | catalog::Route::Series { .. }
                | catalog::Route::SeriesDetail { .. }
                | catalog::Route::Authors { .. }
                | catalog::Route::Genres { .. }
                | catalog::Route::AuthorDetail { .. }
                | catalog::Route::Shelves { .. }
                | catalog::Route::Lists { .. }
                | catalog::Route::List { .. }
                | catalog::Route::Inbox { .. }
        ),
        Library::BookPage(route) => matches!(
            route,
            detail::Route::Shelf { .. } | detail::Route::Detail { .. } | detail::Route::NextIssue { .. }
        ),
        Library::Book(route) => matches!(route, books::Route::Notes { .. } | books::Route::Bookmarks { .. }),
        Library::Annotation(route) => matches!(
            route,
            annotations::Route::Notebook { .. } | annotations::Route::Highlights { .. }
        ),
        Library::Account(route) => matches!(route, account::Route::Mine(Mine::Stats { .. } | Mine::UpNext { .. })),
        Library::Reading(route) => matches!(
            route,
            reading::Route::Files(
                prepare::routes::Route::Markup { .. }
                    | prepare::routes::Route::Layout { .. }
                    | prepare::routes::Route::Words { .. }
            ) | reading::Route::Stored(
                edition::Route::Manifest(_)
                    | edition::Route::Block { .. }
                    | edition::Route::Publication(_)
                    | edition::Route::Section(_)
            )
        ),
        Library::Adding(route) => matches!(route, adding::Route::List),
        Library::Readers(_)
        | Library::SharedBooks(_)
        | Library::Cover(_)
        | Library::Owner(_)
        | Library::Setup(_)
        | Library::Jobs(_)
        | Library::Study(_)
        | Library::Metadata(_)
        | Library::ReadingApps(_)
        | Library::Opds(_) => false,
    }
}

fn worth_it(reply: &Response) -> bool {
    let headers = reply.headers();
    let left_alone = [
        header::SET_COOKIE,
        header::ETAG,
        header::CONTENT_ENCODING,
        header::CONTENT_RANGE,
    ];
    reply.status() == StatusCode::OK
        && is_json(headers)
        && !left_alone.iter().any(|name| headers.contains_key(name))
        && reply.body().size_hint().exact().is_some_and(|size| size >= SMALLEST)
}

fn gzip(plain: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut packed = GzEncoder::new(Vec::with_capacity(plain.len() / 3), Compression::new(LEVEL));
    packed.write_all(plain)?;
    packed.finish()
}

pub(super) async fn reply(mut reply: Response, accepts_gzip: Option<bool>) -> Response {
    let Some(accepts_gzip) = accepts_gzip.filter(|_| worth_it(&reply)) else {
        return reply;
    };
    reply
        .headers_mut()
        .append(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    if !accepts_gzip {
        return reply;
    }
    let (mut parts, body) = reply.into_parts();
    let Ok(plain) = to_bytes(body, usize::MAX).await else {
        return super::support::internal("The reply could not be read");
    };
    let packed = if plain.len() <= INLINE {
        gzip(&plain).ok()
    } else {
        let whole = plain.clone();
        tokio::task::spawn_blocking(move || gzip(&whole))
            .await
            .ok()
            .and_then(Result::ok)
    };
    let Some(packed) = packed else {
        return Response::from_parts(parts, Body::from(plain));
    };
    parts
        .headers
        .insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    Response::from_parts(parts, Body::from(packed))
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use axum::response::IntoResponse as _;

    use super::*;

    fn json(size: usize) -> Response {
        let mut reply = Body::from(format!("\"{}\"", "lantern ".repeat(size / 8))).into_response();
        reply
            .headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
        reply
    }

    fn marked(name: header::HeaderName, value: &'static str) -> Response {
        let mut reply = json(9_000);
        reply.headers_mut().insert(name, HeaderValue::from_static(value));
        reply
    }

    async fn sent(reply: Response) -> (Option<HeaderValue>, Option<HeaderValue>, Vec<u8>) {
        let (parts, body) = reply.into_parts();
        let body = to_bytes(body, usize::MAX).await.unwrap().to_vec();
        let named = |name| parts.headers.get(name).cloned();
        (named(header::CONTENT_ENCODING), named(header::VARY), body)
    }

    #[tokio::test]
    async fn a_long_reply_shrinks_and_reads_back_the_same() {
        for size in [9_000, 200_000] {
            let (_, _, plain) = sent(json(size)).await;
            let (encoding, vary, packed) = sent(reply(json(size), Some(true)).await).await;
            assert_eq!(
                (encoding.unwrap(), vary.unwrap()),
                ("gzip".parse().unwrap(), "Accept-Encoding".parse().unwrap())
            );
            assert!(packed.len() * 3 < plain.len());
            let mut read = Vec::new();
            flate2::read::GzDecoder::new(packed.as_slice())
                .read_to_end(&mut read)
                .unwrap();
            assert_eq!(read, plain);
        }
    }

    #[tokio::test]
    async fn a_client_without_gzip_gets_the_plain_reply_and_the_same_vary() {
        let (_, _, plain) = sent(json(9_000)).await;
        let (encoding, vary, body) = sent(reply(json(9_000), Some(false)).await).await;
        assert_eq!(
            (encoding, vary.unwrap()),
            (None, HeaderValue::from_static("Accept-Encoding"))
        );
        assert_eq!(body, plain);
    }

    #[test]
    fn no_reply_with_a_secret_or_the_words_asked_for_shrinks() {
        use super::super::routes::{Devices, Keys, Linked, Setup, SignIn};
        use super::super::{local, push};
        let display = false;
        for plain in [
            Route::Setup(Setup::Claim),
            Route::Setup(Setup::Retired),
            Route::Setup(Setup::LibrarySignIn),
            Route::Devices(Devices::PairingCreate),
            Route::Devices(Devices::PairingExchange("a".into())),
            Route::Keys(Keys::ReaderCreate),
            Route::Keys(Keys::AdminCreate),
            Route::SignIn(SignIn::OidcCallback),
            Route::SignIn(SignIn::Local(local::Route::Invite)),
            Route::Linked(Linked::Push(push::Route::Config)),
            Route::Library(Library::Catalog(catalog::Route::Search { display })),
            Route::Library(Library::Annotation(annotations::Route::ExportLink)),
            Route::Library(Library::Account(account::Route::ExportLink)),
            Route::Library(Library::Reading(reading::Route::Files(
                prepare::routes::Route::ContentLink("a".into()),
            ))),
        ] {
            assert!(!readable(&plain), "{plain:?}");
        }
        assert!(readable(&Route::Library(Library::Home(home::Route::Reader))));
        assert!(readable(&Route::Library(Library::Catalog(catalog::Route::Books {
            display
        }))));
    }

    #[tokio::test]
    async fn replies_that_must_stay_as_they_are_do() {
        let mut refused = json(9_000);
        *refused.status_mut() = StatusCode::NOT_FOUND;
        let mut part = json(9_000);
        *part.status_mut() = StatusCode::PARTIAL_CONTENT;
        let mut stream = json(9_000);
        *stream.body_mut() =
            Body::from_stream(futures_util::stream::iter([Ok::<_, std::io::Error>("x".repeat(9_000))]));
        for (what, kept) in [
            ("short", json(800)),
            ("a refusal", refused),
            ("a part", part),
            ("a stream", stream),
            ("a cover", marked(header::CONTENT_TYPE, "image/jpeg")),
            ("events", marked(header::CONTENT_TYPE, "text/event-stream")),
            ("a tagged reply", marked(header::ETAG, "\"7\"")),
            ("a sign-in", marked(header::SET_COOKIE, "wordperch-reader=x")),
            ("packed already", marked(header::CONTENT_ENCODING, "br")),
        ] {
            let before = kept.headers().clone();
            let after = reply(kept, Some(true)).await;
            assert_eq!(after.headers(), &before, "{what}");
        }
    }
}
