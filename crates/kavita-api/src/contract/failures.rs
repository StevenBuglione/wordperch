use super::upstream::{Reply, Upstream, closed};
use super::{KEY, client, failed, held};
use crate::client::Client;

const STATUSES: [(u16, &str, &str); 6] = [
    (401, "upstream_key_rejected", "upstream_key_rejected"),
    (403, "upstream_access_denied", "upstream_access_denied"),
    (404, "upstream_not_found", "upstream_not_found"),
    (500, "upstream_unavailable", "upstream_unavailable"),
    (503, "upstream_unavailable", "upstream_unavailable"),
    (302, "upstream_redirect_denied", "upstream_unavailable"),
];

pub async fn upstream_statuses_map_to_the_contracts_codes<K: Client>() -> Result<(), String> {
    for (status, read, write) in STATUSES {
        let reply = || Reply::status(status).header("Location", "http://elsewhere.invalid/");
        let upstream = Upstream::start(&[
            ("Account", reply()),
            ("Library/libraries", reply()),
            ("Series/v2", reply()),
            ("ReadingList/update-by-series", reply()),
        ])?;
        let kavita: K = client(&upstream)?;
        let step = format!("a {status} reply");
        failed(&step, kavita.account(KEY).await, read)?;
        failed(&step, kavita.libraries(KEY).await, read)?;
        failed(&step, kavita.catalog_page(KEY, 1, 2).await, read)?;
        failed(&step, kavita.add_to_reading_list(KEY, "10", "42", None).await, write)?;
        assert_eq!(upstream.seen().len(), 4, "{step}: a redirect is never followed");
    }

    let wrong = Upstream::start(&[
        ("Account", Reply::json("{")),
        ("Library/libraries", Reply::json(r#"{"id":1,"name":"Shelf"}"#)),
        ("Series/v2", Reply::json("[]").header("Pagination", "not json")),
        ("Collection", Reply::json(&format!("[{}]", " ".repeat(1_048_576)))),
        ("Series/42", Reply::bytes("application/json", vec![0xff, 0xfe])),
    ])?;
    let kavita: K = client(&wrong)?;
    failed(
        "a reply that is not JSON",
        kavita.account(KEY).await,
        "upstream_contract",
    )?;
    failed("an object for a list", kavita.libraries(KEY).await, "upstream_contract")?;
    failed(
        "a page without paging",
        kavita.catalog_page(KEY, 1, 2).await,
        "upstream_contract",
    )?;
    failed(
        "a reply past the limit",
        kavita.collections(KEY).await,
        "upstream_contract",
    )?;
    failed(
        "a reply that is not text",
        kavita.series(KEY, "42").await,
        "upstream_unavailable",
    )?;

    let gone: K = held("a client", K::new(&closed()?, None))?;
    failed("an unreachable Kavita", gone.account(KEY).await, "upstream_unavailable")?;
    failed(
        "an unreachable Kavita",
        gone.login("ada", "pw").await,
        "upstream_unavailable",
    )?;
    let refused = gone.add_to_reading_list(KEY, "10", "42", None).await;
    failed("an unreachable Kavita", refused, "upstream_unavailable")?;
    Ok(())
}
