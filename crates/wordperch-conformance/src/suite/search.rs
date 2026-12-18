//! The catalogue search (#270, M10 slice 5b), as a reader and as their paired TV: books, series and writers that
//! match, the nearest spelling when nothing does, and the people met so far in the books they have started.
//!
//! The Archive's reader searches the synthetic catalogue, accents, writers' names in any order and words that match
//! nothing; their started books are Kavita's progress only, so each search with a word of three letters reads them
//! through the library. The first reader has read The Lantern's chapter, where Mara and Jory are named. Each refusal
//! is asked in the order the server checks: a reader's too long query before their cookie, a TV's cookie first.

use anyhow::{Context as _, ensure};
use reqwest::Method;

use super::annotations::{pair_tv, signed_out};
use super::{Context, Scenario, refused};
use crate::client::As;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "the catalogue is searched for books, series, writers and spellings",
            run: catalogue,
        },
        Scenario {
            name: "a search finds the people met so far, and refuses what it can't take",
            run: people_and_refusals,
        },
    ]
}

/// Searches of the Archive's synthetic catalogue: titles, accents, series, writers, nothing and near misses.
const ARCHIVE: &[&str] = &[
    "query=",
    "query=%20%20",
    "q=harbour",
    "query=harbour",
    "query=Harbour+Lights",
    "query=%C3%A1rbol",
    "query=arbol",
    "query=elodie",
    "query=march%20%C3%89lo",
    "query=chen",
    "query=Silva%20Marta",
    "query=harbor",
    "query=Dnue",
    "query=lantren",
    "query=zzzzzz",
    "query=ab",
    "query=%26%26%26",
    "query=Fennel%20%26%20Fog",
    "query=ana%20ruiz%20harbour",
    "query=harbour&query=zebra",
    "query=%FF",
];

/// The TVs paired for the search scenarios: the Archive reader's and the first reader's.
fn tvs(cx: &Context<'_>) -> anyhow::Result<(String, String)> {
    Ok((
        cx.state
            .get("search-tv")
            .context("no TV paired for the Archive reader")?,
        cx.state
            .get("search-reader-tv")
            .context("no TV paired for the first reader")?,
    ))
}

fn catalogue(cx: &Context<'_>) -> anyhow::Result<()> {
    let other = cx
        .state
        .get("other")
        .context("the admission scenario admitted no second reader")?;
    pair_tv(cx, As::Cookie(&other), "search-tv", "search-tv-id")?;
    pair_tv(cx, cx.reader(), "search-reader-tv", "search-reader-tv-id")?;
    let (tv, _) = tvs(cx)?;
    for (cookie, base) in [(other.as_str(), "/api/v2"), (tv.as_str(), "/api/v2/display")] {
        let who = As::Cookie(cookie);
        for query in ARCHIVE {
            cx.client.get(who, &format!("{base}/search?{query}"))?;
        }
        let found = cx
            .client
            .get(who, &format!("{base}/search?query=harbour"))?
            .expect(200)?;
        let body = found.json()?;
        ensure!(
            body["books"].as_array().is_some_and(|b| b.len() > 2) && body["top"]["id"] == body["books"][0]["id"],
            "harbour: {body}"
        );
        let writers = cx
            .client
            .get(who, &format!("{base}/search?query=elodie"))?
            .expect(200)?;
        ensure!(
            writers.json()?["authors"][0]["name"] == "Élodie Marchand",
            "elodie: {}",
            writers.json()?
        );
        let near = cx
            .client
            .get(who, &format!("{base}/search?query=harbor"))?
            .expect(200)?;
        ensure!(near.json()?["suggestion"] == "Harbour", "harbor: {}", near.json()?);
    }
    Ok(())
}

fn people_and_refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let (archive_tv, tv) = tvs(cx)?;
    for (who, base) in [(cx.reader(), "/api/v2"), (As::Cookie(&tv), "/api/v2/display")] {
        for query in ["Mara", "mar", "MARA", "jor", "ma", "lantern", "query=Mara&query=zzz"] {
            let target = if query.contains('=') {
                format!("{base}/search?{query}")
            } else {
                format!("{base}/search?query={query}")
            };
            cx.client.get(who, &target)?.expect(200)?;
        }
        let met = cx.client.get(who, &format!("{base}/search?query=mara"))?.expect(200)?;
        ensure!(
            met.json()?["people"]
                .as_array()
                .is_some_and(|p| p.iter().any(|p| p["name"] == "Mara")),
            "the people met: {}",
            met.json()?
        );
        // Exactly 100 UTF-16 units, also with spaces trimmed and with letters of two bytes, is a search.
        for query in [
            "a".repeat(100),
            format!("%20{}%20", "a".repeat(100)),
            "%C3%A9".repeat(100),
        ] {
            cx.client
                .get(who, &format!("{base}/search?query={query}"))?
                .expect(200)?;
        }
    }
    for path in ["/api/v2/search", "/api/v2/display/search"] {
        signed_out(cx, &Method::GET, path, None)?;
    }
    let long = format!("query={}", "a".repeat(101));
    // An emoji is two UTF-16 units: 51 of them are too many.
    let wide = format!("query={}", "%F0%9F%98%80".repeat(51));
    for query in [&long, &wide] {
        for who in [cx.reader(), As::Nobody, As::Cookie(&tv)] {
            refused(
                &cx.client.get(who, &format!("/api/v2/search?{query}"))?,
                422,
                "invalid_catalog_query",
            )?;
        }
        refused(
            &cx.client
                .get(As::Cookie(&archive_tv), &format!("/api/v2/display/search?{query}"))?,
            422,
            "invalid_catalog_cursor",
        )?;
        for who in [As::Nobody, cx.reader()] {
            refused(
                &cx.client.get(who, &format!("/api/v2/display/search?{query}"))?,
                401,
                "sign_in_required",
            )?;
        }
    }
    // A TV's cookie is no reader's, and a reader's no TV's.
    refused(
        &cx.client.get(As::Cookie(&tv), "/api/v2/search?query=mara")?,
        401,
        "sign_in_required",
    )?;
    refused(
        &cx.client.get(cx.reader(), "/api/v2/display/search?query=mara")?,
        401,
        "sign_in_required",
    )?;
    let other = cx.state.get("other").context("no second reader")?;
    for (who, key) in [
        (As::Cookie(&other), "search-tv-id"),
        (cx.reader(), "search-reader-tv-id"),
    ] {
        let id = cx.state.get(key).context("no TV paired")?;
        cx.client.delete(who, &format!("/api/v2/devices/{id}"))?.expect(204)?;
    }
    Ok(())
}
