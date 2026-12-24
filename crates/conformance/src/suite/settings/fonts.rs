use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::json;

use super::{ME, TV, body_refusals, send, signed_out, tv};
use crate::client::{As, NO_ORIGIN, Payload, Reply};
use crate::json::Lookup as _;
use crate::suite::{Context, nth, refused, text};

fn served(cx: &Context<'_>, tv: &str, id: &str) -> anyhow::Result<()> {
    for (who, base) in [(cx.reader(), ME), (As::Cookie(tv), TV)] {
        let list = format!("{base}/fonts");
        signed_out(cx, &Method::GET, &list, None)?;
        let listed = cx.client.get(who, &list)?.expect(200)?;
        ensure!(
            listed.json()?.at("fonts").as_array().is_some_and(|f| f.len() == 1),
            "{}",
            listed.json()?
        );
        let path = format!("{base}/fonts/{id}");
        signed_out(cx, &Method::GET, &path, None)?;
        let file = cx.client.get(who, &path)?.expect(200)?;
        ensure!(
            file.header_values("content-type") == ["font/ttf"],
            "{:?}",
            file.header_values("content-type")
        );
        for missing in ["short", "font-nothing-like-this-one", &"f".repeat(65)] {
            refused(
                &cx.client.get(who, &format!("{base}/fonts/{missing}"))?,
                404,
                "font_not_found",
            )?;
        }
    }
    Ok(())
}

