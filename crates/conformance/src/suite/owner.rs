use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Context, Scenario, cookie, nth, refused, text};
use crate::client::{As, NO_ORIGIN, Payload, Reply};
use crate::json::Lookup as _;

const LIBRARIES: &str = "/api/v2/admin/libraries";
const MATCHES: &str = "/api/v2/admin/works/matches";
const DECISIONS: &str = "/api/v2/admin/works/decisions";
const MINE: &str = "/api/v2/me/libraries";
const LINKED: &str = "5eed0000-0000-4000-8000-000000000011";
const LOOKALIKE: &str = "5eed0000-0000-4000-8000-000000000012";
const UNKNOWN: &str = "00000000-0000-4000-8000-000000000000";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "the phone sees what a TV shows",
            run: device_now,
        },
        Scenario {
            name: "an admin replaces, removes and brings back what is shown about an author",
            run: authors,
        },
        Scenario {
            name: "an admin sees the outside sources and orders them",
            run: outside_sources,
        },
        Scenario {
            name: "the owner's works and decisions",
            run: works,
        },
        Scenario {
            name: "the owner splits a copy that joined by itself",
            run: split,
        },
        Scenario {
            name: "a reader's accounts on other libraries",
            run: accounts,
        },
        Scenario {
            name: "the owner's libraries and their refusals",
            run: libraries,
        },
        Scenario {
            name: "the owner orders, turns off and removes libraries",
            run: library_changes,
        },
    ]
}

fn send(cx: &Context<'_>, method: Method, who: As<'_>, path: &str, body: Option<&Value>) -> anyhow::Result<Reply> {
    cx.client.send(method, who, path, body, &[])
}

pub(super) fn owner_body_refusals(
    cx: &Context<'_>,
    method: &Method,
    path: &str,
    maximum: usize,
    code: &str,
) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let valid = json!({});
    let elsewhere = cx
        .client
        .send(method.clone(), As::Cookie(&owner), path, Some(&valid), &[NO_ORIGIN])?;
    refused(&elsewhere, 403, "untrusted_origin")?;
    for who in [As::Nobody, cx.reader()] {
        refused(
            &send(cx, method.clone(), who, path, Some(&valid))?,
            403,
            "owner_required",
        )?;
    }
    let who = As::Cookie(&owner);
    let raw = |content: &str, body: &[u8]| {
        cx.client
            .send_payload(method.clone(), who, path, Payload::Raw(content, body), &[])
    };
    refused(&raw("text/plain", b"{}")?, 415, "expected_json")?;
    let long = format!("{{\"x\":\"{}\"}}", "a".repeat(maximum));
    refused(&raw("application/json", long.as_bytes())?, 413, "request_too_large")?;
    refused(&raw("application/json", b"{")?, 400, code)
}

fn owner_refusals(cx: &Context<'_>, method: &Method, path: &str) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let elsewhere = cx
        .client
        .send(method.clone(), As::Cookie(&owner), path, None, &[NO_ORIGIN])?;
    refused(&elsewhere, 403, "untrusted_origin")?;
    for who in [As::Nobody, cx.reader()] {
        refused(&send(cx, method.clone(), who, path, None)?, 403, "owner_required")?;
    }
    Ok(())
}

