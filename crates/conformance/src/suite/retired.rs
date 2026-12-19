use anyhow::{Context as _, ensure};
use reqwest::Method;
use rusqlite::{Connection, OpenFlags};

use super::annotations::pair_tv;
use super::{Context, Scenario};
use crate::client::As;
use crate::json::Lookup as _;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "the retired operations get the framework's reply",
            run: retired,
        },
        Scenario {
            name: "a presentation stored before M10 is never shown",
            run: stored_presentation,
        },
    ]
}

fn tv(cx: &Context<'_>) -> anyhow::Result<(String, String, String)> {
    let other = cx
        .state
        .get("other")
        .context("the admission scenario admitted no second reader")?;
    if cx.state.get("retired-tv").is_none() {
        pair_tv(cx, As::Cookie(&other), "retired-tv", "retired-tv-id")?;
    }
    Ok((
        other,
        cx.state.get("retired-tv").context("no TV paired")?,
        cx.state.get("retired-tv-id").context("no TV paired")?,
    ))
}

fn retired(cx: &Context<'_>) -> anyhow::Result<()> {
    let (other, tv, device) = tv(cx)?;
    let (edition, _) = cx.chapter()?;
    let book = cx.book;
    let mut requests = vec![
        (Method::GET, "/api/v2/reader/local-provider".to_owned(), 404),
        (Method::POST, format!("/api/v2/editions/{edition}/study-prompt"), 404),
        (Method::POST, format!("/api/v2/editions/{edition}/study-jobs"), 404),
        (Method::POST, format!("/api/v2/displays/{device}/presentation"), 404),
        (Method::DELETE, format!("/api/v2/displays/{device}/presentation"), 404),
        (
            Method::POST,
            format!("/api/v2/displays/{device}/presentation/save-draft"),
            404,
        ),
        (
            Method::POST,
            format!("/api/v2/displays/{device}/presentation/undo"),
            404,
        ),
    ];
    for action in ["prepare", "commit", "receipt", "undo", "cancel"] {
        requests.push((
            Method::POST,
            format!("/api/v2/books/{book}/intelligence/bookmark/{action}"),
            404,
        ));
    }
    let owner = cx.owner_cookie();
    for who in [
        cx.reader(),
        As::Cookie(&other),
        As::Cookie(&owner),
        As::Cookie(&tv),
        As::Nobody,
    ] {
        for (method, target, status) in &requests {
            let reply = cx.client.unlisted(method.clone(), who, target, &[])?;
            ensure!(
                reply.status == *status,
                "{method} {target}: expected HTTP {status}, got {}",
                reply.status
            );
        }
    }
    Ok(())
}

fn stored_presentation(cx: &Context<'_>) -> anyhow::Result<()> {
    let (other, tv, device) = tv(cx)?;
    let db = Connection::open_with_flags(&cx.server.database, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    let stored = db.execute(
        "INSERT INTO display_presentation(display_id, principal_id, component_kind, title, quote, updated_at) \
         SELECT id, principal_id, 'note', 'Kept from before M10', 'A note', 1 FROM display_device WHERE id=?1",
        [&device],
    )?;
    ensure!(stored == 1, "no TV {device} to present on");
    cx.client
        .wait_for(As::Cookie(&tv), "/api/v2/display/home", 5, |home| {
            home.status == 200 && home.json().is_ok_and(|home| home.at("presentation").is_null())
        })
        .context("TV Home showed the stored presentation, or didn't answer")?;
    cx.client
        .delete(As::Cookie(&other), &format!("/api/v2/devices/{device}"))?
        .expect(204)?;
    let left: i64 = db.query_row("SELECT count(*) FROM display_presentation", [], |row| row.get(0))?;
    ensure!(left == 0, "{left} presentations outlived their TV");
    Ok(())
}
