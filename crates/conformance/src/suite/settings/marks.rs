use anyhow::ensure;
use reqwest::Method;
use serde_json::json;

use super::{ME, TV, body_refusals, send, signed_out, tv};
use crate::client::{As, NO_ORIGIN};
use crate::json::Lookup as _;
use crate::suite::{Context, refused};

pub(super) fn marks(cx: &Context<'_>) -> anyhow::Result<()> {
    let tv = tv(cx)?;
    let book = cx.book;
    cx.client
        .put(cx.reader(), &format!("{ME}/books/{book}/marks"), &json!({"next": true}))?
        .expect(200)?;
    for (who, base) in [(cx.reader(), ME), (As::Cookie(&tv), TV)] {
        let path = format!("{base}/books/{book}/marks");
        signed_out(cx, &Method::GET, &path, None)?;
        let marks = cx.client.get(who, &path)?.expect(200)?;
        ensure!(marks.json()?.at("next") == true, "{}", marks.json()?);
        cx.client
            .get(who, &format!("{base}/books/a-book-nobody-has/marks"))?
            .expect(200)?;
        refused(
            &cx.client.get(who, &format!("{base}/books/{}/marks", "b".repeat(65)))?,
            404,
            "book_not_found",
        )?;

        let up_next = format!("{base}/up-next");
        body_refusals(cx, who, &Method::PUT, &up_next, 8_000, "invalid_preferences")?;
        signed_out(cx, &Method::PUT, &up_next, Some(&json!({"books": []})))?;
        let many: Vec<String> = (0..201).map(|i| format!("book-{i}")).collect();
        for invalid in [
            json!({"books": many}),
            json!({"books": [""]}),
            json!({"books": ["b".repeat(65)]}),
        ] {
            refused(
                &send(cx, Method::PUT, who, &up_next, &invalid)?,
                422,
                "invalid_preferences",
            )?;
        }
        send(
            cx,
            Method::PUT,
            who,
            &up_next,
            &json!({"books": ["not-up-next", book, book]}),
        )?
        .expect(204)?;
        send(cx, Method::PUT, who, &up_next, &json!({"books": []}))?.expect(204)?;

        let seen = format!("{base}/inbox/seen");
        refused(
            &cx.client.send(Method::POST, who, &seen, None, &[NO_ORIGIN])?,
            403,
            "untrusted_origin",
        )?;
        signed_out(cx, &Method::POST, &seen, None)?;
        cx.client.send(Method::POST, who, &seen, None, &[])?.expect(204)?;
    }
    cx.client
        .put(
            cx.reader(),
            &format!("{ME}/books/{book}/marks"),
            &json!({"next": false}),
        )?
        .expect(200)?;
    Ok(())
}