fn device_now(cx: &Context<'_>) -> anyhow::Result<()> {
    let c = cx.client;
    for id in ["not-a-tv", "AAAAAAAA-0000-4000-8000-000000000000"] {
        refused(
            &c.get(cx.reader(), &format!("/api/v2/devices/{id}/now"))?,
            422,
            "invalid_display_request",
        )?;
    }
    let unknown = format!("/api/v2/devices/{UNKNOWN}/now");
    for who in [As::Nobody, As::Cookie("wordperch-reader=forged")] {
        refused(&c.get(who, &unknown)?, 401, "sign_in_required")?;
    }
    refused(&c.get(cx.reader(), &unknown)?, 404, "display_not_found")?;
    cx.pace("display-pairing", 4)?;
    let pending = c
        .post(
            As::Nobody,
            "/api/v2/pairings",
            &json!({"name": "Den TV", "apiMajor": 2}),
        )?
        .expect(201)?;
    let body = pending.json()?;
    let (id, code, proof) = (text(body, "id")?, text(body, "code")?, text(body, "proof")?);
    c.post(cx.reader(), "/api/v2/pairings/review", &json!({"code": code}))?
        .expect(200)?;
    c.post(
        cx.reader(),
        &format!("/api/v2/pairings/{id}/approve"),
        &json!({"code": code}),
    )?
    .expect(204)?;
    let exchanged = c
        .post(
            As::Nobody,
            &format!("/api/v2/pairings/{id}/exchange"),
            &json!({"proof": proof}),
        )?
        .expect(200)?;
    let tv = cookie(&exchanged, "wordperch-display")?;
    let now = format!("/api/v2/devices/{id}/now");
    let quiet = c.get(cx.reader(), &now)?.expect(200)?;
    ensure!(*quiet.json()?.at("live") == json!(false), "{}", quiet.json()?);
    refused(&c.get(As::Cookie(&tv), &now)?, 401, "sign_in_required")?;
    let (edition, href) = cx.chapter()?;
    let report = json!({"mode": "listen", "bookId": cx.book, "editionId": edition, "title": "The Lantern",
        "chapter": "One", "href": href, "offset": 12, "playing": true});
    c.put(As::Cookie(&tv), "/api/v2/display/now", &report)?.expect(200)?;
    let reading = c.get(cx.reader(), &now)?.expect(200)?;
    ensure!(*reading.json()?.at("bookId") == json!(cx.book), "{}", reading.json()?);
    c.put(As::Cookie(&tv), "/api/v2/display/now", &json!({"mode": "home"}))?
        .expect(200)?;
    c.get(cx.reader(), &now)?.expect(200)?;
    c.delete(cx.reader(), &format!("/api/v2/devices/{id}"))?.expect(204)?;
    refused(&c.get(cx.reader(), &now)?, 404, "display_not_found")
}

fn matches(cx: &Context<'_>) -> anyhow::Result<Value> {
    let reply = cx.client.get(As::Cookie(&cx.owner_cookie()), MATCHES)?.expect(200)?;
    Ok(reply.json()?.clone())
}

fn works(cx: &Context<'_>) -> anyhow::Result<()> {
    for who in [As::Nobody, cx.reader()] {
        refused(&cx.client.get(who, MATCHES)?, 403, "owner_required")?;
    }
    let first = matches(cx)?;
    ensure!(*first.at("links").at(0).at("copy") == json!(LINKED), "{first}");
    let reasons: Vec<&str> = first
        .at("suggestions")
        .as_array()
        .context("no suggestions")?
        .iter()
        .filter_map(|s| s.at("reason").as_str())
        .collect();
    ensure!(reasons.contains(&"isbn") && reasons.contains(&"title"), "{first}");
    owner_body_refusals(cx, &Method::POST, DECISIONS, 2_048, "invalid_decision")?;
    let owner = cx.owner_cookie();
    let decide = |a: &str, b: &str| cx.client.post(As::Cookie(&owner), DECISIONS, &json!({"a": a, "b": b}));
    for (a, b) in [(cx.book, cx.book), ("", cx.book), (&*"w".repeat(129), cx.book)] {
        refused(&decide(a, b)?, 422, "invalid_decision")?;
    }
    refused(
        &cx.client.post(As::Cookie(&owner), DECISIONS, &json!({"a": cx.book}))?,
        400,
        "invalid_decision",
    )?;
    refused(&decide(cx.book, UNKNOWN)?, 404, "book_not_found")?;
    decide(LOOKALIKE, cx.book)?.expect(204)?;
    decide(cx.book, LOOKALIKE)?.expect(204)?;
    let decided = matches(cx)?;
    ensure!(
        decided.at("decisions").as_array().is_some_and(|d| d.len() == 1),
        "{decided}"
    );
    let reverse = |a: &str, b: &str| format!("{DECISIONS}/{a}/{b}");
    owner_refusals(cx, &Method::DELETE, &reverse(cx.book, LOOKALIKE))?;
    refused(
        &cx.client.delete(As::Cookie(&owner), &reverse(cx.book, UNKNOWN))?,
        404,
        "decision_not_found",
    )?;
    cx.client
        .delete(As::Cookie(&owner), &reverse(LOOKALIKE, cx.book))?
        .expect(204)?;
    refused(
        &cx.client.delete(As::Cookie(&owner), &reverse(cx.book, LOOKALIKE))?,
        404,
        "decision_not_found",
    )?;
    matches(cx).map(drop)
}

