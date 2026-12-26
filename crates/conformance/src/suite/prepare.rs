use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::pair_tv;
use super::{Context, Scenario, coded, refused, text};
use crate::client::{As, NO_ORIGIN, Reply};
use crate::json::Lookup as _;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a PDF opens on a TV and in its own layout",
            run: pdf,
        },
        Scenario {
            name: "a PDF's original by link and by session",
            run: pdf_original,
        },
        Scenario {
            name: "preparing refuses what Kavita won't give",
            run: refusals,
        },
        Scenario {
            name: "a KEPUB or FB2 reads through the EPUB made from it",
            run: ebooks,
        },
        Scenario {
            name: "a comic of each archive reads page by page",
            run: comics,
        },
        Scenario {
            name: "a prepared EPUB is reused, its chapters and original read",
            run: epub,
        },
        Scenario {
            name: "a book opens from the copy kept while its library is down",
            run: offline,
        },
    ]
}

struct Download<'a>(&'a str);

impl<'a> Download<'a> {
    fn set(kavita: &'a str, mode: &str) -> anyhow::Result<Self> {
        switch(kavita, mode)?;
        Ok(Self(kavita))
    }
}

impl Drop for Download<'_> {
    fn drop(&mut self) {
        drop(switch(self.0, "epub"));
    }
}

fn switch(kavita: &str, mode: &str) -> anyhow::Result<()> {
    let reply = reqwest::blocking::Client::new()
        .post(format!("{}/stand-in/download", kavita.trim_end_matches('/')))
        .body(mode.to_owned())
        .send()?;
    ensure!(
        reply.status().as_u16() == 204,
        "the stand-in didn't switch to {mode}: {}",
        reply.status()
    );
    Ok(())
}

fn settle(cx: &Context<'_>, version: &str) -> anyhow::Result<()> {
    let quiet = cx.client.unrecorded()?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let reply = quiet.send(
            Method::POST,
            cx.reader(),
            &format!("/api/v2/books/{}/prepare", cx.book),
            None,
            &[],
        )?;
        let field = |name: &str| {
            reply
                .body
                .as_ref()
                .and_then(|b| b.at(name).as_str())
                .unwrap_or_default()
                .to_owned()
        };
        let (got, digest) = (field("textVersion"), field("sourceSha256"));
        if got == version || digest == version || (version == "pdf" && got.starts_with("wp-pdf-text-")) {
            return Ok(());
        }
        ensure!(
            std::time::Instant::now() < deadline,
            "the book never read as {version}: {got}"
        );
        crate::clock::pause(std::time::Duration::from_millis(500));
    }
}

fn prepare(cx: &Context<'_>) -> anyhow::Result<Reply> {
    cx.client.send(
        Method::POST,
        cx.reader(),
        &format!("/api/v2/books/{}/prepare", cx.book),
        None,
        &[],
    )
}

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = format!("/api/v2/books/{}/prepare", cx.book);
    refused(
        &cx.client.send(Method::POST, As::Nobody, &path, None, &[])?,
        401,
        "sign_in_required",
    )?;
    refused(
        &cx.client.send(Method::POST, cx.reader(), &path, None, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(
        &cx.client
            .send(Method::POST, cx.reader(), "/api/v2/books/0/prepare", None, &[])?,
        404,
        "book_not_found",
    )?;
    for (mode, status, code) in [
        ("missing", 404, "book_not_found"),
        ("denied", 403, "download_denied"),
        ("empty", 422, "incomplete_epub"),
        ("oversized", 422, "epub_size_limit"),
        ("damaged-comic", 422, "invalid_comic"),
    ] {
        let _download = Download::set(&cx.descriptor.kavita, mode)?;
        let reply = prepare(cx)?;
        let got = coded(&reply, reply.status)?;
        ensure!(
            (reply.status, got.as_str()) == (status, code),
            "{mode}: expected {status} {code}, got {} {got}",
            reply.status
        );
    }
    Ok(())
}

fn pdf(cx: &Context<'_>) -> anyhow::Result<()> {
    pair_tv(cx, cx.reader(), "prepare-tv", "prepare-tv-id")?;
    let tv = cx.state.get("prepare-tv").context("no TV")?;
    let _download = Download::set(&cx.descriptor.kavita, "pdf")?;
    settle(cx, "pdf")?;
    let opened = cx
        .client
        .post(
            As::Cookie(&tv),
            &format!("/api/v2/display/books/{}/open", cx.book),
            &json!({}),
        )?
        .expect(200)?;
    let edition = text(opened.json()?, "editionId")?;
    let copy = prepare(cx)?.expect(200)?;
    let copy = copy.json()?;
    ensure!(
        text(copy, "editionId")? == edition,
        "the TV and the reader opened different editions"
    );
    ensure!(text(copy, "layout")? == "pdf", "a text PDF reads in its layout: {copy}");
    let version = text(copy, "textVersion")?;
    ensure!(
        version == "wp-pdf-text-2",
        "{} prepared {version}, not wp-pdf-text-2",
        cx.server.name
    );
    pdf_pages(cx, &edition, &tv)?;
    cx.client
        .wait_for(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/jobs", 60, |reply| {
            reply.body.as_ref().is_some_and(|b| {
                b.at("jobs").as_array().is_some_and(|jobs| {
                    jobs.iter()
                        .any(|j| j.at("kind") == "pdf_pages" && j.at("state") == "done")
                })
            })
        })
        .context("the pages were not drawn ahead")?;
    let id = cx.state.get("prepare-tv-id").context("no TV")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    Ok(())
}

