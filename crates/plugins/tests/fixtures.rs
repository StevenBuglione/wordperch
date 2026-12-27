#![expect(clippy::expect_used, clippy::unwrap_used, reason = "tests fail by panicking")]

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use common::{Lab, fixture, get};
use wordperch_contract::types::PluginStatus;
use wordperch_notify_api::hooks::{Called, Hooks as _};
use wordperch_notify_api::targets::{Book, Event, Highlight};
use wordperch_plugins::bindings::exports::wordperch::plugin::hooks::{
    EventBook, EventHighlight, HookFailure, ReaderEvent,
};
use wordperch_plugins::bindings::exports::wordperch::plugin::views::{ViewAction, ViewRequest};
use wordperch_plugins::bindings::wordperch::plugin::types::{Access, Caller as WitCaller};
use wordperch_plugins::http::{Answer, MAX_BODY, Method};
use wordperch_plugins::{CALL_TIMEOUT, CallError, Caller, HostError, Options, RENDER_TIMEOUT, Running};
use wordperch_plugins_api::types::Access as Declared;

const GREETER: &str = "fixture.greeter";
const ADA: &str = "5eef4000-0000-4000-8000-00000000000a";
const BEA: &str = "5eef4000-0000-4000-8000-00000000000b";

fn ada() -> Caller {
    Caller::person(ADA)
}

fn bea() -> Caller {
    Caller::person(BEA)
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|p| (*p).to_owned()).collect()
}

async fn running(lab: &Lab, name: &str, id: &str, permissions: &[&str]) -> Arc<Running> {
    lab.host.install(fixture(name)).await.unwrap();
    let info = lab.host.approve(id, &strings(permissions)).await.unwrap();
    assert_eq!((info.status, info.problem), (PluginStatus::Active, None), "{name}");
    lab.host.plugin(id).expect("running")
}

fn view_request(book_id: Option<&str>, href: Option<&str>) -> ViewRequest {
    ViewRequest {
        caller: WitCaller {
            role: Access::Reader,
            reader_id: None,
        },
        book: None,
        book_id: book_id.map(str::to_owned),
        href: href.map(str::to_owned),
    }
}

async fn render(running: &Running, caller: &Caller, view: &str) -> Option<String> {
    running
        .render(caller, view, view_request(None, None), RENDER_TIMEOUT)
        .await
        .unwrap()
}