fn split(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let path = |work: &str, copy: &str| format!("/api/v2/admin/works/{work}/copies/{copy}/split");
    owner_refusals(cx, &Method::POST, &path(cx.book, LINKED))?;
    let post = |p: &str| cx.client.send(Method::POST, As::Cookie(&owner), p, None, &[]);
    refused(&post(&path(cx.book, UNKNOWN))?, 404, "copy_not_found")?;
    refused(&post(&path(LOOKALIKE, LINKED))?, 404, "copy_not_found")?;
    refused(&post(&path(LOOKALIKE, LOOKALIKE))?, 409, "copy_not_linked")?;
    let split = post(&path(cx.book, LINKED))?.expect(200)?;
    ensure!(*split.json()?.at("work") == json!(LINKED), "{}", split.json()?);
    refused(&post(&path(cx.book, LINKED))?, 404, "copy_not_found")?;
    refused(&post(&path(LINKED, LINKED))?, 409, "copy_not_linked")?;
    let after = matches(cx)?;
    ensure!(after.at("links").as_array().is_some_and(Vec::is_empty), "{after}");
    ensure!(
        *after.at("decisions").at(0).at("decision") == json!("different"),
        "{after}"
    );
    Ok(())
}

fn accounts(cx: &Context<'_>) -> anyhow::Result<()> {
    let c = cx.client;
    for who in [As::Nobody, As::Cookie("wordperch-reader=forged")] {
        refused(&c.get(who, MINE)?, 401, "sign_in_required")?;
    }
    let listed = c.get(cx.reader(), MINE)?.expect(200)?;
    ensure!(listed.json()? == &json!({"libraries": []}), "{}", listed.json()?);
    let attic = format!("{MINE}/attic");
    let secret = json!({"secret": "a long enough key"});
    let elsewhere = c.send(Method::PUT, cx.reader(), &attic, Some(&secret), &[NO_ORIGIN])?;
    refused(&elsewhere, 403, "untrusted_origin")?;
    let raw =
        |content: &str, body: &[u8]| c.send_payload(Method::PUT, cx.reader(), &attic, Payload::Raw(content, body), &[]);
    refused(&raw("text/plain", b"{}")?, 415, "expected_json")?;
    let long = format!("{{\"secret\":\"{}\"}}", "a".repeat(8_192 + 512));
    refused(&raw("application/json", long.as_bytes())?, 413, "request_too_large")?;
    refused(&raw("application/json", b"{")?, 400, "invalid_credential")?;
    refused(
        &c.put(cx.reader(), &attic, &json!({"secret": " short\t "}))?,
        422,
        "invalid_credential",
    )?;
    refused(&c.put(As::Nobody, &attic, &secret)?, 401, "sign_in_required")?;
    refused(&c.put(cx.reader(), &attic, &secret)?, 404, "library_not_found")?;
    let elsewhere = c.send(Method::DELETE, cx.reader(), &attic, None, &[NO_ORIGIN])?;
    refused(&elsewhere, 403, "untrusted_origin")?;
    refused(&c.delete(As::Nobody, &attic)?, 401, "sign_in_required")?;
    for key in ["Attic", "shelf", "a-very-long-library-key"] {
        refused(
            &c.delete(cx.reader(), &format!("{MINE}/{key}"))?,
            404,
            "library_not_found",
        )?;
    }
    let unlinked = c.delete(cx.reader(), &attic)?.expect(200)?;
    ensure!(unlinked.json()? == &json!({"libraries": []}), "{}", unlinked.json()?);
    refused(&c.delete(cx.reader(), &attic)?, 404, "library_not_found")
}

fn listed(reply: &Reply) -> anyhow::Result<Vec<String>> {
    let list = reply.json()?.at("libraries").as_array().context("no libraries")?;
    list.iter()
        .map(|l| {
            l.at("id")
                .as_str()
                .map(str::to_owned)
                .context("a library without an ID")
        })
        .collect()
}

