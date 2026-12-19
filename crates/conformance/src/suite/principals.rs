use anyhow::ensure;
use reqwest::Method;
use serde_json::json;

use super::{Context, Scenario, refused};
use crate::client::{As, NO_ORIGIN};
use crate::json::Lookup as _;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "a reader cookie decides before the owner's",
            run: precedence,
        },
        Scenario {
            name: "signing out needs the page's own origin",
            run: logout,
        },
        Scenario {
            name: "capabilities and the display client's version",
            run: capabilities,
        },
    ]
}

fn precedence(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = cx.owner_cookie();
    let me = cx.client.get(As::Cookie(&owner), "/api/v2/me")?.expect(200)?;
    ensure!(me.json()?.at("role") == "instance_administrator", "{}", me.json()?);
    for reader in [
        "wordperch-reader=forged",
        "wordperch-reader=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
    ] {
        let both = format!("{reader}; {owner}");
        refused(
            &cx.client.get(As::Cookie(&both), "/api/v2/me")?,
            401,
            "sign_in_required",
        )?;
    }
    let both = format!("{}; {owner}", cx.reader);
    let me = cx.client.get(As::Cookie(&both), "/api/v2/me")?.expect(200)?;
    ensure!(me.json()?.at("role") == "reader", "{}", me.json()?);
    Ok(())
}

fn logout(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = "/api/v2/auth/logout";
    let none = cx.client.send(Method::POST, cx.reader(), path, None, &[NO_ORIGIN])?;
    refused(&none, 403, "untrusted_origin")?;
    let elsewhere = cx.client.send(
        Method::POST,
        cx.reader(),
        path,
        None,
        &[("Origin", "https://elsewhere.example")],
    )?;
    refused(&elsewhere, 403, "untrusted_origin")?;
    cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
    let anyone = cx.client.send(Method::POST, As::Nobody, path, None, &[])?.expect(204)?;
    ensure!(
        anyone.cookie("wordperch-reader").as_deref() == Some("wordperch-reader="),
        "signing out didn't clear the cookie: {:?}",
        anyone.header_values("set-cookie")
    );
    let forged = cx
        .client
        .send(Method::POST, As::Cookie("wordperch-reader=forged"), path, None, &[])?;
    forged.expect(204)?;
    Ok(())
}

fn capabilities(cx: &Context<'_>) -> anyhow::Result<()> {
    let path = "/api/v2/capabilities";
    let features = cx.client.get(As::Nobody, path)?.expect(200)?;
    ensure!(
        features.json()?.get("libraryConfigured") == Some(&json!(true)),
        "the library isn't served: {}",
        features.json()?
    );
    cx.client
        .get(As::Nobody, &format!("{path}?displayMajor=2"))?
        .expect(200)?;
    for major in ["1", "3", "two"] {
        refused(
            &cx.client.get(As::Nobody, &format!("{path}?displayMajor={major}"))?,
            426,
            "display_client_incompatible",
        )?;
    }
    Ok(())
}
