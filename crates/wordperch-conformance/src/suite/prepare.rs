//! Preparing a book and reading its file (M6, #266): Kavita's refusals and limits, a PDF read in its own layout
//! (prepared first by a TV's open, which stays in Kotlin and goes through the front door's `/internal/prepare`), its
//! pages, words and drawing job, the original by one-time link and by session with ranges, KEPUB and FB2 read
//! through the EPUB made from them, comics of every archive read page by page, reusing a prepared EPUB, and the copy
//! kept for reading while the library is down.
//!
//! The stand-in's `POST /stand-in/download` chooses what downloading the book gives; each scenario puts the EPUB
//! back however it ends. They run late, as they leave the book with more editions than the other scenarios expect.
//! A server reuses the file it verified for an hour and checks it behind the reader's back, so after each switch
//! [`settle`] opens the book, unrecorded, until the server has noticed the new file. Where the front door reads a
//! PDF as `wp-pdf-text-2` and Kotlin as `wp-pdf-text-1`, the comparison masks only what that changes
//! (`compare::pdf_text`), in the scenarios named [`PDF`]. A comic's drawn pages differ only in their JPEG bytes
//! (`compare::comic_page`), in the scenarios named [`COMIC`].

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::pair_tv;
use super::{Context, Scenario, coded, refused, text};
use crate::client::{As, NO_ORIGIN, Reply};

/// The name every PDF scenario starts with: the comparison's PDF masks apply to these only.
pub const PDF: &str = "a PDF";
/// The name every comic scenario starts with: the comparison's comic mask applies to these only.
pub const COMIC: &str = "a comic";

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
        // After the PDF: a PDF is never kept as the verified copy, so these opens reach Kavita.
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

/// The stand-in's download switch, put back to the EPUB when dropped.
struct Download<'a>(&'a str);

impl<'a> Download<'a> {
    fn set(kavita: &'a str, mode: &str) -> anyhow::Result<Self> {
        switch(kavita, mode)?;
        Ok(Self(kavita))
    }
}

impl Drop for Download<'_> {
    fn drop(&mut self) {
        let _ = switch(self.0, "epub");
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

/// Opens the book without recording until it is prepared as `version` (a text version, the file's digest, or `pdf`
/// for either PDF version): the server's verified copy of the previous file is dropped by its check behind the
/// reader's back.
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
                .and_then(|b| b[name].as_str())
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
        std::thread::sleep(std::time::Duration::from_millis(500));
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

/// Whether this server's own routes answer: the front door with its routes on.
fn front_door(cx: &Context<'_>) -> bool {
    cx.server.kind == "rust" && std::env::var("WORDPERCH_RUST_ROUTES").map_or(true, |v| v != "off")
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
    // A PDF is read again on every open that fetches it: behind the front door the TV's edition is the front door's
    // `-2`, as the reader's is.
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
    let expected = if front_door(cx) {
        "wp-pdf-text-2"
    } else {
        "wp-pdf-text-1"
    };
    ensure!(
        version == expected,
        "{} prepared {version}, not {expected}",
        cx.server.name
    );
    pdf_pages(cx, &edition, &tv)?;
    cx.client
        .wait_for(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/jobs", 60, |reply| {
            reply.body.as_ref().is_some_and(|b| {
                b["jobs"]
                    .as_array()
                    .is_some_and(|jobs| jobs.iter().any(|j| j["kind"] == "pdf_pages" && j["state"] == "done"))
            })
        })
        .context("the pages were not drawn ahead")?;
    let id = cx.state.get("prepare-tv-id").context("no TV")?;
    cx.client
        .delete(cx.reader(), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    Ok(())
}

/// The layout, a page drawn once and tagged, its words, a section's markup, and refusals, for the reader and the TV.
fn pdf_pages(cx: &Context<'_>, edition: &str, tv: &str) -> anyhow::Result<()> {
    let pages = format!("/api/v2/editions/{edition}/pages");
    let layout = cx.client.get(cx.reader(), &pages)?.expect(200)?;
    let href = layout.json()?["pages"][0]["href"]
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

/// The original by a one-time link, then by the reader's session in ranges.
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

/// Each converted format prepares its own edition, read through the EPUB made from it, and downloads as it came;
/// a Kindle book is refused.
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
        let href = manifest.json()?["blocks"][0]["href"]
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

/// Each repository comic: prepared as `wp-comic-1` in its own layout, its pages drawn and tagged, no words or
/// marks, no pictures as an EPUB's, and the original downloaded as the archive it is.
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
        // The issue after it, by its ComicInfo when its library keeps it alone; a TV opens it in its layout.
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
    // Every comic's pages are drawn ahead by the same job kind as a PDF's, at both widths read.
    cx.client
        .wait_for(As::Cookie(&cx.owner_cookie()), "/api/v2/admin/jobs", 120, |reply| {
            reply.body.as_ref().is_some_and(|b| {
                b["jobs"].as_array().is_some_and(|jobs| {
                    let pages = jobs.iter().filter(|j| j["kind"] == "pdf_pages" && !super::seeded(j));
                    pages.clone().count() >= 8 && pages.into_iter().all(|j| j["state"] == "done")
                })
            })
        })
        .context("the comics' pages were not drawn ahead")
}

/// A comic's layout, a page drawn with its tag and a 304, the words and marks it has none of, and the refusals.
fn comic_pages(cx: &Context<'_>, edition: &str, count: usize) -> anyhow::Result<()> {
    let pages = format!("/api/v2/editions/{edition}/pages");
    let layout = cx.client.get(cx.reader(), &pages)?.expect(200)?;
    let listed = layout.json()?["pages"].as_array().map_or(0, Vec::len);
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
    let href = manifest.json()?["blocks"][0]["href"]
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
    let _ = reqwest::blocking::Client::new()
        .post(format!("{}/stand-in/down", cx.descriptor.kavita.trim_end_matches('/')))
        .body("false")
        .send();
    let kept: Value = kept?.expect(200)?.json()?.clone();
    ensure!(!text(&kept, "editionId")?.is_empty(), "no copy: {kept}");
    let again = text(prepare(cx)?.expect(200)?.json()?, "editionId")?;
    ensure!(again == first, "the library's book changed");
    Ok(())
}