fn libraries(cx: &Context<'_>) -> anyhow::Result<()> {
    let c = cx.client;
    for who in [As::Nobody, cx.reader()] {
        refused(&c.get(who, LIBRARIES)?, 403, "owner_required")?;
    }
    let owner = cx.owner_cookie();
    let list = c.get(As::Cookie(&owner), LIBRARIES)?.expect(200)?;
    let ids = listed(&list)?;
    ensure!(ids.len() == 3 && nth(&ids, 1)? == "member-shelf", "{}", list.json()?);
    owner_body_refusals(cx, &Method::POST, LIBRARIES, 8_192, "invalid_library")?;
    for body in [
        json!({"provider": "opds", "name": "Annex", "location": "https://annex.example"}),
        json!({"provider": "opds", "name": " ", "location": "https://annex.example"}),
        json!({"provider": "opds", "name": "Annex", "location": "", "readerAccounts": true}),
    ] {
        refused(&c.post(As::Cookie(&owner), LIBRARIES, &body)?, 422, "invalid_library")?;
    }
    refused(
        &c.post(As::Cookie(&owner), LIBRARIES, &json!({"name": "Annex"}))?,
        400,
        "invalid_library",
    )?;
    owner_body_refusals(
        cx,
        &Method::PUT,
        &format!("{LIBRARIES}/order"),
        65_536,
        "invalid_library",
    )?;
    let one = format!("{LIBRARIES}/member-shelf");
    owner_body_refusals(cx, &Method::PUT, &one, 2_048, "invalid_library")?;
    owner_refusals(cx, &Method::DELETE, &one)
}

fn library_changes(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let who = As::Cookie(&owner);
    let c = cx.client;
    let home = nth(&listed(&c.get(who, LIBRARIES)?.expect(200)?)?, 0)?.clone();
    let order = format!("{LIBRARIES}/order");
    for ids in [
        json!(["member-shelf"]),
        json!(["member-shelf", "member-shelf"]),
        json!([home, "member-shelf"]),
    ] {
        refused(&c.put(who, &order, &json!({"ids": ids}))?, 409, "library_order_changed")?;
    }
    let ordered = c
        .put(who, &order, &json!({"ids": ["member-attic", "member-shelf"]}))?
        .expect(200)?;
    ensure!(nth(&listed(&ordered)?, 1)? == "member-attic", "{}", ordered.json()?);
    let change = |id: &str, body: Value| c.put(who, &format!("{LIBRARIES}/{id}"), &body);
    refused(&change(&home, json!({"enabled": false}))?, 409, "first_library_fixed")?;
    refused(&change("member-shelf", json!({}))?, 422, "invalid_library")?;
    refused(
        &change("member-none", json!({"enabled": true}))?,
        404,
        "library_not_found",
    )?;
    refused(
        &change("member-none", json!({"readerAccounts": false}))?,
        404,
        "library_not_found",
    )?;
    refused(
        &change("member-shelf", json!({"readerAccounts": true}))?,
        422,
        "invalid_library",
    )?;
    refused(
        &change("member-attic", json!({"readerAccounts": false, "enabled": true}))?,
        422,
        "invalid_library",
    )?;
    let activated = change("member-attic", json!({"readerAccounts": true, "enabled": true}))?.expect(200)?;
    ensure!(activated.json()?.at("libraries").at(1).at("readerAccounts") == true);
    change("member-attic", json!({"readerAccounts": true}))?.expect(200)?;
    let off = change("member-shelf", json!({"enabled": false}))?.expect(200)?;
    ensure!(
        *off.json()?.at("libraries").at(2).at("state") == json!("disabled"),
        "{}",
        off.json()?
    );
    let remove = |id: &str| c.delete(who, &format!("{LIBRARIES}/{id}"));
    refused(&remove(&home)?, 409, "first_library_fixed")?;
    refused(&remove("member-none")?, 404, "library_not_found")?;
    let removed = remove("member-attic")?.expect(200)?;
    ensure!(
        listed(&removed)? == [home, "member-shelf".to_owned()],
        "{}",
        removed.json()?
    );
    refused(&remove("member-attic")?, 404, "library_not_found")
}

