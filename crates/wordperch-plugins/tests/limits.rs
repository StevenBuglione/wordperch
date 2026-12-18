//! What a running plugin can reach and how it is held in (Kotlin's `PluginBoundaryTest`, `HookPluginTest` and
//! `WasmLimitsTest`, ported): storage and a reader's own storage in Kotlin's rows, HTTP only through the recorded seam
//! under the host's rules, the library as the caller sees it, ungranted imports trapping, hooks, a deadline whatever
//! the guest does (a spin, a host call that blocks), fuel, memory, a trap leaving other readers' instances alone, and
//! the instance pool's cap and idle eviction.
#![allow(clippy::expect_used, clippy::unwrap_used, reason = "tests fail by panicking")]

mod common;

use std::time::{Duration, Instant};

use common::{ANN, LAB, Lab, ann, bob, get, get_within, lab_with, put, request};
use wordperch_plugins::bindings::exports::wordperch::plugin::hooks::{
    EventBook, EventHighlight, HookFailure, ReaderEvent,
};
use wordperch_plugins::bindings::wordperch::plugin::types::Method;
use wordperch_plugins::http::{Answer, Failure, Method as HttpMethod};
use wordperch_plugins::{CALL_TIMEOUT, CallError, Caller};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn storage_rows_are_kotlins_and_readers_keep_their_own() {
    let lab = Lab::new(|_| {});
    let running = lab.running_lab().await;
    assert_eq!(put(&running, &ann(), "store/{key}", "shared", "1").await, "200 true");
    assert_eq!(put(&running, &ann(), "mine/{key}", "depth", "deep").await, "200 true");
    assert_eq!(
        put(&running, &bob(), "mine/{key}", "depth", "shallow").await,
        "200 true"
    );
    assert_eq!(
        put(&running, &Caller::Owner, "mine/{key}", "depth", "owner's").await,
        "200 true"
    );
    assert_eq!(lab.row(LAB, "shared").as_deref(), Some("1"));
    assert_eq!(lab.row(LAB, &format!("reader/{ANN}/depth")).as_deref(), Some("deep"));
    assert_eq!(lab.row(LAB, "reader/owner/depth").as_deref(), Some("owner's"));
    assert_eq!(
        get(&running, &bob(), "mine/{key}", &[("key", "depth")], &[])
            .await
            .unwrap(),
        r#"200 "shallow""#
    );
    assert_eq!(
        get(&running, &ann(), "mine-keys", &[], &[]).await.unwrap(),
        r#"200 ["depth"]"#
    );
    assert_eq!(
        get(&running, &ann(), "keys", &[], &[("prefix", "reader/")])
            .await
            .unwrap()
            .matches("depth")
            .count(),
        3
    );
    let none = get(&running, &Caller::Plugin, "mine/{key}", &[("key", "depth")], &[])
        .await
        .unwrap();
    assert_eq!(
        none,
        r#"403 {"error":"This call has no reader, so it has no reader storage."}"#
    );
    let long = "k".repeat(201);
    assert_eq!(
        put(&running, &ann(), "store/{key}", &long, "1").await,
        r#"422 {"error":"Keys are 1 to 200 characters."}"#
    );
    let big = "v".repeat(1_000_001);
    assert_eq!(
        put(&running, &ann(), "store/{key}", "big", &big).await,
        r#"422 {"error":"Values are limited to one million characters."}"#
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn http_goes_only_through_the_seam_and_under_the_rules() {
    let lab = Lab::new(|_| {});
    let running = lab.running_lab().await;
    lab.http.answer(
        HttpMethod::Get,
        "https://upstream.example/data",
        200,
        r#"{"ok":true}"#,
        &[("content-type", "application/json")],
    );
    lab.http
        .record(HttpMethod::Get, "https://upstream.example/slow", Err(Failure::Timeout));
    lab.http.record(
        HttpMethod::Get,
        "https://upstream.example/binary",
        Ok(Answer {
            status: 200,
            body: vec![0xff, 0xfe],
            headers: Vec::new(),
        }),
    );
    let fetch = async |url: &str| get(&running, &ann(), "fetch", &[], &[("url", url)]).await.unwrap();
    assert_eq!(
        fetch("https://upstream.example/data").await,
        r#"200 {"status":200,"body":"{\"ok\":true}","headers":{"content-type":["application/json"]}}"#
    );
    assert_eq!(fetch("https://upstream.example/slow").await, r#"200 {"timeout":true}"#);
    assert_eq!(
        fetch("https://upstream.example/binary").await,
        r#"200 {"failed":"The response is not text."}"#
    );
    assert_eq!(
        fetch("https://elsewhere.example/").await,
        r#"200 {"refused":"The owner has not granted 'network:elsewhere.example'."}"#
    );
    assert_eq!(
        fetch("http://upstream.example/").await,
        r#"200 {"refused":"Plugins may only use https."}"#
    );
    assert_eq!(
        fetch("https://me:pw@upstream.example/").await,
        r#"200 {"refused":"Addresses may not carry credentials."}"#
    );
    assert_eq!(
        fetch("http://127.0.0.1:9/").await,
        r#"200 {"refused":"The owner has not granted 'network:127.0.0.1'."}"#
    );
    let sent = lab.http.sent();
    assert_eq!(sent.len(), 3, "refused requests are never sent");
    assert_eq!(
        sent[0].headers,
        [
            ("Accept".to_owned(), "application/json".to_owned()),
            ("User-Agent".to_owned(), "WordPerch-plugin/fixture.host-lab".to_owned())
        ]
    );
    assert_eq!(lab.http.unrecorded().len(), 0);
    let posted = running
        .handle(
            &ann(),
            request(
                Method::Post,
                "send",
                &[],
                &[("url", "https://upstream.example/in")],
                Some("{}"),
            ),
            CALL_TIMEOUT,
        )
        .await
        .unwrap();
    assert_eq!(
        posted.body.as_deref(),
        Some(r#"{"failed":"No answer was recorded for this request."}"#)
    );
    assert_eq!(lab.http.unrecorded(), ["Post https://upstream.example/in"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ungranted_imports_trap_and_the_library_answers_as_the_caller_sees_it() {
    let lab = Lab::new(|_| {});
    let running = lab.running_lab().await;
    let book = get(&running, &ann(), "book/{id}", &[("id", "b1")], &[]).await.unwrap();
    assert_eq!(
        book,
        r#"200 {"id":"b1","title":"A Synthetic Book","authors":["Ada Example"]}"#
    );
    assert_eq!(
        get(&running, &bob(), "book/{id}", &[("id", "b1")], &[]).await.unwrap(),
        "200 null"
    );

    let bare_id = "fixture.host-bare";
    lab.host.install(lab_with("1.0.0", bare_id, &[])).await.unwrap();
    lab.host
        .configure(bare_id, &[("mode".into(), "bare".into())])
        .await
        .unwrap();
    lab.host.approve(bare_id, &[]).await.unwrap();
    let bare = lab.host.plugin(bare_id).unwrap();
    for (path, parameters, query, permission) in [
        ("store/{key}", vec![("key", "a")], vec![], "storage"),
        ("mine/{key}", vec![("key", "a")], vec![], "storage"),
        ("book/{id}", vec![("id", "b1")], vec![], "library:read"),
        ("fetch", vec![], vec![("url", "https://upstream.example/")], "network:*"),
    ] {
        let trapped = get(&bare, &ann(), path, &parameters, &query).await.unwrap_err();
        let CallError::Failed(reason) = trapped else {
            panic!("{trapped:?}")
        };
        assert!(
            reason.contains(&format!("The owner has not granted '{permission}'.")),
            "{reason}"
        );
    }
    assert_eq!(
        get(&bare, &ann(), "count", &[], &[]).await.unwrap(),
        format!(r#"200 {{"count":1,"caller":"{ANN}"}}"#)
    );
    assert_eq!(lab.http.sent().len(), 0);
}

fn highlight(id: &str, quote: &str) -> ReaderEvent {
    ReaderEvent {
        id: id.into(),
        kind: "highlight.created".into(),
        at: 1_766_000_000,
        book: EventBook {
            id: "b1".into(),
            title: "A Synthetic Book".into(),
            authors: vec!["Ada Example".into()],
        },
        chapter: None,
        highlight: Some(EventHighlight {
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
async fn hooks_take_events_and_say_why_they_could_not() {
    let lab = Lab::new(|_| {});
    let running = lab.running_lab().await;
    let hooks = &running.contributions().hooks;
    assert_eq!((hooks.len(), hooks[0].id.as_str()), (1, "recorder"));
    let delivered = running
        .deliver(&ann(), "recorder", &highlight("e1", "A line"), CALL_TIMEOUT)
        .await;
    assert!(matches!(delivered, Ok(Ok(()))));
    assert_eq!(lab.row(LAB, "event/e1").as_deref(), Some("recorder highlight.created"));
    let busy = running
        .deliver(&ann(), "recorder", &highlight("e2", "busy"), CALL_TIMEOUT)
        .await;
    let Ok(Err(HookFailure {
        message,
        retry,
        retry_after_seconds,
    })) = busy
    else {
        panic!("delivered")
    };
    assert_eq!((message.as_str(), retry, retry_after_seconds), ("busy", true, Some(30)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_deadline_stops_a_spinning_guest_and_a_blocked_host_call() {
    let lab = Lab::new(|_| {});
    let running = lab.running_lab().await;
    let limit = Duration::from_millis(300);
    let started = Instant::now();
    assert_eq!(
        get_within(&running, &ann(), "spin", &[], &[], limit).await,
        Err(CallError::Timeout)
    );
    assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
    let started = Instant::now();
    let blocked = get_within(&running, &ann(), "sleep", &[], &[("ms", "10000")], limit).await;
    assert_eq!(blocked, Err(CallError::Timeout));
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "R7: the host call is under the deadline too"
    );
    let fresh = get(&running, &ann(), "count", &[], &[]).await.unwrap();
    assert!(
        fresh.starts_with(r#"200 {"count":1,"#),
        "the next call gets a fresh instance: {fresh}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fuel_caps_cpu_and_memory_is_capped_whatever_the_guest_asks() {
    let lab = Lab::new(|options| options.limits.fuel = 200_000_000);
    let running = lab.running_lab().await;
    let started = Instant::now();
    assert_eq!(
        get(&running, &ann(), "spin", &[], &[]).await,
        Err(CallError::Timeout),
        "out of fuel"
    );
    assert!(started.elapsed() < CALL_TIMEOUT / 2);
    assert_eq!(
        get(&running, &ann(), "grow", &[], &[("mib", "4")]).await.unwrap(),
        format!("200 {}", 4 << 20)
    );
    let hog = get(&running, &ann(), "grow", &[], &[("mib", "32")]).await;
    assert!(matches!(hog, Err(CallError::Failed(_))), "{hog:?}");
    assert!(get(&running, &ann(), "count", &[], &[]).await.is_ok());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_trap_leaves_other_readers_instances_alone() {
    let lab = Lab::new(|_| {});
    let running = lab.running_lab().await;
    let count = async |caller: &Caller| {
        let body = get(&running, caller, "count", &[], &[]).await.unwrap();
        body.split(r#""count":"#)
            .nth(1)
            .unwrap()
            .split(',')
            .next()
            .unwrap()
            .parse::<u32>()
            .unwrap()
    };
    assert_eq!(
        (count(&ann()).await, count(&ann()).await, count(&bob()).await),
        (1, 2, 1)
    );
    let trapped = get(&running, &ann(), "trap", &[], &[]).await;
    assert!(matches!(trapped, Err(CallError::Failed(_))), "{trapped:?}");
    assert_eq!((count(&ann()).await, count(&bob()).await), (1, 2));
    assert_eq!(
        running.instances(),
        [
            Caller::Reader(ANN.into()),
            Caller::Reader(common::BOB.into()),
            Caller::Plugin
        ]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn instances_are_capped_and_stopped_when_idle() {
    let lab = Lab::new(|options| {
        options.limits.instances = 3;
        options.limits.idle = Duration::from_millis(400);
    });
    let running = lab.running_lab().await;
    get(&running, &ann(), "count", &[], &[]).await.unwrap();
    get(&running, &bob(), "count", &[], &[]).await.unwrap();
    get(&running, &Caller::Owner, "count", &[], &[]).await.unwrap();
    assert_eq!(running.instances().len(), 3, "the least recently used went");
    assert!(!running.instances().contains(&Caller::Plugin));
    assert!(lab.logged().iter().any(|line| line.contains("3 instances are running")));
    tokio::time::sleep(Duration::from_millis(500)).await;
    get(&running, &ann(), "count", &[], &[]).await.unwrap();
    assert_eq!(
        running.instances(),
        [Caller::Reader(ANN.into())],
        "idle ones were stopped"
    );
}

/// Kotlin's `WasmBenchmark`, as a timing test that runs only when asked
/// (`tools/dev/cargo nextest run -p wordperch-plugins --run-ignored only`): compiling the host lab, a reader's first
/// call (an instance made and started) and a warm call, to calibrate the fuel cap against.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a timing measurement, not a check"]
async fn timings() {
    let lab = Lab::new(|_| {});
    let started = Instant::now();
    lab.host.inspect(common::fixture("host-lab")).await.unwrap();
    let compile = started.elapsed();
    let running = lab.running_lab().await;
    let started = Instant::now();
    get(&running, &ann(), "count", &[], &[]).await.unwrap();
    let first = started.elapsed();
    let started = Instant::now();
    for _ in 0..100 {
        get(&running, &ann(), "count", &[], &[]).await.unwrap();
    }
    let warm = started.elapsed() / 100;
    let spin = Lab::new(|options| options.limits.fuel = 100_000_000);
    let spinning = spin.running_lab().await;
    let started = Instant::now();
    assert_eq!(get(&spinning, &ann(), "spin", &[], &[]).await, Err(CallError::Timeout));
    let per_100m = started.elapsed();
    let report =
        format!("compile {compile:?}, first call {first:?}, warm call {warm:?}, 10^8 fuel spun in {per_100m:?}");
    #[allow(clippy::print_stderr, reason = "the measurement is the output")]
    {
        eprintln!("{report}");
    }
}