fn pdf_pages(cx: &Context<'_>, edition: &str, tv: &str) -> anyhow::Result<()> {
    let pages = format!("/api/v2/editions/{edition}/pages");
    let layout = cx.client.get(cx.reader(), &pages)?.expect(200)?;
    let href = layout
        .json()?
        .at("pages")
        .at(0)
        .at("href")
        .as_str()
        .context("no first page")?
        .to_owned();
    cx.client
        .get(As::Cookie(tv), &format!("/api/v2/display/editions/{edition}/pages"))?
        .expect(200)?;
    let page = cx
        .client
        .get(cx.reader(), &format!("{pages}/1?width=480"))?
        .expect(200)?;
    let tag = page
        .header_values("etag")
        .first()
        .map(|t| (*t).to_owned())
        .context("no ETag")?;
    cx.client
        .send(
            Method::GET,
            cx.reader(),
            &format!("{pages}/1?width=480"),
            None,
            &[("If-None-Match", &tag)],
        )?
        .expect(304)?;
    cx.client
        .get(
            As::Cookie(tv),
            &format!("/api/v2/display/editions/{edition}/pages/2?width=720"),
        )?
        .expect(200)?;
    for target in [
        format!("{pages}/1?width=481"),
        format!("{pages}/x?width=480"),
        format!("{pages}/1"),
    ] {
        refused(&cx.client.get(cx.reader(), &target)?, 422, "invalid_page_request")?;
    }
    refused(
        &cx.client.get(cx.reader(), &format!("{pages}/99?width=480"))?,
        404,
        "page_not_found",
    )?;
    refused(
        &cx.client.get(As::Nobody, &format!("{pages}/1?width=480"))?,
        401,
        "sign_in_required",
    )?;
    cx.client.get(cx.reader(), &format!("{pages}/2/words"))?.expect(200)?;
    cx.client
        .get(
            As::Cookie(tv),
            &format!("/api/v2/display/editions/{edition}/pages/2/words"),
        )?
        .expect(200)?;
    refused(
        &cx.client.get(cx.reader(), &format!("{pages}/99/words"))?,
        404,
        "page_not_found",
    )?;
    cx.client
        .get(cx.reader(), &format!("/api/v2/editions/{edition}/markup?href={href}"))?
        .expect(200)?;
    cx.client
        .get(
            As::Cookie(tv),
            &format!("/api/v2/display/editions/{edition}/markup?href={href}"),
        )?
        .expect(200)?;
    cx.client
        .get(cx.reader(), &format!("/api/v2/editions/{edition}/image?path=cover.png"))?
        .expect(404)?;
    Ok(())
}

fn pdf_original(cx: &Context<'_>) -> anyhow::Result<()> {
    let _download = Download::set(&cx.descriptor.kavita, "pdf")?;
    settle(cx, "pdf")?;
    let edition = text(prepare(cx)?.expect(200)?.json()?, "editionId")?;
    original(cx, &edition)
}