pub(super) fn fonts(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    let file = crate::repository().join("tests/fixtures/fonts/inter-latin.ttf");
    let bytes = std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?;
    let added = cx
        .client
        .send_payload(
            Method::POST,
            cx.reader(),
            &format!("{ME}/fonts?name=inter-latin.ttf"),
            Payload::Raw("font/ttf", &bytes),
            &[],
        )?
        .expect(200)?;
    let id = text(added.json()?, "id")?;
    served(cx, &tv, &id)?;
    let path = format!("{ME}/fonts/{id}");
    for short in [format!("{ME}/fonts/short"), format!("{ME}/fonts/{}", "f".repeat(65))] {
        refused(
            &send(cx, Method::PUT, cx.reader(), &short, &json!({"family": "Mine"}))?,
            404,
            "font_not_found",
        )?;
        refused(&cx.client.delete(cx.reader(), &short)?, 404, "font_not_found")?;
    }
    body_refusals(cx, cx.reader(), &Method::PUT, &path, 1_000, "invalid_font_name")?;
    signed_out(cx, &Method::PUT, &path, Some(&json!({"family": "Mine"})))?;
    for family in ["", "   ", "Tab\there", &"n".repeat(81)] {
        refused(
            &send(cx, Method::PUT, cx.reader(), &path, &json!({"family": family}))?,
            422,
            "invalid_font_name",
        )?;
    }
    refused(
        &send(
            cx,
            Method::PUT,
            cx.reader(),
            &format!("{ME}/fonts/font-nothing-like-this-one"),
            &json!({"family": "Mine"}),
        )?,
        404,
        "font_not_found",
    )?;
    let renamed = send(cx, Method::PUT, cx.reader(), &path, &json!({"family": "  My Inter  "}))?.expect(200)?;
    ensure!(
        renamed.json()?.at("fonts").at(0).at("family") == "My Inter",
        "{}",
        renamed.json()?
    );
    refused(
        &cx.client.send(Method::DELETE, cx.reader(), &path, None, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    signed_out(cx, &Method::DELETE, &path, None)?;
    cx.client.delete(cx.reader(), &path)?.expect(204)?;
    refused(&cx.client.delete(cx.reader(), &path)?, 404, "font_not_found")?;
    refused(
        &cx.client.get(As::Cookie(&tv), &format!("{TV}/fonts/{id}"))?,
        404,
        "font_not_found",
    )?;
    Ok(())
}

fn fixture(path: &str) -> anyhow::Result<Vec<u8>> {
    let file = crate::repository().join("tests/fixtures").join(path);
    std::fs::read(&file).with_context(|| format!("reading {}", file.display()))
}

fn add_font(
    cx: &Context<'_>,
    who: As<'_>,
    query: &str,
    bytes: &[u8],
    headers: &[(&str, &str)],
) -> anyhow::Result<Reply> {
    let target = format!("{ME}/fonts{query}");
    let payload = Payload::Raw("application/octet-stream", bytes);
    cx.client.send_payload(Method::POST, who, &target, payload, headers)
}

fn variant(font: &[u8], n: u16) -> anyhow::Result<Vec<u8>> {
    let count = font.get(4..6).context("the font has no table count")?;
    let tables = usize::from(u16::from_be_bytes(count.try_into()?));
    let post = (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|&at| font.get(at..at + 4).is_some_and(|tag| tag == b"post"))
        .context("the font has no post table")?;
    let offset = font.get(post + 8..post + 12).context("the post entry is cut short")?;
    let offset = usize::try_from(u32::from_be_bytes(offset.try_into()?))?;
    let mut font = font.to_vec();
    font.get_mut(offset + 8..offset + 10)
        .context("the post table is cut short")?
        .copy_from_slice(&n.to_be_bytes());
    Ok(font)
}

pub(super) fn adding_fonts(cx: &Context<'_>) -> anyhow::Result<()> {
    let ttf = fixture("fonts/inter-latin.ttf")?;
    let large = vec![0_u8; 10 * 1024 * 1024 + 1];
    refused(
        &add_font(cx, cx.reader(), "", &ttf, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(
        &add_font(cx, cx.reader(), "", &large, &[NO_ORIGIN])?,
        403,
        "untrusted_origin",
    )?;
    refused(&add_font(cx, cx.reader(), "", &large, &[])?, 413, "font_too_large")?;
    refused(&add_font(cx, As::Nobody, "", &large, &[])?, 401, "sign_in_required")?;
    for who in [
        As::Nobody,
        As::Cookie("wordperch-reader=forged"),
        As::Cookie("wordperch-reader=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
    ] {
        refused(&add_font(cx, who, "", &ttf, &[])?, 401, "sign_in_required")?;
        refused(&add_font(cx, who, "", b"not a font", &[])?, 401, "sign_in_required")?;
    }
    let mut damaged = ttf.clone();
    damaged.truncate(ttf.len() / 3);
    let unreadable: [&[u8]; 5] = [
        b"",
        b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n",
        b"OTTO",
        &damaged,
        ttf.get(..200).context("a short font")?,
    ];
    for bytes in unreadable {
        refused(&add_font(cx, cx.reader(), "", bytes, &[])?, 422, "font_unreadable")?;
    }
    for collection in ["ttc", "woff", "woff2"] {
        let bytes = fixture(&format!("formats/corpus/fonts/collection.{collection}"))?;
        refused(&add_font(cx, cx.reader(), "", &bytes, &[])?, 422, "font_collection")?;
    }
    let files = [
        "fonts/inter-latin.ttf",
        "fonts/inter-latin.woff",
        "fonts/inter-latin.woff2",
        "fonts/inter-latin-hmtx.woff2",
        "fonts/test-cff.otf",
        "fonts/test-cff2.otf",
        "fonts/test-han.woff2",
        "formats/corpus/fonts/cid.otf",
        "formats/corpus/fonts/odd-directory.ttf",
        "formats/corpus/fonts/transformed.woff2",
        "formats/corpus/fonts/composite.woff",
    ];
    let mut ids = Vec::new();
    for file in files {
        let name = file.rsplit('/').next().unwrap_or(file);
        let added = add_font(cx, cx.reader(), &format!("?name={name}"), &fixture(file)?, &[])?.expect(200)?;
        ids.push(text(added.json()?, "id")?.clone());
    }
    ensure!(nth(&ids, 2)? == nth(&ids, 3)?, "{ids:?}");
    let again = add_font(cx, cx.reader(), "?name=again.ttf", &ttf, &[])?.expect(200)?;
    ensure!(
        *again.json()?.at("id") == *nth(&ids, 0)? && again.json()?.at("fileName") == "inter-latin.ttf",
        "{}",
        again.json()?
    );
    let tv = tv(cx)?;
    refused(&add_font(cx, As::Cookie(&tv), "", &ttf, &[])?, 401, "sign_in_required")?;
    ids.dedup();
    font_names_and_limit(cx, ids)
}

fn font_names_and_limit(cx: &Context<'_>, mut ids: Vec<String>) -> anyhow::Result<()> {
    let base = fixture("formats/corpus/fonts/composite.ttf")?;
    let long = format!("?name={}%F0%9F%90%A6.ttf", "a".repeat(199));
    let names = [
        ("", "font"),
        ("?name=", "font"),
        ("?name=+++", "font"),
        ("?name=%09%20Tab%7Fbed%0A%20", "Tabbed"),
        ("?name=My%20Font%2Fbold%5C.ttf", "My Fontbold.ttf"),
        ("?name=Plus+sign.otf&name=second", "Plus sign.otf"),
        ("?other=1&name=Caf%C3%A9.woff2", "Caf\u{e9}.woff2"),
        (&long, ""),
    ];
    let first_named = ids.len();
    for (n, (query, expected)) in (1_u16..).zip(names) {
        let added = add_font(cx, cx.reader(), query, &variant(&base, n)?, &[])?.expect(200)?;
        let name = text(added.json()?, "fileName")?;
        ensure!(expected.is_empty() || name == expected, "{query}: {name}");
        ids.push(text(added.json()?, "id")?.clone());
    }
    for (query, n) in [("?name=%zz", 100), ("?name=%FF.ttf", 101)] {
        let reply = add_font(cx, cx.reader(), query, &variant(&base, n)?, &[])?;
        if reply.status == 200 {
            ids.push(text(reply.json()?, "id")?.clone());
        }
    }
    for n in 200..200 + 40_u16.saturating_sub(u16::try_from(ids.len())?) {
        let added = add_font(cx, cx.reader(), "?name=fill.ttf", &variant(&base, n)?, &[])?.expect(200)?;
        ids.push(text(added.json()?, "id")?.clone());
    }
    refused(
        &add_font(cx, cx.reader(), "", &variant(&base, 300)?, &[])?,
        409,
        "font_limit",
    )?;
    let again = add_font(cx, cx.reader(), "", &variant(&base, 1)?, &[])?.expect(200)?;
    ensure!(*again.json()?.at("id") == *nth(&ids, first_named)?, "{}", again.json()?);
    for id in &ids {
        cx.client
            .delete(cx.reader(), &format!("{ME}/fonts/{id}"))?
            .expect(204)?;
    }
    let listed = cx.client.get(cx.reader(), &format!("{ME}/fonts"))?.expect(200)?;
    ensure!(*listed.json()?.at("fonts") == json!([]), "{}", listed.json()?);
    Ok(())
}
