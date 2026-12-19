use anyhow::ensure;
use reqwest::Method;

use super::{Context, Scenario};
use crate::client::{As, Reply};

const UNREADABLE_THREAD: &str = "5ef00000-0000-4000-8000-000000000001";

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "an unknown path or method gets the framework's reply",
            run: unmatched,
        },
        Scenario {
            name: "a miss gets the status the routing tree picks",
            run: routing,
        },
        Scenario {
            name: "HEAD and OPTIONS get the framework's reply",
            run: head_and_options,
        },
        Scenario {
            name: "the root and /reader redirect to the reader",
            run: redirects,
        },
        Scenario {
            name: "a reader file that isn't there gets the framework's reply",
            run: reader_files,
        },
        Scenario {
            name: "the voice socket without an upgrade gets the framework's reply",
            run: voice_without_upgrade,
        },
        Scenario {
            name: "a percent escape that doesn't decode gets the framework's reply",
            run: undecodable,
        },
        Scenario {
            name: "an exception no handler takes gets the framework's reply",
            run: unhandled,
        },
    ]
}

fn expect(cx: &Context<'_>, who: As<'_>, requests: &[(Method, &str, u16)]) -> anyhow::Result<()> {
    for (method, target, status) in requests {
        let reply = cx.client.unlisted(method.clone(), who, target, &[])?;
        ensure!(
            reply.status == *status,
            "{method} {target}: expected HTTP {status}, got {}",
            reply.status
        );
    }
    Ok(())
}

fn unmatched(cx: &Context<'_>) -> anyhow::Result<()> {
    let reader = As::Cookie(cx.reader);
    expect(
        cx,
        As::Nobody,
        &[
            (Method::GET, "/no-such-path", 404),
            (Method::GET, "/api/v2/no-such-operation", 404),
            (Method::DELETE, "/api/v2/release", 405),
            (Method::POST, "/health/live", 405),
            (Method::PUT, "/health/ready", 405),
            (Method::POST, "/no-such-path", 404),
        ],
    )?;
    expect(
        cx,
        reader,
        &[
            (Method::PATCH, "/api/v2/me", 405),
            (Method::GET, "/api/v2/me/", 404),
            (Method::GET, "//api/v2/me", 200),
        ],
    )
}

fn routing(cx: &Context<'_>) -> anyhow::Result<()> {
    expect(
        cx,
        As::Nobody,
        &[
            (Method::POST, "/opds", 405),
            (Method::POST, "/opds/", 405),
            (Method::PATCH, "/mcp", 405),
            (Method::OPTIONS, "/", 404),
            (Method::GET, "/health/live/", 404),
            (Method::GET, "/health/ready", 200),
            (Method::GET, "/api", 404),
            (Method::GET, "/api/v2/", 404),
            (Method::POST, "/api/v2/books/a-book", 404),
            (Method::PUT, "/api/v2/editions/an-edition/enrichments", 404),
            (Method::GET, "/api/v2/editions/an-edition/enrichments/a/b", 404),
            (Method::GET, "/api/v2/pairings", 405),
            (Method::GET, "/api/v2/intelligence/no-such-operation", 404),
        ],
    )?;
    expect(
        cx,
        As::Cookie(cx.reader),
        &[
            (Method::GET, "/api/v2/m%65", 200),
            (Method::GET, "/api/v2//me", 200),
            (Method::GET, "/%61pi/v2///me", 200),
            (Method::GET, "/api/v2/books/%FF", 404),
            (Method::GET, "/api/v2/%62ooks?limit=1", 200),
            (Method::GET, "//health/live", 200),
            (Method::GET, "/health//ready", 200),
            (Method::GET, "/api/v2//release", 200),
            (Method::GET, "//reader/index.html", 200),
            (Method::GET, "//reader", 302),
            (Method::GET, "/api/v2%2Fme", 404),
            (Method::GET, "/api/v2/books/", 404),
            (Method::DELETE, "/api/v2/devices/", 404),
            (Method::GET, "/api/v2/me/voice/live/", 404),
            (Method::POST, "/api/v2/me/voice/live", 405),
        ],
    )
}