fn original(cx: &Context<'_>, edition: &str) -> anyhow::Result<()> {
    let link = format!("/api/v2/editions/{edition}/content-link");
    refused(
        &cx.client.send(Method::POST, cx.reader(), &link, None, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    let path = text(
        cx.client
            .send(Method::POST, cx.reader(), &link, None, &[])?
            .expect(200)?
            .json()?,
        "path",
    )?;
    let ticket = format!("/{path}");
    cx.client.get(As::Nobody, &ticket)?.expect(200)?;
    let again = cx.client.get(As::Nobody, &ticket)?;
    ensure!(again.status >= 400, "a link opened twice: {}", again.status);
    let content = format!("/api/v2/editions/{edition}/content");
    refused(&cx.client.get(As::Nobody, &content)?, 401, "sign_in_required")?;
    cx.client.get(cx.reader(), &content)?.expect(200)?;
    for (range, status) in [("bytes=0-99", 206), ("bytes=-10", 206), ("bytes=99999999-", 416)] {
        cx.client
            .send(Method::GET, cx.reader(), &content, None, &[("Range", range)])?
            .expect(status)?;
    }
    cx.client
        .send(
            Method::GET,
            cx.reader(),
            &content,
            None,
            &[("Range", "bytes=0-9"), ("If-Range", "\"other\"")],
        )?
        .expect(200)?;
    Ok(())
}

fn ebooks(cx: &Context<'_>) -> anyhow::Result<()> {
    for (mode, code) in [
        ("kindle", "unsupported_ebook_drm"),
        ("plain-kindle", "unsupported_kindle_book"),
    ] {
        let _download = Download::set(&cx.descriptor.kavita, mode)?;
        refused(&prepare(cx)?, 422, code)?;
    }
    for (mode, version) in [("kepub", "wp-kepub-1"), ("fb2", "wp-fb2-1"), ("fb2zip", "wp-fb2-1")] {
        let _download = Download::set(&cx.descriptor.kavita, mode)?;
        settle(cx, version)?;
        let copy = prepare(cx)?.expect(200)?;
        let edition = text(copy.json()?, "editionId")?;
        ensure!(
            text(copy.json()?, "textVersion")? == version,
            "{mode}: {}",
            copy.json()?
        );
        let manifest = cx
            .client
            .get(cx.reader(), &format!("/api/v2/editions/{edition}/manifest"))?
            .expect(200)?;
        let href = manifest
            .json()?
            .at("blocks")
            .at(0)
            .at("href")
            .as_str()
            .context("the manifest has no block")?
            .to_owned();
        cx.client
            .get(cx.reader(), &format!("/api/v2/editions/{edition}/markup?href={href}"))?
            .expect(200)?;
        cx.client
            .get(cx.reader(), &format!("/api/v2/editions/{edition}/image?path=cover.jpg"))?;
        cx.client
            .get(cx.reader(), &format!("/api/v2/editions/{edition}/content"))?
            .expect(200)?;
    }
    Ok(())
}

fn comics(cx: &Context<'_>) -> anyhow::Result<()> {
    pair_tv(cx, cx.reader(), "comic-tv", "comic-tv-id")?;
    let tv = cx.state.get("comic-tv").context("no TV")?;
    for (mode, digest, pages, media) in [
        (
            "cbz",
            "392b63e9ba836cdd232dfed998966add8a45df8f8cf17015f16ad6bfb221d528",
            10,
            "application/vnd.comicbook+zip",
        ),
        (
            "cb7",
            "7c980a15bdae6bc62634d3b1159b332f8852899108d594220e84d28b985b5eb8",
            4,
            "application/x-cb7",
        ),
        (
            "cbr",
            "1509289c67926f7cf569dcbac5c389769a0143f766713b4358bd22e202c7e743",
            5,
            "application/vnd.comicbook-rar",
        ),
    ] {
        let _download = Download::set(&cx.descriptor.kavita, mode)?;
        settle(cx, digest)?;
        let copy = prepare(cx)?.expect(200)?;
        let copy = copy.json()?;
        ensure!(
            text(copy, "textVersion")? == "wp-comic-1" && text(copy, "layout")? == "comic",
            "{mode}: {copy}"
        );
        let edition = text(copy, "editionId")?;
        comic_pages(cx, &edition, pages)?;
        cx.client
            .get(cx.reader(), &format!("/api/v2/books/{}/next-issue", cx.book))?
            .expect(200)?;
        cx.client
            .post(
                As::Cookie(&tv),
                &format!("/api/v2/display/books/{}/open", cx.book),
                &json!({}),
            )?
            .expect(200)?;
        let original = cx
            .client
            .get(cx.reader(), &format!("/api/v2/editions/{edition}/content"))?
            .expect(200)?;
        ensure!(
            original.header_values("content-type").first() == Some(&media),
            "{mode}: {:?}",
            original.header_values("content-type")
        );
    }
    cx.client
        .wait_for(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/jobs", 120, |reply| {
            reply.body.as_ref().is_some_and(|b| {
                b.at("jobs").as_array().is_some_and(|jobs| {
                    let pages = jobs.iter().filter(|j| j.at("kind") == "pdf_pages" && !super::seeded(j));
                    pages.clone().count() >= 8 && pages.into_iter().all(|j| j.at("state") == "done")
                })
            })
        })
        .context("the comics' pages were not drawn ahead")
}

fn comic_pages(cx: &Context<'_>, edition: &str, count: usize) -> anyhow::Result<()> {
    let pages = format!("/api/v2/editions/{edition}/pages");
    let layout = cx.client.get(cx.reader(), &pages)?.expect(200)?;
    let listed = layout.json()?.at("pages").as_array().map_or(0, Vec::len);
    ensure!(listed == count, "{count} pages, {listed} listed");
    let page = cx
        .client
        .get(cx.reader(), &format!("{pages}/1?width=480"))?
        .expect(200)?;
    let tag = page
        .header_values("etag")
        .first()
        .map(|t| (*t).to_owned())
        .context("no ETag")?;
    cx.client
        .send(
            Method::GET,
            cx.reader(),
            &format!("{pages}/1?width=480"),
            None,
            &[("If-None-Match", &tag)],
        )?
        .expect(304)?;
    cx.client
        .get(cx.reader(), &format!("{pages}/{count}?width=720"))?
        .expect(200)?;
    cx.client.get(cx.reader(), &format!("{pages}/1/words"))?.expect(200)?;
    refused(
        &cx.client
            .get(cx.reader(), &format!("{pages}/{}?width=480", count + 1))?,
        404,
        "page_not_found",
    )?;
    cx.client
        .get(
            cx.reader(),
            &format!("/api/v2/editions/{edition}/markup?href=comic-page-0001"),
        )?
        .expect(200)?;
    refused(
        &cx.client
            .get(cx.reader(), &format!("/api/v2/editions/{edition}/image?path=001.jpg"))?,
        404,
        "image_not_found",
    )
}

fn epub(cx: &Context<'_>) -> anyhow::Result<()> {
    settle(cx, "wp-epub-text-1")?;
    let first = prepare(cx)?.expect(200)?;
    let edition = text(first.json()?, "editionId")?;
    ensure!(
        text(first.json()?, "textVersion")? == "wp-epub-text-1",
        "not the EPUB: {}",
        first.json()?
    );
    let again = prepare(cx)?.expect(200)?;
    ensure!(
        text(again.json()?, "editionId")? == edition,
        "the prepared EPUB was not reused"
    );
    let manifest = cx
        .client
        .get(cx.reader(), &format!("/api/v2/editions/{edition}/manifest"))?
        .expect(200)?;
    let href = manifest
        .json()?
        .at("blocks")
        .at(0)
        .at("href")
        .as_str()
        .context("the manifest has no block")?
        .to_owned();
    let markup = format!("/api/v2/editions/{edition}/markup");
    cx.client
        .get(cx.reader(), &format!("{markup}?href={href}"))?
        .expect(200)?;
    cx.client
        .get(cx.reader(), &format!("{markup}?href={href}"))?
        .expect(200)?;
    let long = "a".repeat(513);
    for target in [
        markup.clone(),
        format!("{markup}?href=%20"),
        format!("{markup}?href={long}"),
    ] {
        refused(&cx.client.get(cx.reader(), &target)?, 422, "invalid_markup")?;
    }
    refused(
        &cx.client.get(As::Nobody, &format!("{markup}?href={href}"))?,
        401,
        "sign_in_required",
    )?;
    refused(
        &cx.client
            .get(cx.reader(), &format!("/api/v2/editions/{edition}/image"))?,
        422,
        "invalid_markup",
    )?;
    refused(
        &cx.client.get(
            cx.reader(),
            &format!("/api/v2/editions/{edition}/image?path=cover.jpg&width=17"),
        )?,
        422,
        "invalid_page_request",
    )?;
    refused(
        &cx.client
            .get(cx.reader(), &format!("/api/v2/editions/{edition}/pages"))?,
        422,
        "not_a_pdf",
    )?;
    original(cx, &edition)
}

fn offline(cx: &Context<'_>) -> anyhow::Result<()> {
    let first = text(prepare(cx)?.expect(200)?.json()?, "editionId")?;
    let down = reqwest::blocking::Client::new()
        .post(format!("{}/stand-in/down", cx.descriptor.kavita.trim_end_matches('/')))
        .body("true")
        .send()?;
    ensure!(down.status().as_u16() == 204, "the stand-in didn't go down");
    let kept = prepare(cx);
    drop(
        reqwest::blocking::Client::new()
            .post(format!("{}/stand-in/down", cx.descriptor.kavita.trim_end_matches('/')))
            .body("false")
            .send(),
    );
    let kept: Value = kept?.expect(200)?.json()?.clone();
    ensure!(!text(&kept, "editionId")?.is_empty(), "no copy: {kept}");
    let again = text(prepare(cx)?.expect(200)?.json()?, "editionId")?;
    ensure!(again == first, "the library's book changed");
    Ok(())
}
