use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, refused, text};
use crate::client::{As, Reply};

const MISSING: &str = "00000000-0000-4000-8000-000000000000";
const SIGN_IN: &str = "Sign in with a reading-app password from WordPerch's Settings.\n";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a reading app signs in with a password of its own",
            run: sign_in,
        },
        Scenario {
            name: "a reading app browses shelves, series, writers and search",
            run: browse,
        },
        Scenario {
            name: "a reading app fetches covers and downloads a book",
            run: downloads,
        },
    ]
}

pub(super) fn limit_scenario() -> Scenario {
    Scenario {
        name: "reading apps run out after 600 a minute",
        run: exhaustion,
    }
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0_u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub(super) fn basic(login: &str, secret: &str) -> String {
    format!("Basic {}", base64(format!("{login}:{secret}").as_bytes()))
}

pub(super) fn get(cx: &Context<'_>, authorization: Option<&str>, path: &str) -> anyhow::Result<Reply> {
    let headers: Vec<(&str, &str)> = authorization.map(|a| ("Authorization", a)).into_iter().collect();
    cx.client.send(Method::GET, As::Nobody, path, None, &headers)
}

pub(super) fn feed(reply: Reply) -> anyhow::Result<Vec<String>> {
    let reply = reply.expect(200)?;
    let lines = reply.json()?["xml"].as_array().context("the reply is no feed")?;
    Ok(lines.iter().filter_map(Value::as_str).map(str::to_owned).collect())
}

pub(super) fn links(lines: &[String], prefix: &str) -> Vec<String> {
    let needle = format!("href=\"{prefix}");
    lines
        .iter()
        .filter_map(|line| {
            let rest = &line[line.find(&needle)? + needle.len()..];
            Some(rest[..rest.find('"')?].to_owned())
        })
        .collect()
}

fn asks_for_password(reply: &Reply) -> anyhow::Result<()> {
    ensure!(reply.status == 401, "expected 401, got {}", reply.status);
    let realm = reply.header_values("www-authenticate");
    ensure!(
        realm == ["Basic realm=\"WordPerch reading apps\", charset=\"UTF-8\""],
        "{realm:?}"
    );
    ensure!(reply.raw.is_some_and(|(n, _)| n == SIGN_IN.len()), "{:?}", reply.raw);
    Ok(())
}

pub(super) fn password(cx: &Context<'_>, who: As<'_>, label: &str) -> anyhow::Result<(String, String, String)> {
    let made = cx
        .client
        .post(who, "/api/v2/me/reading-apps", &json!({ "label": label }))?
        .expect(201)?;
    let body = made.json()?;
    let login = text(&body["password"], "login")?;
    let secret = text(body, "secret")?;
    Ok((text(&body["password"], "id")?, login, secret))
}

fn archive_app(cx: &Context<'_>) -> anyhow::Result<String> {
    cx.state
        .get("opds-archive")
        .context("no reading-app password was made for the Archive reader")
}

fn sign_in(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("reading-apps", 30)?;
    let other = cx
        .state
        .get("other")
        .context("the admission scenario admitted no second reader")?;
    let (id, login, secret) = password(cx, As::Cookie(&other), "E-reader")?;
    let auth = basic(&login, &secret);
    cx.state.set("opds-archive", auth.clone());
    cx.state.set("opds-archive-id", id);
    for who in [None, Some(auth.as_str())] {
        let moved = get(cx, who, "/opds")?;
        ensure!(moved.status == 301, "expected 301, got {}", moved.status);
        ensure!(
            moved.header_values("location") == ["/opds/"],
            "{:?}",
            moved.header_values("location")
        );
    }
    let wrong = basic(&login, "aaaaa-aaaaa-aaaaa-aaaaa-aaaaa");
    let unknown = basic("wp-aaaaaaaaaa", &secret);
    let unpadded = auth.trim_end_matches('=').to_owned();
    for who in [None, Some(wrong.as_str()), Some(unknown.as_str()), Some("Basic ???")] {
        asks_for_password(&get(cx, who, "/opds/")?)?;
    }
    for who in [
        "Bearer not-a-key",
        "Bearer wpa_0000",
        "Digest username=\"x\"",
        "Basic",
        "basic",
    ] {
        asks_for_password(&get(cx, Some(who), "/opds/recent")?)?;
    }
    let first = |values: [&str; 2]| {
        let headers = values.map(|v| ("Authorization", v));
        cx.client.send(Method::GET, As::Nobody, "/opds/", None, &headers)
    };
    asks_for_password(&first(["Bearer not-a-key", auth.as_str()])?)?;
    first([auth.as_str(), "Bearer not-a-key"])?.expect(200)?;
    let loose = format!(
        "bAsIc {}",
        base64(format!(" {} : {} ", login.to_uppercase(), secret.to_uppercase()).as_bytes())
    );
    for who in [auth.as_str(), loose.as_str(), unpadded.as_str()] {
        let root = feed(get(cx, Some(who), "/opds/")?)?;
        ensure!(links(&root, "/opds/").len() >= 7, "{root:?}");
    }
    get(cx, Some(&auth), "/opds/search.xml")?.expect(200)?;
    let listed = cx
        .client
        .get(As::Cookie(&other), "/api/v2/me/reading-apps")?
        .expect(200)?;
    ensure!(
        listed.json()?["passwords"][0]["lastUsedAt"].is_number(),
        "{}",
        listed.json()?
    );
    Ok(())
}

fn browse(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("reading-apps", 30)?;
    let auth = archive_app(cx)?;
    let app = Some(auth.as_str());
    let mut path = "/opds/recent".to_owned();
    let mut pages = 0;
    loop {
        let page = feed(get(cx, app, &path)?)?;
        pages += 1;
        let next = page
            .iter()
            .find(|l| l.contains("rel=\"next\""))
            .and_then(|l| links(std::slice::from_ref(l), "/opds/recent?cursor=").pop());
        match next {
            Some(cursor) if pages < 5 => path = format!("/opds/recent?cursor={cursor}"),
            _ => break,
        }
    }
    ensure!(pages >= 2, "the Archive's newest books fit one page");
    refused(
        &get(cx, app, "/opds/recent?cursor=nonsense")?,
        422,
        "invalid_catalog_cursor",
    )?;
    feed(get(cx, app, &format!("/opds/recent?cursor={}", "a".repeat(201)))?)?;
    feed(get(cx, app, "/opds/reading")?)?;
    let series = links(&feed(get(cx, app, "/opds/series")?)?, "/opds/series/");
    let first = series.first().context("the Archive lists no series")?;
    feed(get(cx, app, &format!("/opds/series/{first}"))?)?;
    refused(&get(cx, app, "/opds/series/999999")?, 404, "series_not_found")?;
    refused(&get(cx, app, "/opds/series/%01")?, 404, "series_not_found")?;
    let writers = links(&feed(get(cx, app, "/opds/authors")?)?, "/opds/authors/");
    let writer = writers.first().context("the Archive lists no writers")?;
    feed(get(cx, app, &format!("/opds/authors/{writer}"))?)?;
    refused(&get(cx, app, "/opds/authors/999999")?, 404, "author_not_found")?;
    for q in [
        "harbour",
        "%C3%96lberg",
        "Fennel%20%26%20Fog",
        "",
        "%20%20",
        "nothing+like+it",
    ] {
        feed(get(cx, app, &format!("/opds/search?q={q}"))?)?;
    }
    feed(get(cx, app, "/opds/search")?)?;
    refused(
        &get(cx, app, &format!("/opds/search?q={}", "x".repeat(101)))?,
        422,
        "invalid_catalog_query",
    )?;
    Ok(())
}

fn downloads(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.pace("reading-apps", 20)?;
    let auth = archive_app(cx)?;
    let app = Some(auth.as_str());
    let found = feed(get(cx, app, "/opds/search?q=copper")?)?;
    let copper = links(&found, "/opds/books/");
    let cover = copper
        .iter()
        .find(|l| l.ends_with("/cover"))
        .context("no cover link for Copper Hill")?;
    let image = get(cx, app, &format!("/opds/books/{cover}"))?.expect(200)?;
    ensure!(image.raw.is_some(), "the cover has no bytes");
    let lacking = links(&feed(get(cx, app, "/opds/search?q=lanterns")?)?, "/opds/books/");
    let lacking = lacking
        .iter()
        .find(|l| l.ends_with("/cover"))
        .context("no cover link for Paper Lanterns")?;
    get(cx, app, &format!("/opds/books/{lacking}"))?;
    refused(
        &get(cx, app, &format!("/opds/books/{MISSING}/cover"))?,
        404,
        "book_not_found",
    )?;
    let (_, login, secret) = password(cx, As::Cookie(cx.reader), "Reading tablet")?;
    let tablet = basic(&login, &secret);
    let file = get(cx, Some(&tablet), &format!("/opds/books/{}/file", cx.book))?.expect(200)?;
    ensure!(
        file.header_values("content-type") == ["application/epub+zip"],
        "{:?}",
        file.headers
    );
    ensure!(file.raw.is_some(), "the download has no bytes");
    refused(
        &get(cx, Some(&tablet), &format!("/opds/books/{MISSING}/file"))?,
        404,
        "book_not_found",
    )?;
    let listed = cx
        .client
        .unrecorded()?
        .get(As::Cookie(cx.reader), "/api/v2/me/reading-apps")?
        .expect(200)?;
    let mine = &listed.json()?["passwords"][0];
    ensure!(
        mine["downloads"] == 1 && mine["recent"][0]["bookId"] == cx.book,
        "{mine}"
    );
    let other = cx.state.get("other").context("no second reader")?;
    let id = cx.state.get("opds-archive-id").context("no Archive password")?;
    cx.client
        .delete(As::Cookie(&other), &format!("/api/v2/me/reading-apps/{id}"))?
        .expect(204)?;
    asks_for_password(&get(cx, app, "/opds/")?)?;
    Ok(())
}

fn exhaustion(cx: &Context<'_>) -> anyhow::Result<()> {
    let left = cx.pace("reading-apps", 1)?;
    let quiet = cx.client.unrecorded()?;
    for _ in 1..left {
        let moved = quiet.get(As::Nobody, "/opds")?;
        ensure!(moved.status == 301, "expected 301, got {}", moved.status);
    }
    get(cx, None, "/opds")?;
    let window = cx.client.window("reading-apps");
    ensure!(
        window.is_some_and(|w| w.remaining == 0 && w.limit == 600),
        "the window should be used up: {window:?}"
    );
    refused(&get(cx, None, "/opds")?, 429, "request_rate_limited")?;
    refused(
        &get(cx, Some(&archive_app(cx)?), "/opds/")?,
        429,
        "request_rate_limited",
    )?;
    Ok(())
}