fn head_and_options(cx: &Context<'_>) -> anyhow::Result<()> {
    expect(
        cx,
        As::Nobody,
        &[
            (Method::HEAD, "/health/live", 405),
            (Method::HEAD, "/health/ready", 405),
            (Method::HEAD, "/api/v2/release", 405),
            (Method::HEAD, "/", 404),
            (Method::HEAD, "/no-such-path", 404),
            (Method::OPTIONS, "/health/live", 405),
            (Method::OPTIONS, "/api/v2/me", 405),
            (Method::OPTIONS, "/no-such-path", 404),
        ],
    )?;
    expect(
        cx,
        As::Cookie(cx.reader),
        &[
            (Method::HEAD, "/api/v2/me", 405),
            (Method::OPTIONS, "/api/v2/books", 405),
        ],
    )?;
    let preflight = cx.client.unlisted(
        Method::OPTIONS,
        As::Nobody,
        "/api/v2/me",
        &[
            ("Access-Control-Request-Method", "PUT"),
            ("Access-Control-Request-Headers", "content-type"),
        ],
    )?;
    ensure!(preflight.status == 405, "preflight: {}", preflight.status);
    Ok(())
}

fn redirects(cx: &Context<'_>) -> anyhow::Result<()> {
    for target in ["/", "/?from=home", "/reader", "/reader?x=1", "//"] {
        let reply = cx.client.unlisted(Method::GET, As::Nobody, target, &[])?;
        ensure!(
            reply.status == 302 && location(&reply) == Some("/reader/"),
            "GET {target}: {} to {:?}",
            reply.status,
            location(&reply)
        );
    }
    expect(
        cx,
        As::Nobody,
        &[
            (Method::POST, "/", 404),
            (Method::DELETE, "/reader", 405),
            (Method::GET, "/?x=%ZZ", 400),
            (Method::GET, "/reader?x=%ZZ", 400),
            (Method::GET, "/reader/missing.js?x=%ZZ", 400),
            (Method::GET, "/no-such-path?x=%ZZ", 404),
            (Method::GET, "/api/v2/me/voice/live?x=%ZZ", 400),
        ],
    )
}

fn location(reply: &Reply) -> Option<&str> {
    reply.header_values("location").first().copied()
}

fn reader_files(cx: &Context<'_>) -> anyhow::Result<()> {
    expect(
        cx,
        As::Nobody,
        &[
            (Method::GET, "/reader/missing.js", 404),
            (Method::GET, "/reader/assets/", 404),
            (Method::GET, "/reader/assets", 404),
            (Method::GET, "/reader/canvaskit/", 404),
            (Method::GET, "/reader/assets%2Ffonts", 404),
            (Method::GET, "/reader/index.html%00", 404),
            (Method::GET, "/reader//index.html", 200),
            (Method::GET, "/reader/index.html.unknown", 404),
            (Method::HEAD, "/reader/", 404),
            (Method::HEAD, "/reader/index.html", 404),
            (Method::POST, "/reader/", 404),
            (Method::POST, "/reader/index.html", 404),
        ],
    )?;
    cx.client
        .unlisted(Method::GET, As::Nobody, "/reader/.last_build_id", &[])?;
    Ok(())
}

fn voice_without_upgrade(cx: &Context<'_>) -> anyhow::Result<()> {
    const LIVE: &str = "/api/v2/me/voice/live";
    expect(cx, As::Nobody, &[(Method::GET, LIVE, 400)])?;
    expect(cx, As::Cookie(cx.reader), &[(Method::GET, LIVE, 400)])?;
    let keyless = cx.client.unlisted(
        Method::GET,
        As::Cookie(cx.reader),
        LIVE,
        &[("Upgrade", "websocket"), ("Sec-WebSocket-Version", "13")],
    )?;
    ensure!(keyless.status == 400, "an upgrade without a key: {}", keyless.status);
    Ok(())
}

fn undecodable(cx: &Context<'_>) -> anyhow::Result<()> {
    expect(
        cx,
        As::Cookie(cx.reader),
        &[
            (Method::GET, "/api/v2/books/%ZZ", 400),
            (Method::GET, "/no-such-path/%ZZ", 400),
            (Method::GET, "/api/v2/search?q=%ZZ", 400),
            (Method::GET, "/api/v2/search?q=%", 400),
            (Method::GET, "/api/v2/books?query=%ZZ", 400),
            (Method::GET, "/api/v2/me/lists?book=%ZZ", 400),
            (Method::GET, "/api/v2/me/shelves?book=%ZZ", 400),
        ],
    )
}

fn unhandled(cx: &Context<'_>) -> anyhow::Result<()> {
    let target = format!("/api/v2/me/ai/threads/{UNREADABLE_THREAD}");
    expect(cx, As::Cookie(cx.reader), &[(Method::GET, &target, 500)])
}
