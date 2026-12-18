//! A plugin written with the SDK, driven through the test host as the server would drive the component.

use std::cell::Cell;

use serde_json::json;
use wordperch_plugin::test_host::{CallError, Logged, Recorded, Sent, TestHost};
use wordperch_plugin::{
    Access, BookFacts, BookQuery, Caller, Contributions, HttpError, MetadataCandidate, Method, Plugin, Request,
    Response, Router, ViewAction, ViewNode, ViewRequest, ViewSlot, clock, http, library, log, reader_storage, settings,
    storage,
};

const MANIFEST: &str = r#"{"id":"sample.counter","name":"Counter","version":"1.0.0","api":2,
    "permissions":["storage","library:read","network:catalog.example.org"],
    "settings":[{"key":"greeting","label":"Greeting"}]}"#;

/// Counts greetings in storage, keeps each reader's favourite in reader storage, looks books up in a catalogue and
/// remembers, per instance, how often it was asked.
#[derive(Default)]
struct Counter {
    asked: Cell<u32>,
}

impl Counter {
    fn routes() -> Router<Self> {
        Router::new()
            .get("hello/{name}", Access::Reader, Self::hello)
            .put("favourite", Access::Reader, Self::favourite)
            .get("asked", Access::Reader, |counter, _| {
                Ok(Response::ok(&counter.asked.get()))
            })
            .delete("everything", Access::Owner, |_, _| Ok(Response::empty(204)))
            .get("broken", Access::Reader, |_, _| Err("it broke".into()))
    }

    fn hello(&self, request: &Request) -> Result<Response, String> {
        self.asked.set(self.asked.get() + 1);
        let calls = storage::get("calls").map_or(0, |c| c.parse::<u32>().unwrap()) + 1;
        storage::put("calls", &calls.to_string())?;
        let greeting = settings::get("greeting").unwrap_or_else(|| "Hello".into());
        let name = request.param("name").unwrap_or_default();
        let name = if request.query_value("loud") == Some("true") {
            name.to_uppercase()
        } else {
            name.to_owned()
        };
        Ok(Response::ok(
            &json!({ "greeting": format!("{greeting}, {name}"), "calls": calls, "at": clock::now_seconds() }),
        ))
    }

    fn favourite(&self, request: &Request) -> Result<Response, String> {
        #[derive(serde::Deserialize)]
        struct Body {
            book: String,
        }
        let body: Body = request.json()?;
        reader_storage::put("favourite", &body.book)?;
        Ok(Response::ok(&reader_storage::keys("")?))
    }
}

impl Plugin for Counter {
    fn start(&self) -> Result<Contributions, String> {
        log::info("counter started");
        Ok(Contributions::default()
            .routes(&Self::routes())
            .view("calls", ViewSlot::Home, Access::Reader, &["reset"])
            .metadata_source("catalog", "Catalog")
            .schedule("tidy", 60))
    }

    fn handle(&self, request: Request) -> Result<Response, String> {
        Self::routes().handle(self, request)
    }

    fn render(&self, _view: &str, request: ViewRequest) -> Result<Option<ViewNode>, String> {
        let calls = storage::get("calls").unwrap_or_else(|| "0".into());
        let title = request.book_id.as_deref().and_then(library::book).map(|b| b.title);
        let mut children = vec![ViewNode::row("Greetings", calls), ViewNode::action("Reset", "reset")];
        children.extend(title.map(ViewNode::text));
        Ok(Some(ViewNode::section("Counter", children)))
    }

    fn act(&self, _view: &str, action: ViewAction) -> Result<Option<ViewNode>, String> {
        storage::delete("calls");
        Ok(Some(
            ViewNode::action("Again", &action.action).with_accessibility_label(""),
        ))
    }

    fn lookup(&self, _source: &str, query: BookQuery) -> Result<Vec<MetadataCandidate>, String> {
        let url = format!("https://catalog.example.org/search?title={}", query.title);
        let answer = http::get(&url, &[("Accept", "application/json")]).map_err(|e| format!("{e:?}"))?;
        let found: serde_json::Value = answer.json()?;
        Ok(vec![MetadataCandidate {
            reference: format!("catalog:{}", found["key"].as_str().unwrap_or_default()),
            title: found["title"].as_str().map(str::to_owned),
            authors: Vec::new(),
            description: None,
            first_published_year: None,
            subjects: Vec::new(),
            isbn13: None,
            page_count: None,
            link: None,
        }])
    }

    fn tick(&self, _schedule: &str) -> Result<(), String> {
        reader_storage::get("favourite").map(|_| ())
    }
}

fn host() -> TestHost<Counter> {
    TestHost::new(MANIFEST).with_setting("greeting", "Hi")
}

