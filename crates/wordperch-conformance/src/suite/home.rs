//! Home (#99, M10 S5a): a reader's and a TV's Home over the synthetic catalogue, at the reader's own day and reading
//! speed, and the owner's Home controls: themes turned off and on, a pinned row, a frozen edition and the owner's
//! own dates, each read back by the reader. Each scenario leaves the controls as it found them.

use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::annotations::pair_tv;
use super::settings::body_refusals;
use super::thrown::thrown;
use super::{Context, Scenario, coded, refused, text};
use crate::client::{As, Payload};

/// The Home scenarios, whose daily picks are compared without their order (`compare::daily_picks`).
pub const DAILY: &str = "Home";

const ADMIN: &str = "/api/v2/admin/home";
const DATES: &str = "/api/v2/admin/home/dates";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "Home for a reader and their TV",
            run: homes,
        },
        Scenario {
            name: "Home: the owner's controls",
            run: controls,
        },
        Scenario {
            name: "Home: the owner's dates",
            run: dates,
        },
    ]
}

/// The reader who browses the synthetic catalogue (`catalog::browser`).
fn browser(cx: &Context<'_>) -> anyhow::Result<String> {
    cx.state
        .get("other")
        .context("the admission scenario admitted no second reader")
}

/// The reader's Home, then that of a TV paired for it: with the shapes of the day and speed the client may send.
fn homes(cx: &Context<'_>) -> anyhow::Result<()> {
    let reader = browser(cx)?;
    pair_tv(cx, As::Cookie(&reader), "home-tv", "home-tv-id")?;
    let tv = cx.state.get("home-tv").context("no TV paired")?;
    refused(&cx.client.get(As::Nobody, "/api/v2/home")?, 401, "sign_in_required")?;
    refused(
        &cx.client.get(As::Nobody, "/api/v2/display/home")?,
        401,
        "sign_in_required",
    )?;
    for query in [
        "",
        "?wpm=180",
        "?utcOffset=-300",
        "?utcOffset=840&wpm=400",
        "?utcOffset=9999",
        "?wpm=fast",
    ] {
        let home = cx
            .client
            .get(As::Cookie(&reader), &format!("/api/v2/home{query}"))?
            .expect(200)?;
        ensure!(home.json()?["libraryOffline"] == false, "{}", home.json()?);
    }
    for query in ["", "?utcOffset=60"] {
        cx.client
            .get(As::Cookie(&tv), &format!("/api/v2/display/home{query}"))?
            .expect(200)?;
    }
    // A search lists Kavita's matches, each series as its books once the catalogue has them.
    for (who, path) in [
        (As::Cookie(&reader), "/api/v2/home"),
        (As::Cookie(&tv), "/api/v2/display/home"),
    ] {
        for query in ["harbour", "+Lantern", "nothing+like+it"] {
            let home = cx.client.get(who, &format!("{path}?query={query}"))?.expect(200)?;
            ensure!(home.json()?["shelves"] == json!([]), "{query}: {}", home.json()?);
        }
    }
    let id = cx.state.get("home-tv-id").context("no TV paired")?;
    cx.client
        .delete(As::Cookie(&reader), &format!("/api/v2/devices/{id}"))?
        .expect(204)?;
    Ok(())
}

fn owner(cx: &Context<'_>) -> String {
    cx.owner_cookie()
}

fn change(cx: &Context<'_>, body: &Value) -> anyhow::Result<Value> {
    let reply = cx.client.put(As::Cookie(&owner(cx)), ADMIN, body)?.expect(200)?;
    Ok(reply.json()?.clone())
}

/// The reader's Home after a change, so each shows what it does to the themed rows.
fn read_back(cx: &Context<'_>) -> anyhow::Result<()> {
    cx.client.get(As::Cookie(&browser(cx)?), "/api/v2/home")?.expect(200)?;
    Ok(())
}

