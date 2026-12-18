//! What the provider does with a small synthetic library, natively. The library contract kit (slice 8) runs the whole
//! contract against the component; these check the port's own choices: failure codes that carry no credential, the
//! administrator-only install id, paging, filters and a streamed book's receipt.

use std::cell::RefCell;

use base64::Engine as _;
use serde_json::{Value, json};

use crate::provider::{
    BOOK_NOT_FOUND, CONTRACT, DOWNLOAD_DENIED, KEY_REJECTED, NOT_FOUND, Provider, TOO_LARGE, UNAVAILABLE, Upstream,
};
use crate::sha256;
use crate::wordperch::plugin::library_types::SeriesFilter;

const ADA: &str = "5eef5000-ada0-4000-8000-000000000001";
const BEN: &str = "5eef5000-be00-4000-8000-000000000002";
const BOOK: &[u8] = b"PK\x03\x04 a synthetic book's bytes, long enough to arrive in more than one read";

/// The Hello Library service with two accounts, two series and one collection. Ben may see only the first series and
/// may not download.
#[derive(Default)]
struct StandIn {
    offline: bool,
    broken: bool,
    sunk: RefCell<Vec<u8>>,
    read_at: RefCell<usize>,
}

fn account(credential: &str) -> Value {
    match credential {
        ADA => json!({"id": "1", "name": "ada", "createdAt": "2024-01-01T00:00:00Z", "administrator": true,
            "canDownload": true, "ageLimit": null}),
        BEN => json!({"id": "2", "name": "ben", "createdAt": "2024-02-01T00:00:00Z", "administrator": false,
            "canDownload": false, "ageLimit": 12}),
        _ => Value::Null,
    }
}

fn series() -> Vec<Value> {
    vec![
        json!({"id": "10", "section": "1", "name": "The Lantern Keeper", "createdAt": "2024-03-01", "revision": "r1",
        "ageRating": 0, "author": {"id": "7", "name": "Ada Example"}, "genres": ["Sea stories"], "summary": "Lights.",
        "books": [
            {"id": "100", "title": "Book One", "number": 1.0, "pages": 300, "words": 90000, "isbn": "9780000000002",
                "released": "1987-05-01", "language": "en"},
            {"id": "101", "title": "Book Two", "number": 2.0, "pages": 200, "words": 60000, "isbn": null,
                "released": "1990-05-01", "language": null},
        ]}),
        json!({"id": "11", "section": "1", "name": "Salt and Starlight", "createdAt": "2024-04-01", "revision": "r2",
            "ageRating": 16, "author": {"id": "8", "name": "Bo Placeholder"}, "genres": [], "summary": "Poems.",
            "books": [{"id": "110", "title": "Salt", "number": null, "pages": 96, "words": 9000, "isbn": null,
                "released": "unknown", "language": "en"}]}),
    ]
}

impl Upstream for StandIn {
    fn upstream(&self, op: &str, input: &Value) -> Result<String, String> {
        if self.offline {
            return Err("unavailable".into());
        }
        if self.broken {
            return Ok("not json".into());
        }
        let who = input["account"]["id"].as_str().unwrap_or_default();
        let visible = series()
            .into_iter()
            .filter(|s| who == "1" || s["id"] == "10")
            .collect::<Vec<_>>();
        let answer = match op {
            "account" => account(input["credential"].as_str().unwrap_or_default()),
            "installation" => json!({"id": "install-5eef5000", "version": "0.8.4"}),
            "sections" => json!([{"id": "1", "name": "Classics"}]),
            "series" => Value::from(visible),
            "collections" => json!([{"id": "c1", "title": "Favourites", "series": ["11", "10"]}]),
            "cover" => {
                json!({"type": "image/png", "bytes": base64::engine::general_purpose::STANDARD.encode([137, 80, 78, 71])})
            }
            "file" => json!({"size": BOOK.len(), "handle": 3}),
            "position" if input["book"] == "100" => json!({"section": 2, "anchor": "p4", "updatedAt": "2024-05-01"}),
            "position" => Value::Null,
            _ => return Err("unknown upstream operation".into()),
        };
        Ok(answer.to_string())
    }

    fn read(&self, handle: i32, max: u32) -> Result<Vec<u8>, String> {
        assert_eq!(handle, 3);
        let mut at = self.read_at.borrow_mut();
        // Small reads, so the book arrives in pieces.
        let end = (*at + 16.min(max as usize)).min(BOOK.len());
        let chunk = BOOK[*at..end].to_vec();
        *at = end;
        Ok(chunk)
    }

    fn sink(&self, bytes: &[u8]) -> Result<(), String> {
        self.sunk.borrow_mut().extend_from_slice(bytes);
        Ok(())
    }
}