fn authors(cx: &Context<'_>) -> anyhow::Result<()> {
    const AUTHOR: &str = "/api/v2/admin/authors/18";
    let owner = cx.owner_cookie();
    let who = As::Cookie(&owner);
    let other: String = cx.state.get("other").context("no second reader was admitted")?;
    let reader = As::Cookie(&other);
    let shown = |state: &str| -> anyhow::Result<Value> {
        let detail = cx.client.get(reader, "/api/v2/authors/18")?.expect(200)?;
        let admin = cx.client.get(who, AUTHOR)?.expect(200)?;
        ensure!(
            *admin.json()?.at("choices").at("biography") == state,
            "{}",
            admin.json()?
        );
        Ok(detail.json()?.at("biography").clone())
    };
    let found = json!("Marta Silva kept bees & wrote at night.");
    let mut library = shown("found")?;
    for _ in 0..50 {
        if *library.at("text") == found {
            break;
        }
        crate::clock::pause(std::time::Duration::from_millis(200));
        library = shown("found")?;
    }
    ensure!(*library.at("text") == found, "the library's own text: {library}");
    let text = format!("{AUTHOR}/biography");
    let portrait = format!("{AUTHOR}/portrait");
    owner_body_refusals(cx, &Method::PUT, &text, 65_536, "invalid_biography")?;
    for (method, path) in [
        (Method::DELETE, text.clone()),
        (Method::DELETE, portrait.clone()),
        (Method::POST, format!("{text}/found")),
        (Method::POST, format!("{portrait}/found")),
    ] {
        owner_refusals(cx, &method, &path)?;
    }
    let own = json!({"text": "Our own words.", "language": "en"});
    send(cx, Method::PUT, who, &text, Some(&own))?.expect(200)?;
    ensure!(*shown("own")?.at("text") == "Our own words.");
    send(cx, Method::DELETE, who, &text, None)?.expect(200)?;
    ensure!(shown("nothing")?.is_null());
    send(cx, Method::POST, who, &format!("{text}/found"), None)?.expect(200)?;
    ensure!(shown("found")? == library);
    refused(
        &send(cx, Method::PUT, who, &text, Some(&json!({"text": " "})))?,
        422,
        "invalid_biography",
    )?;
    let raw = |content: &str, body: &[u8]| {
        cx.client
            .send_payload(Method::PUT, who, &portrait, Payload::Raw(content, body), &[])
    };
    refused(&raw("image/png", b"x")?, 415, "expected_binary")?;
    refused(
        &raw("application/octet-stream", b"not a picture")?,
        422,
        "invalid_portrait",
    )?;
    for path in ["authors/999", "authors/%40nowhere%2F1"] {
        refused(
            &cx.client.get(who, &format!("/api/v2/admin/{path}"))?,
            404,
            "author_not_found",
        )?;
    }
    Ok(())
}

fn outside_sources(cx: &Context<'_>) -> anyhow::Result<()> {
    const SOURCES: &str = "/api/v2/admin/sources";
    const PEOPLE: &str = "/api/v2/admin/sources/people";
    const NOBODY: &str = "/api/v2/admin/sources/plugins/nobody-here";
    let owner = cx.owner_cookie();
    let who = As::Cookie(&owner);
    let sources = cx.client.get(who, SOURCES)?.expect(200)?.json()?.clone();
    let ids: Vec<&Value> = sources
        .at("people")
        .as_array()
        .context("people")?
        .iter()
        .map(|one| one.at("id"))
        .collect();
    for other in [As::Nobody, cx.reader()] {
        refused(&cx.client.get(other, SOURCES)?, 403, "owner_required")?;
    }
    owner_body_refusals(cx, &Method::PUT, PEOPLE, 65_536, "invalid_source_order")?;
    let same = send(cx, Method::PUT, who, PEOPLE, Some(&json!({"order": ids})))?.expect(200)?;
    ensure!(same.json()?.at("people") == sources.at("people"), "{}", same.json()?);
    refused(
        &send(cx, Method::PUT, who, PEOPLE, Some(&json!({"order": ["nobody-here"]})))?,
        422,
        "invalid_source_order",
    )?;
    owner_body_refusals(cx, &Method::PUT, NOBODY, 65_536, "invalid_source_switch")?;
    refused(
        &send(cx, Method::PUT, who, NOBODY, Some(&json!({"on": true})))?,
        404,
        "source_not_found",
    )?;
    let films = send(
        cx,
        Method::PUT,
        who,
        "/api/v2/admin/sources/films",
        Some(&json!({"order": []})),
    )?;
    refused(&films, 404, "source_not_found")?;
    Ok(())
}
