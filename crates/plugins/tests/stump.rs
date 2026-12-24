#![expect(clippy::expect_used, reason = "tests fail by panicking")]

use serde_json::{Value, json};
use std::io::Read;
use std::sync::Arc;
use wasmtime::component::Component;
use wordperch_library_provider_api::{LibraryFailure, LibraryProvider, PageRequest};
use wordperch_plugins::library_provider::{Refused, Upstream, WasmLibraryProvider};

struct Release(&'static str);

impl Upstream for Release {
    fn ask(&self, op: &str, input: &Value) -> Result<Value, Refused> {
        assert_eq!(op, "lookup");
        assert_eq!(input["bearer"], true);
        assert!(!input.to_string().contains("reader-secret"));
        if input["path"] == "api/v2/version" {
            return Ok(json!({"semver":self.0}));
        }
        assert_eq!(input["path"], "api/graphql");
        let query = input
            .pointer("/body/query")
            .and_then(Value::as_str)
            .ok_or(Refused::Contract)?;
        assert!(!query.contains("mutation"));
        let vars = input.pointer("/body/variables").ok_or(Refused::Contract)?;
        let response = if query.starts_with("{me{") {
            json!({"me":{"id":"admin","isServerOwner":true,"isLocked":false,"username":"Owner","createdAt":"2026-04-01"}})
        } else if query.starts_with("query Position") {
            assert_eq!(vars["id"], "medium");
            json!({"mediaById":{"id":"medium","seriesId":"series","readProgress":{"page":4,"locator":{"href":"first.xhtml","locations":{"totalProgression":0.25}}}}})
        } else if query.starts_with("query Series") {
            json!({"seriesById":{"id":"series","name":"Winter","libraryId":"collection","metadata":{"writers":["River"],"year":2005}}})
        } else if query.starts_with("query Books") {
            assert_eq!(vars["page"], 2);
            assert_eq!(vars["size"], 1);
            json!({"series":{"nodes":[{"id":"series","name":"Winter","libraryId":"collection","createdAt":"2026-01-01"}],"pageInfo":{"totalPages":3,"totalItems":3}}})
        } else if query.starts_with("query Media") {
            json!({"media":{"nodes":[{"id":"medium","seriesId":vars["series"],"name":"Winter","extension":"epub","metadata":{"writers":["River"],"language":"en"},"tags":[]}],"pageInfo":{"totalPages":1,"totalItems":1}}})
        } else {
            return Err(Refused::Contract);
        };
        Ok(json!({"data":response}))
    }

    fn open(&self, _: &Value, _: &str) -> Option<Box<dyn Read + Send>> {
        None
    }
}

fn provider(version: &'static str) -> WasmLibraryProvider {
    let engine = wordperch_plugins::engine::ticking().expect("an engine");
    let package = include_bytes!("../../../plugins/stump/wordperch-stump.wasm");
    let component = Component::new(&engine, package).expect("a component");
    WasmLibraryProvider::new(engine, &component, Arc::new(Release(version))).expect("load provider")
}

#[tokio::test]
async fn rejects_untested_servers_and_unavailable_features() {
    let service = provider("0.2.0");
    assert_eq!(
        service.installation("reader-secret").await,
        Err(LibraryFailure::VERSION)
    );
    assert_eq!(service.capabilities(), &[]);
    assert_eq!(
        service.collections("reader-secret").await,
        Err(LibraryFailure::UNSUPPORTED)
    );
    assert_eq!(
        service.reading_lists("reader-secret").await,
        Err(LibraryFailure::UNSUPPORTED)
    );
}

#[tokio::test]
async fn reads_the_locator_metadata_and_page_without_mutating_the_source() {
    let service = provider("0.1.16");
    let link = "reader-secret";
    let install = service.installation(link).await.expect("installation");
    assert_eq!(install.install_id.as_deref(), Some("admin"));
    let page = service
        .catalog(link, PageRequest::new(2, 1).expect("page"))
        .await
        .expect("catalog");
    assert!(page.has_more);
    assert_eq!(page.rows[0].section, "collection");
    let series = service.series_metadata(link, "series").await.expect("metadata");
    assert_eq!(series.writers, ["River"]);
    assert_eq!(series.release_year, Some(2005));
    let books = service.books(link, "series").await.expect("books");
    assert_eq!(books[0].writers[0].name.as_deref(), Some("River"));
    let position = service
        .progress(link, "medium")
        .await
        .expect("position")
        .expect("present");
    assert_eq!(position.fraction, Some(0.25));
    assert_eq!(position.anchor.as_deref(), Some("first.xhtml"));
    assert_eq!(
        service.write_progress(link, "medium", &position).await,
        Err(LibraryFailure::UNSUPPORTED)
    );
}