#[test]
fn endpoints_run_as_the_server_routes_them() {
    let host = host();
    let ada = host
        .call(&Caller::reader("r1"), Method::Get, "hello/ada?loud=true")
        .unwrap();
    assert_eq!(ada.status, 200);
    assert_eq!(
        ada.body.as_deref(),
        Some(r#"{"greeting":"Hi, ADA","calls":1,"at":1700000000}"#)
    );
    host.set_clock(5);
    let owner = host.call(&Caller::owner(), Method::Get, "hello/bo").unwrap();
    assert_eq!(owner.body.as_deref(), Some(r#"{"greeting":"Hi, bo","calls":2,"at":5}"#));
    assert_eq!(host.storage()["calls"], "2");
    assert_eq!(
        host.call(&Caller::reader("r1"), Method::Get, "nothing"),
        Err(CallError::NotFound)
    );
    assert_eq!(
        host.call(&Caller::reader("r1"), Method::Post, "hello/ada"),
        Err(CallError::NotFound)
    );
    assert_eq!(
        host.call(&Caller::reader("r1"), Method::Delete, "everything"),
        Err(CallError::OwnerRequired)
    );
    assert_eq!(
        host.call(&Caller::owner(), Method::Delete, "everything")
            .unwrap()
            .status,
        204
    );
    assert_eq!(
        host.call(&Caller::owner(), Method::Get, "broken"),
        Err(CallError::Failed("it broke".into()))
    );
    // Every instance started once, and only the plugin's own logged before anything else ran.
    assert_eq!(
        host.logs(),
        [
            Logged::Info("counter started".into()),
            Logged::Info("counter started".into())
        ]
    );
}

#[test]
fn each_caller_has_its_own_instance_and_reader_rows() {
    let host = host();
    for reader in ["r1", "r1", "r2"] {
        host.call(&Caller::reader(reader), Method::Get, "hello/x").unwrap();
    }
    let asked = |reader: &str| {
        host.call(&Caller::reader(reader), Method::Get, "asked")
            .unwrap()
            .body
            .unwrap()
    };
    assert_eq!(
        (asked("r1"), asked("r2"), asked("r3")),
        ("2".into(), "1".into(), "0".into())
    );
    let body = r#"{"book":"b1"}"#;
    let keys = host
        .call_with_body(&Caller::reader("r2"), Method::Put, "favourite", Some(body))
        .unwrap();
    assert_eq!(keys.body.as_deref(), Some(r#"["favourite"]"#));
    host.call_with_body(&Caller::owner(), Method::Put, "favourite", Some(r#"{"book":"b2"}"#))
        .unwrap();
    let rows: Vec<(String, String)> = host
        .storage()
        .into_iter()
        .filter(|(k, _)| k.starts_with("reader/"))
        .collect();
    assert_eq!(
        rows,
        [
            ("reader/owner/favourite".into(), "b2".into()),
            ("reader/r2/favourite".into(), "b1".into())
        ]
    );
    let bad = host
        .call_with_body(&Caller::reader("r2"), Method::Put, "favourite", Some("{}"))
        .unwrap_err();
    assert!(matches!(bad, CallError::Failed(reason) if reason.starts_with("the body isn't what this endpoint takes")));
    assert_eq!(
        host.tick("tidy"),
        Err("This call has no reader, so it has no reader storage.".into())
    );
    host.restart();
    assert_eq!(asked("r1"), "0");
}

#[test]
fn views_are_checked_with_their_declared_actions() {
    let host = TestHost::<Counter>::new(MANIFEST).with_book(BookFacts {
        id: "b1".into(),
        title: "Middlemarch".into(),
        authors: vec!["George Eliot".into()],
    });
    let request = ViewRequest::new(Caller::reader("r1")).with_book("b1", None);
    let tree = host.render("calls", request.clone()).unwrap().unwrap();
    assert_eq!(
        tree.to_json(),
        r#"{"type":"section","title":"Counter","children":[{"type":"row","label":"Greetings","value":"0"},{"type":"action","label":"Reset","action":"reset","style":"SECONDARY","accessibilityLabel":null},{"type":"text","text":"Middlemarch","style":"BODY"}],"footnote":null}"#
    );
    assert!(host.problems("calls", &tree).is_empty());
    let after = host
        .act("calls", ViewAction::new("reset", request).with_on(true))
        .unwrap()
        .unwrap();
    assert_eq!(host.problems("calls", &after), ["an accessibility label is blank"]);
}

#[test]
fn http_follows_the_servers_rules_and_only_recorded_answers() {
    let url = "https://catalog.example.org/search?title=Emma";
    let host = host().with_answer(Recorded::get(url, 200, r#"{"key":"E1","title":"Emma"}"#));
    let query = BookQuery {
        title: "Emma".into(),
        authors: Vec::new(),
        isbn: None,
        language: None,
    };
    let found = host.lookup("catalog", query).unwrap();
    assert_eq!(
        (found[0].reference.as_str(), found[0].title.as_deref()),
        ("catalog:E1", Some("Emma"))
    );
    let sent = Sent {
        method: "GET",
        url: url.into(),
        headers: vec![
            ("Accept".into(), "application/json".into()),
            ("User-Agent".into(), "WordPerch-plugin/sample.counter".into()),
        ],
        body: None,
    };
    assert_eq!(host.sent(), [sent]);
    let refused = |url: &str| host.run(None, || http::get(url, &[])).unwrap_err();
    assert_eq!(
        refused("http://catalog.example.org/"),
        HttpError::Refused("Plugins may only use https.".into())
    );
    assert_eq!(
        refused("https://me:pw@catalog.example.org/"),
        HttpError::Refused("Addresses may not carry credentials.".into())
    );
    assert_eq!(
        refused("https://example.org/"),
        HttpError::Refused("The owner has not granted 'network:example.org'.".into())
    );
    assert_eq!(
        refused("catalog.example.org"),
        HttpError::Refused("The address is not a valid URL.".into())
    );
    let agent = host.run(None, || {
        http::get("https://catalog.example.org/", &[("user-agent", "mine")])
    });
    assert_eq!(
        agent.unwrap_err(),
        HttpError::Refused("The server sets user-agent itself.".into())
    );
    host.record(Recorded::get_fails(
        "https://catalog.example.org/slow",
        HttpError::Timeout,
    ));
    assert_eq!(refused("https://catalog.example.org/slow"), HttpError::Timeout);
}

#[test]
#[should_panic(expected = "no recorded answer for GET https://catalog.example.org/x")]
fn an_unrecorded_request_fails_the_test() {
    host()
        .run(None, || http::get("https://catalog.example.org/x", &[]))
        .ok();
}

#[derive(Default)]
struct Greedy;

impl Plugin for Greedy {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default()
            .hook("recorder", "Recorder", &["highlight.created"])
            .hook("recorder", "Again", &["book.read"])
            .view("Bad View", ViewSlot::Reader, Access::Owner, &[])
            .endpoint(Method::Get, "a/{b1}", Access::Reader)
            .endpoint(Method::Get, "x", Access::Reader)
            .endpoint(Method::Get, "x", Access::Owner)
            .metadata_source("m", "M")
            .schedule("never", 0))
    }
}

#[test]
fn contributions_are_checked_as_the_server_checks_them() {
    let host = TestHost::<Greedy>::new(r#"{"id":"sample.greedy","name":"Greedy","version":"1.0.0","api":2}"#);
    assert_eq!(
        host.start(),
        Err([
            "A metadata source needs the library:read permission.",
            "A hook needs the events:highlight.created permission.",
            "A hook takes known events only.",
            "A hook needs the events:book.read permission.",
            "The hook recorder is already registered.",
            "A view's id is 1 to 40 lowercase letters, digits and dashes.",
            "Endpoint paths are lowercase segments, with {name} placeholders.",
            "The endpoint GET x is already registered.",
            "Scheduled tasks run at most once a second.",
        ]
        .join(" "))
    );
}

#[derive(Default)]
struct Bare;

impl Plugin for Bare {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }
}

#[test]
fn what_a_plugin_doesnt_write_has_empty_answers() {
    let host = TestHost::<Bare>::new(r#"{"id":"sample.bare","name":"Bare","version":"1.0.0","api":2}"#);
    assert_eq!(host.start(), Ok(Contributions::default()));
    let request = Request::new(Method::Get, "x", Caller::owner());
    assert_eq!(host.handle(request), Err("no handler for GET x".into()));
    assert_eq!(host.render("v", ViewRequest::new(Caller::owner())), Ok(None));
    assert_eq!(host.tick("t"), Ok(()));
    assert!(!host.assistant_ready("a"));
    let query = BookQuery {
        title: String::new(),
        authors: Vec::new(),
        isbn: None,
        language: None,
    };
    assert_eq!(host.lookup("m", query), Ok(Vec::new()));
}

#[test]
#[should_panic(expected = "storage: The owner has not granted 'storage'.")]
fn an_ungranted_import_stops_the_plugin() {
    let host = TestHost::<Bare>::new(r#"{"id":"sample.bare","name":"Bare","version":"1.0.0","api":2}"#);
    host.run(None, || storage::get("x"));
}