fn controls(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = owner(cx);
    coded(&cx.client.get(cx.reader(), ADMIN)?, 403)?;
    coded(&cx.client.get(As::Nobody, ADMIN)?, 403)?;
    coded(&cx.client.put(cx.reader(), ADMIN, &json!({"pin": "winter"}))?, 403)?;
    let view = cx.client.get(As::Cookie(&owner), ADMIN)?.expect(200)?;
    ensure!(view.json()?["aiAvailable"] == false, "{}", view.json()?);
    body_refusals(cx, As::Cookie(&owner), &Method::PUT, ADMIN, 2048, "invalid_home_change")?;
    for wrong in [
        json!({"turnOff": "no-such-theme"}),
        json!({"pin": "no-such-theme"}),
        json!({"ai": true}),
    ] {
        refused(
            &cx.client.put(As::Cookie(&owner), ADMIN, &wrong)?,
            422,
            "invalid_home_change",
        )?;
    }
    for body in [
        json!({}),
        json!({"turnOff": "holiday"}),
        json!({"pin": "summer"}),
        json!({"turnOff": "summer"}),
        json!({"turnOn": "holiday"}),
        json!({"pin": "winter", "ai": false}),
        json!({"frozen": true}),
    ] {
        change(cx, &body)?;
        read_back(cx)?;
    }
    // Back as it was: nothing pinned or off, changing daily.
    let back = change(cx, &json!({"frozen": false, "pin": "", "turnOn": "summer"}))?;
    ensure!(
        back["pinned"].is_null() && back["frozen"].is_null(),
        "the controls didn't go back: {back}"
    );
    read_back(cx)
}

fn dates(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = owner(cx);
    let view = cx.client.get(As::Cookie(&owner), ADMIN)?.expect(200)?;
    let today = text(&view.json()?["today"], "day")?;
    coded(
        &cx.client.post(
            cx.reader(),
            DATES,
            &json!({"title": "Mystery week", "starts": today, "ends": today, "words": ["mystery"]}),
        )?,
        403,
    )?;
    body_refusals(cx, As::Cookie(&owner), &Method::POST, DATES, 2048, "invalid_home_date")?;
    for wrong in [
        json!({"title": "x", "starts": today, "ends": today, "words": ["mystery"]}),
        json!({"title": "Mystery week", "starts": "2026-13-01", "ends": today, "words": ["mystery"]}),
        json!({"title": "Mystery week", "starts": today, "ends": "2025-01-01", "words": ["mystery"]}),
        json!({"title": "Mystery week", "starts": "2026-01-01", "ends": "2026-06-01", "words": ["mystery"]}),
        json!({"title": "Mystery week", "starts": today, "ends": today, "words": [" ", ""]}),
    ] {
        refused(
            &cx.client.post(As::Cookie(&owner), DATES, &wrong)?,
            422,
            "invalid_home_date",
        )?;
    }
    // Near the last day a date can have, a short title or ends before starts are refused first; then the 62-day
    // window's end can't be a date, and adding days past `LocalDate`'s range fails: the bare 500 with its message,
    // compared but not judged (this once reached the fallback's bare 500).
    let last = |title: &str, starts: &str| json!({"title": title, "starts": starts, "ends": "+999999999-12-25", "words": ["mystery"]});
    for wrong in [last("x", "+999999999-12-20"), last("Mystery week", "+999999999-12-26")] {
        refused(
            &cx.client.post(As::Cookie(&owner), DATES, &wrong)?,
            422,
            "invalid_home_date",
        )?;
    }
    let past = cx.client.thrown(
        Method::POST,
        As::Cookie(&owner),
        DATES,
        Payload::Json(&last("Mystery week", "+999999999-12-20")),
    )?;
    thrown(
        &past,
        "Invalid value for EpochDay (valid values -365243219162 - 365241780471): 365241780522",
    )?;
    let added = cx
        .client
        .post(
            As::Cookie(&owner),
            DATES,
            &json!({"title": "  Mystery week ", "starts": today, "ends": today,
                    "words": ["mystery", "Mystery", "fantasy", "history"]}),
        )?
        .expect(200)?;
    let id = added.json()?["dates"]
        .as_array()
        .and_then(|d| d.first())
        .map(|d| text(d, "id"))
        .context("the date wasn't listed")??;
    // The reader's Home isn't read while the date shows: its row and the rows after it take books by the order of
    // each install's own book IDs, which the comparison can't line up.
    change(cx, &json!({"pin": id}))?;
    change(cx, &json!({"turnOff": id}))?;
    let path = format!("{DATES}/{id}");
    coded(&cx.client.delete(cx.reader(), &path)?, 403)?;
    for missing in ["date-00000000", "not-a-date"] {
        refused(
            &cx.client.delete(As::Cookie(&owner), &format!("{DATES}/{missing}"))?,
            404,
            "home_date_not_found",
        )?;
    }
    let removed = cx.client.delete(As::Cookie(&owner), &path)?.expect(200)?;
    ensure!(
        removed.json()?["dates"].as_array().is_some_and(Vec::is_empty) && removed.json()?["pinned"].is_null(),
        "the date stayed: {}",
        removed.json()?
    );
    refused(
        &cx.client.delete(As::Cookie(&owner), &path)?,
        404,
        "home_date_not_found",
    )?;
    read_back(cx)
}