fn provider() -> Provider<StandIn> {
    Provider::new(StandIn::default())
}

#[test]
fn failures_are_the_contracts_codes_and_carry_no_credential() {
    assert_eq!(provider().account("nobody").unwrap_err(), KEY_REJECTED);
    let offline = Provider::new(StandIn {
        offline: true,
        ..StandIn::default()
    });
    let failure = offline.account(ADA).unwrap_err();
    assert_eq!(failure, UNAVAILABLE);
    assert!(!failure.contains(ADA));
    let broken = Provider::new(StandIn {
        broken: true,
        ..StandIn::default()
    });
    assert_eq!(broken.libraries(ADA).unwrap_err(), CONTRACT);
    assert_eq!(provider().series_detail(BEN, "11").unwrap_err(), NOT_FOUND);
    assert_eq!(provider().content(BEN, "100", 1_000).unwrap_err(), DOWNLOAD_DENIED);
    assert_eq!(provider().content(BEN, "110", 1_000).unwrap_err(), BOOK_NOT_FOUND);
    assert_eq!(provider().progress(ADA, "999").unwrap_err(), NOT_FOUND);
    assert_eq!(provider().cover(ADA, "10", Some("110")).unwrap_err(), NOT_FOUND);
}

#[test]
fn only_an_administrator_learns_which_library_this_is() {
    let ada = provider().installation(ADA).unwrap();
    assert_eq!(
        (ada.install_id.as_deref(), ada.administrator),
        (Some("install-5eef5000"), true)
    );
    let ben = provider().installation(BEN).unwrap();
    assert_eq!((ben.install_id, ben.version.as_str()), (None, "0.8.4"));
    let limit = provider().account(BEN).unwrap().age_limit.unwrap();
    assert_eq!((limit.rating, limit.include_unrated), (12, true));
}

#[test]
fn listings_page_and_filter_as_the_contract_says() {
    let first = provider().catalog(ADA, 1, 1).unwrap();
    assert_eq!((first.rows.len(), first.has_more), (1, true));
    let row = &first.rows[0];
    assert_eq!(
        (row.id.as_str(), row.word_count, row.pages, row.pages_read),
        ("10", 150_000, 500, 1)
    );
    assert!(!provider().catalog(ADA, 2, 1).unwrap().has_more);

    let newest = provider().series_page(ADA, 1, 10, None).unwrap();
    assert_eq!(
        newest.rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        ["11", "10"]
    );
    assert_eq!(newest.total, Some(2));
    let by = provider()
        .series_page(ADA, 1, 10, Some(&SeriesFilter::Author("8".into())))
        .unwrap();
    assert_eq!(by.rows.len(), 1);
    let collected = provider()
        .series_page(BEN, 1, 10, Some(&SeriesFilter::Collection("c1".into())))
        .unwrap();
    assert_eq!(collected.rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["10"]);
    assert_eq!(provider().collections(BEN).unwrap()[0].item_count, Some(1));

    let books = provider().books(ADA, "10").unwrap();
    assert_eq!(
        (books[0].pages_read, books[1].pages_read, books[1].isbn.clone()),
        (1, 0, None)
    );
    assert_eq!(provider().series_metadata(ADA, "10").unwrap().release_year, Some(1987));
    assert_eq!(provider().series_metadata(ADA, "11").unwrap().release_year, None);
    assert!(provider().search("not even checked", "  ").unwrap().is_empty());
    assert_eq!(provider().search(ADA, "BO PLACE").unwrap()[0].id, "11");
    assert_eq!(provider().authors(ADA).unwrap().len(), 2);
}

#[test]
fn a_book_streams_to_the_sink_with_a_receipt_for_exactly_its_bytes() {
    let provider = provider();
    let receipt = provider.content(ADA, "100", 1_000).unwrap();
    assert_eq!(receipt.bytes, BOOK.len() as i64);
    assert_eq!(receipt.sha256, sha256::hex(BOOK));
    assert_eq!(receipt.declared_bytes, Some(BOOK.len() as i64));
    assert_eq!(provider_sunk(&provider), BOOK);
    assert_eq!(self::provider().content(ADA, "100", 10).unwrap_err(), TOO_LARGE);
    let cover = self::provider().cover(ADA, "10", Some("101")).unwrap();
    assert_eq!(
        (cover.type_.as_str(), cover.bytes),
        ("image/png", vec![137, 80, 78, 71])
    );
    let progress = self::provider().progress(ADA, "100").unwrap().unwrap();
    assert_eq!((progress.section, progress.anchor.as_deref()), (Some(2), Some("p4")));
    assert!(self::provider().progress(ADA, "101").unwrap().is_none());
}

fn provider_sunk(provider: &Provider<StandIn>) -> Vec<u8> {
    provider.upstream().sunk.borrow().clone()
}