async fn act(running: &Running, caller: &Caller, view: &str, action: &str) -> Option<String> {
    let action = ViewAction {
        action: action.into(),
        request: view_request(None, None),
        on: None,
        value: None,
    };
    running.act(caller, view, action, CALL_TIMEOUT).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_greeter_greets_counts_and_keeps_its_storage_across_an_upgrade() {
    let lab = Lab::new(|_| {});
    let info = lab.host.install(fixture("greeter-v1")).await.unwrap();
    assert_eq!(
        (info.status, info.file.as_str(), info.description.as_str()),
        (
            PluginStatus::AwaitingApproval,
            "fixture.greeter.wasm",
            "A test plugin with an endpoint, a view, storage and a scheduled task."
        )
    );
    assert!(matches!(
        lab.host.approve(GREETER, &[]).await,
        Err(HostError::Invalid(_))
    ));
    let v1 = running(&lab, "greeter-v1", GREETER, &["storage"]).await;
    for calls in 1..=2 {
        assert_eq!(
            get(&v1, &ada(), "hello/{name}", &[("name", "Ada")], &[]).await.unwrap(),
            format!(r#"200 {{"greeting":"Hello, Ada","version":1,"calls":{calls}}}"#)
        );
    }
    assert_eq!(
        render(&v1, &Caller::ServerCode, "greeting").await.as_deref(),
        Some(
            r#"{"type":"section","title":"Greeter","children":[{"type":"text","text":"Hello from version 1","style":"BODY"}],"footnote":null}"#
        )
    );

    let info = lab.host.install(fixture("greeter-v2")).await.unwrap();
    assert_eq!((info.version.as_str(), info.status), ("2.0.0", PluginStatus::Active));
    let v2 = lab.host.plugin(GREETER).unwrap();
    let contributions = v2.contributions();
    assert_eq!(contributions.endpoints.len(), 1, "the endpoint only");
    assert!(contributions.views.is_empty() && contributions.schedules.is_empty());
    assert_eq!(
        get(&v2, &bea(), "hello/{name}", &[("name", "Ada")], &[]).await.unwrap(),
        r#"200 {"greeting":"Hola, Ada","version":2,"calls":3}"#,
        "version 2 carries on from version 1's count"
    );

    assert!(lab.host.uninstall(GREETER, false).await.unwrap());
    assert_eq!(lab.row(GREETER, "calls"), None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_slow_call_finishes_on_version_1_after_the_upgrade() {
    let clock = Arc::new(|| {
        let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap();
        i64::try_from(since.as_secs()).unwrap()
    });
    let lab = Lab::with_clock(clock, |_| {});
    let v1 = running(&lab, "greeter-v1", GREETER, &["storage"]).await;
    let began = Instant::now();
    let slow = {
        let v1 = Arc::clone(&v1);
        tokio::spawn(async move { get(&v1, &ada(), "slow", &[], &[]).await })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    lab.host.install(fixture("greeter-v2")).await.unwrap();
    assert!(v1.closing());
    assert_eq!(
        get(&v1, &bea(), "slow", &[], &[]).await,
        Err(CallError::Unavailable),
        "no new calls on version 1"
    );
    assert_eq!(slow.await.unwrap().unwrap(), r#"200 "finished by version 1""#);
    let waited = began.elapsed();
    assert!(
        (Duration::from_millis(900)..Duration::from_millis(2500)).contains(&waited),
        "{waited:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_greeters_schedule_ticks_until_it_is_turned_off() {
    let lab = Lab::new(|_| {});
    running(&lab, "greeter-v1", GREETER, &["storage"]).await;
    tokio::time::sleep(Duration::from_millis(2300)).await;
    let ticks: u32 = lab.row(GREETER, "ticks").unwrap().parse().unwrap();
    assert!((1..=3).contains(&ticks), "{ticks} ticks");
    let info = lab.host.set_enabled(GREETER, false).await.unwrap();
    assert_eq!(info.status, PluginStatus::Disabled);
    let stopped = lab.row(GREETER, "ticks");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(lab.row(GREETER, "ticks"), stopped);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failing_plugin_is_listed_with_the_jars_problem_and_contained() {
    let lab = Lab::new(|_| {});
    lab.host.install(fixture("broken")).await.unwrap();
    let info = lab.host.approve("fixture.broken", &[]).await.unwrap();
    let problem = "Could not start: ClassNotFoundException: wordperch.plugin.host.PluginHost";
    assert_eq!(
        (info.status, info.problem.as_deref()),
        (PluginStatus::Failed, Some(problem))
    );
    assert!(lab.host.plugin("fixture.broken").is_none());
    let listed = lab.host.reconcile().await.unwrap();
    assert_eq!(
        (listed[0].status, listed[0].problem.as_deref()),
        (PluginStatus::Failed, Some(problem))
    );
    let greeter = running(&lab, "greeter-v1", GREETER, &["storage"]).await;
    assert!(
        get(&greeter, &ada(), "hello/{name}", &[("name", "Ada")], &[])
            .await
            .is_ok()
    );
}

fn event(id: &str, kind: &str, quote: Option<&str>) -> ReaderEvent {
    ReaderEvent {
        id: id.into(),
        kind: kind.into(),
        at: 1_766_000_000,
        book: EventBook {
            id: "b1".into(),
            title: "A Synthetic Book".into(),
            authors: vec!["Ada Example".into()],
        },
        chapter: None,
        highlight: quote.map(|quote| EventHighlight {
            id: "h1".into(),
            quote: quote.into(),
            note: String::new(),
            href: "c1.xhtml".into(),
            chapter: Some(1),
        }),
        quiz: None,
        text_withheld: false,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_hook_recorder_takes_only_its_granted_events_and_retries_a_busy_one() {
    let lab = Lab::new(|_| {});
    let hooks = "fixture.hooks";
    let recorder = running(
        &lab,
        "hook-recorder",
        hooks,
        &["storage", "events:highlight.created", "events:book.finished"],
    )
    .await;
    let offered = &recorder.contributions().hooks;
    assert_eq!(offered.len(), 1, "the greedy hook is left out");
    assert_eq!(
        (
            offered[0].id.as_str(),
            offered[0].label.as_str(),
            &offered[0].events[..]
        ),
        (
            "recorder",
            "Record events",
            &strings(&["highlight.created", "book.finished"])[..]
        )
    );
    assert_eq!(lab.row(hooks, "greedy-refused").as_deref(), Some("true"));

    let deliver = async |event: &ReaderEvent| {
        let delivered = recorder
            .deliver(&Caller::Plugin, "recorder", event, None, CALL_TIMEOUT)
            .await
            .unwrap();
        delivered.map_err(
            |HookFailure {
                 message,
                 retry,
                 retry_after_seconds,
             }| (message, retry, retry_after_seconds),
        )
    };
    let busy = event("e1", "highlight.created", Some("I'm busy"));
    assert_eq!(
        deliver(&busy).await,
        Err(("The recorder is busy.".to_owned(), true, Some(5)))
    );
    assert_eq!(deliver(&busy).await, Ok(()));
    assert_eq!(deliver(&busy).await, Ok(()), "an id it has seen is ignored");
    assert_eq!(deliver(&event("e2", "book.finished", None)).await, Ok(()));
    assert_eq!(lab.row(hooks, "seen:e1").as_deref(), Some("highlight.created"));
    assert_eq!(lab.row(hooks, "seen:e2").as_deref(), Some("book.finished"));
    assert_eq!(lab.row(hooks, "count").as_deref(), Some("2"));
}

fn told(id: &str, name: Option<&str>) -> Event {
    Event {
        id: id.to_owned(),
        kind: "highlight.created".to_owned(),
        at: 1_700_000_000,
        book: Book {
            id: "b1".to_owned(),
            title: "A Synthetic Book".to_owned(),
            authors: Vec::new(),
        },
        chapter: None,
        highlight: Some(Highlight {
            id: "h1".to_owned(),
            quote: "A line".to_owned(),
            note: String::new(),
            href: "c1.xhtml".to_owned(),
            chapter: None,
            chapter_name: name.map(str::to_owned),
        }),
        quiz: None,
        text_withheld: false,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_hook_hears_the_name_of_the_chapter_and_an_older_one_notices_nothing() {
    let earlier = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/earlier/hook-recorder-2.9.wasm");
    let earlier = std::fs::read(earlier).unwrap();
    for (package, heard) in [(fixture("hook-recorder"), true), (earlier.into(), false)] {
        let lab = Lab::new(|_| {});
        let hooks = "fixture.hooks";
        lab.host.install(package).await.unwrap();
        let granted = strings(&["storage", "events:highlight.created", "events:book.finished"]);
        lab.host.approve(hooks, &granted).await.unwrap();
        for event in [told("e1", Some("Interlude")), told("e2", None)] {
            let called = lab.host.deliver(hooks, "recorder", &event).await;
            assert!(matches!(called, Called::Delivered), "{called:?}");
        }
        assert_eq!(lab.row(hooks, "seen:e1").as_deref(), Some("highlight.created"));
        assert_eq!(lab.row(hooks, "chapter:e1").as_deref(), heard.then_some("Interlude"));
        assert_eq!(
            lab.row(hooks, "chapter:e2"),
            None,
            "the last event's name isn't this one's"
        );
        assert_eq!(lab.row(hooks, "count").as_deref(), Some("2"));
    }
}

const COUNTER_0: &str = r#"{"type":"section","title":"Counter","children":[{"type":"row","label":"Count","value":"0"},{"type":"action","label":"Add one","action":"add","style":"SECONDARY","accessibilityLabel":null}],"footnote":null}"#;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_view_labs_views_answer_as_the_jars() {
    let lab = Lab::new(|_| {});
    let views = running(&lab, "view-lab", "fixture.views", &[]).await;
    let declared: Vec<_> = views
        .contributions()
        .views
        .iter()
        .map(|v| (v.id.as_str(), v.access, v.actions.clone()))
        .collect();
    assert_eq!(
        declared,
        [
            ("counter", Declared::Reader, strings(&["add", "break"])),
            ("unsafe", Declared::Reader, Vec::new()),
            ("owner", Declared::Owner, strings(&["go"])),
            ("where", Declared::Reader, Vec::new()),
        ]
    );

    assert_eq!(render(&views, &ada(), "counter").await.as_deref(), Some(COUNTER_0));
    act(&views, &ada(), "counter", "add").await;
    let added = act(&views, &ada(), "counter", "add").await.unwrap();
    assert_eq!(added, COUNTER_0.replace(r#""value":"0""#, r#""value":"2""#));
    assert_eq!(
        render(&views, &bea(), "counter").await.as_deref(),
        Some(COUNTER_0),
        "Bea's own count"
    );
    assert_eq!(
        act(&views, &ada(), "counter", "break").await.as_deref(),
        Some(r#"{"type":"action","label":"Fly","action":"fly","style":"SECONDARY","accessibilityLabel":null}"#)
    );
    assert_eq!(
        render(&views, &ada(), "unsafe").await.as_deref(),
        Some(r#"{"type":"link","label":"Plain address","url":"http://example.test/"}"#)
    );
    let for_owner = Some(r#"{"type":"text","text":"For the owner","style":"BODY"}"#);
    assert_eq!(render(&views, &Caller::ServerCode, "owner").await.as_deref(), for_owner);
    assert_eq!(
        act(&views, &Caller::ServerCode, "owner", "go").await.as_deref(),
        for_owner
    );

    let shown = views
        .render(
            &ada(),
            "where",
            view_request(Some("b1"), Some("chapter-2.xhtml")),
            RENDER_TIMEOUT,
        )
        .await
        .unwrap();
    assert_eq!(
        shown.as_deref(),
        Some(concat!(
            r#"{"type":"section","title":"Where","children":[{"type":"text","text":"title=withheld","style":"BODY"},"#,
            r#"{"type":"text","text":"book=b1 href=chapter-2.xhtml","style":"BODY"}],"footnote":null}"#
        ))
    );
}

const BOUNDARY: &str = "fixture.boundary";

async fn probe(running: &Running) -> serde_json::Value {
    let answer = get(running, &ada(), "probe/{port}", &[("port", "9")], &[])
        .await
        .unwrap();
    let body = answer.strip_prefix("200 ").expect("200");
    serde_json::from_str(body).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_boundary_lab_gets_only_what_the_owner_granted() {
    let lab = Lab::new(|_| {});
    let base = "http://127.0.0.1:9";
    lab.http.answer(Method::Get, &format!("{base}/ok"), 200, "ok", &[]);
    lab.http.answer(
        Method::Get,
        &format!("{base}/redirect"),
        302,
        "",
        &[("Location", "/ok")],
    );
    let large = Answer {
        status: 200,
        body: vec![b'x'; MAX_BODY + 1],
        headers: Vec::new(),
    };
    lab.http.record(Method::Get, &format!("{base}/large"), Ok(large));
    let boundary = running(&lab, "boundary-lab", BOUNDARY, &["network:127.0.0.1"]).await;
    assert_eq!(boundary.contributions().metadata_sources, []);
    assert_eq!(
        probe(&boundary).await,
        serde_json::json!({
            "metadata": "PermissionDenied", "storage": "PermissionDenied", "allowed": "status 200",
            "plainHttpElsewhere": "IllegalArgumentException", "unlistedHost": "PermissionDenied",
            "localhostByName": "PermissionDenied", "credentials": "IllegalArgumentException",
            "redirect": "status 302", "largeAnswer": "IllegalStateException",
            "largeRequest": "IllegalArgumentException",
        })
    );
    let sent: Vec<String> = lab.http.sent().into_iter().map(|s| s.url).collect();
    assert_eq!(
        sent,
        [
            format!("{base}/ok"),
            format!("{base}/redirect"),
            format!("{base}/large")
        ]
    );
    assert_eq!(lab.http.unrecorded(), Vec::<String>::new());
    assert_eq!(
        get(&boundary, &Caller::ServerCode, "owner", &[], &[]).await.unwrap(),
        r#"200 "for the owner""#
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn on_a_production_host_every_fixture_installs_and_the_boundary_lab_is_refused_everything() {
    let lab = Lab::new(|options| {
        let (poll, settle) = (options.poll, options.settle);
        *options = Options::default();
        options.poll = poll;
        options.settle = settle;
    });
    assert!(!lab.host.allows_loopback_http());
    for name in [
        "greeter-v1",
        "greeter-v2",
        "broken",
        "hook-recorder",
        "view-lab",
        "boundary-lab",
    ] {
        lab.host
            .inspect(fixture(name))
            .await
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    let boundary = running(&lab, "boundary-lab", BOUNDARY, &["network:127.0.0.1"]).await;
    let refused = "IllegalArgumentException";
    assert_eq!(
        probe(&boundary).await,
        serde_json::json!({
            "metadata": "PermissionDenied", "storage": "PermissionDenied", "allowed": refused,
            "plainHttpElsewhere": refused, "unlistedHost": "PermissionDenied", "localhostByName": refused,
            "credentials": refused, "redirect": refused, "largeAnswer": refused, "largeRequest": refused,
        })
    );
    assert_eq!(lab.http.sent().len(), 0, "nothing is sent");
}
