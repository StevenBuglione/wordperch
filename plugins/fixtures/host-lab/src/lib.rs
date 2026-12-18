//! The plugin host's own test plugin (#269). Each endpoint exercises one host import or one limit, so
//! `crates/wordperch-plugins/tests` can check the host without the SDK: storage, a reader's own storage, settings,
//! outbound HTTP, the library, the test-only `sleep`, a CPU spin, a memory hog, a trap and a per-instance counter.
//! It takes `highlight.created` events in its `recorder` hook. Its `mode` setting changes what `start` does: `fail`
//! fails, `greedy` adds a hook for an event it wasn't granted, `clash` repeats an endpoint, `tick` adds a schedule and
//! `bare` leaves out the hook, so a copy granted nothing can start.

wit_bindgen::generate!({
    world: "fixture",
    path: "../../wit",
});

use std::sync::atomic::{AtomicU32, Ordering};

use exports::wordperch::plugin::{assistants, endpoints, hooks, metadata, plugin, schedules, views};
use wordperch::plugin::http::HttpError;
use wordperch::plugin::types::{Access, Caller, Method};
use wordperch::plugin::{http, library, log, reader_storage, settings, storage, testing};

struct Lab;

/// Calls this instance has answered on `count`: each (plugin, caller) instance has its own.
static COUNT: AtomicU32 = AtomicU32::new(0);

const GETS: &[&str] = &[
    "store/{key}",
    "keys",
    "mine/{key}",
    "mine-keys",
    "setting/{key}",
    "fetch",
    "book/{id}",
    "spin",
    "grow",
    "sleep",
    "trap",
    "count",
];
const PUTS: &[&str] = &["store/{key}", "mine/{key}"];

fn endpoint(method: Method, path: &str) -> plugin::Endpoint {
    plugin::Endpoint {
        method,
        path: path.into(),
        access: Access::Reader,
    }
}

impl plugin::Guest for Lab {
    fn start() -> Result<plugin::Contributions, String> {
        log::info("host lab started");
        let mode = settings::get("mode").unwrap_or_default();
        if mode == "fail" {
            return Err("failed on purpose".into());
        }
        let mut endpoints: Vec<_> = GETS.iter().map(|path| endpoint(Method::Get, path)).collect();
        endpoints.extend(PUTS.iter().map(|path| endpoint(Method::Put, path)));
        endpoints.push(endpoint(Method::Post, "send"));
        if mode == "clash" {
            endpoints.push(endpoint(Method::Get, "count"));
        }
        let mut hooks = Vec::new();
        if mode != "bare" {
            hooks.push(plugin::Hook {
                id: "recorder".into(),
                label: "Record highlights".into(),
                events: vec!["highlight.created".into()],
            });
        }
        if mode == "greedy" {
            hooks.push(plugin::Hook {
                id: "greedy".into(),
                label: "Greedy".into(),
                events: vec!["book.finished".into()],
            });
        }
        let schedules = if mode == "tick" {
            vec![plugin::Schedule {
                name: "tick".into(),
                every_seconds: 1,
            }]
        } else {
            Vec::new()
        };
        Ok(plugin::Contributions {
            endpoints,
            views: Vec::new(),
            hooks,
            metadata_sources: Vec::new(),
            reading_assistants: Vec::new(),
            schedules,
        })
    }

    fn stop() {}
}

fn ok(body: String) -> Result<endpoints::Response, String> {
    Ok(endpoints::Response {
        status: 200,
        body: Some(body),
    })
}

fn refused(status: u16, reason: &str) -> Result<endpoints::Response, String> {
    Ok(endpoints::Response {
        status,
        body: Some(format!(r#"{{"error":{}}}"#, quote(reason))),
    })
}

fn param<'a>(request: &'a endpoints::Request, name: &str) -> &'a str {
    request
        .path_parameters
        .iter()
        .find(|(key, _)| key == name)
        .map_or("", |(_, value)| value.as_str())
}

fn query<'a>(request: &'a endpoints::Request, name: &str) -> &'a str {
    request
        .query
        .iter()
        .find(|(key, _)| key == name)
        .and_then(|(_, values)| values.first())
        .map_or("", String::as_str)
}

impl endpoints::Guest for Lab {
    fn handle(request: endpoints::Request) -> Result<endpoints::Response, String> {
        match (request.method, request.path.as_str()) {
            (Method::Get, "store/{key}") => ok(optional(storage::get(param(&request, "key")))),
            (Method::Put, "store/{key}") => {
                match storage::put(param(&request, "key"), request.body.as_deref().unwrap_or("")) {
                    Ok(()) => ok("true".into()),
                    Err(reason) => refused(422, &reason),
                }
            }
            (Method::Get, "keys") => ok(list(&storage::keys(query(&request, "prefix")))),
            (Method::Get, "mine/{key}") => match reader_storage::get(param(&request, "key")) {
                Ok(value) => ok(optional(value)),
                Err(reason) => refused(403, &reason),
            },
            (Method::Put, "mine/{key}") => {
                match reader_storage::put(param(&request, "key"), request.body.as_deref().unwrap_or("")) {
                    Ok(()) => ok("true".into()),
                    Err(reason) => refused(422, &reason),
                }
            }
            (Method::Get, "mine-keys") => match reader_storage::keys(query(&request, "prefix")) {
                Ok(keys) => ok(list(&keys)),
                Err(reason) => refused(403, &reason),
            },
            (Method::Get, "setting/{key}") => ok(optional(settings::get(param(&request, "key")))),
            (Method::Get, "fetch") => ok(answer(http::get(
                query(&request, "url"),
                &[("Accept".into(), "application/json".into())],
            ))),
            (Method::Post, "send") => {
                let body = request.body.as_deref().unwrap_or("");
                ok(answer(http::post(
                    query(&request, "url"),
                    body,
                    "application/json",
                    &[],
                )))
            }
            (Method::Get, "book/{id}") => ok(match library::book(param(&request, "id")) {
                Some(book) => format!(
                    r#"{{"id":{},"title":{},"authors":{}}}"#,
                    quote(&book.id),
                    quote(&book.title),
                    list(&book.authors)
                ),
                None => "null".into(),
            }),
            (Method::Get, "spin") => spin(),
            (Method::Get, "grow") => {
                let mib: usize = query(&request, "mib").parse().unwrap_or(1);
                let block = vec![1u8; mib << 20];
                ok(block.iter().map(|b| usize::from(*b)).sum::<usize>().to_string())
            }
            (Method::Get, "sleep") => {
                testing::sleep(query(&request, "ms").parse().unwrap_or(0));
                ok("true".into())
            }
            (Method::Get, "trap") => panic!("trapped on purpose"),
            (Method::Get, "count") => {
                let count = COUNT.fetch_add(1, Ordering::Relaxed) + 1;
                ok(format!(r#"{{"count":{count},"caller":{}}}"#, caller(&request.caller)))
            }
            _ => Ok(endpoints::Response {
                status: 404,
                body: None,
            }),
        }
    }
}

/// Never returns: only the host's fuel or epoch deadline stops it.
fn spin() -> ! {
    let mut n: u64 = 0;
    loop {
        n = std::hint::black_box(n.wrapping_add(1));
    }
}

fn answer(result: Result<http::HttpResult, HttpError>) -> String {
    match result {
        Ok(answer) => {
            let headers: Vec<String> = answer
                .headers
                .iter()
                .map(|(name, values)| format!("{}:{}", quote(name), list(values)))
                .collect();
            format!(
                r#"{{"status":{},"body":{},"headers":{{{}}}}}"#,
                answer.status,
                quote(&answer.body),
                headers.join(",")
            )
        }
        Err(HttpError::Refused(reason)) => format!(r#"{{"refused":{}}}"#, quote(&reason)),
        Err(HttpError::Failed(reason)) => format!(r#"{{"failed":{}}}"#, quote(&reason)),
        Err(HttpError::Timeout) => r#"{"timeout":true}"#.into(),
    }
}

fn caller(caller: &Caller) -> String {
    match (caller.role, &caller.reader_id) {
        (Access::Owner, _) => quote("owner"),
        (Access::Reader, Some(id)) => quote(id),
        (Access::Reader, None) => "null".into(),
    }
}

fn optional(value: Option<String>) -> String {
    value.map_or_else(|| "null".into(), |value| quote(&value))
}

fn list(values: &[String]) -> String {
    format!(
        "[{}]",
        values.iter().map(|value| quote(value)).collect::<Vec<_>>().join(",")
    )
}

/// A JSON string.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl hooks::Guest for Lab {
    /// Keeps each event's kind under `event/<id>`; a highlight quoting "busy" asks to be retried in 30 seconds.
    fn deliver(hook: String, event: hooks::ReaderEvent) -> Result<(), hooks::HookFailure> {
        if event
            .highlight
            .as_ref()
            .is_some_and(|highlight| highlight.quote == "busy")
        {
            return Err(hooks::HookFailure {
                message: "busy".into(),
                retry: true,
                retry_after_seconds: Some(30),
            });
        }
        storage::put(&format!("event/{}", event.id), &format!("{hook} {}", event.kind)).map_err(|message| {
            hooks::HookFailure {
                message,
                retry: false,
                retry_after_seconds: None,
            }
        })
    }
}

impl schedules::Guest for Lab {
    /// Counts its ticks in storage.
    fn tick(name: String) -> Result<(), String> {
        let ticks: u32 = storage::get(&name).and_then(|value| value.parse().ok()).unwrap_or(0);
        storage::put(&name, &(ticks + 1).to_string())
    }
}

impl views::Guest for Lab {
    fn render(_view: String, _request: views::ViewRequest) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn act(_view: String, _action: views::ViewAction) -> Result<Option<String>, String> {
        Ok(None)
    }
}

impl metadata::Guest for Lab {
    fn lookup(_source: String, _query: metadata::BookQuery) -> Result<Vec<metadata::MetadataCandidate>, String> {
        Ok(Vec::new())
    }
}

impl assistants::Guest for Lab {
    fn ready(_assistant: String) -> bool {
        false
    }

    fn study_question(_assistant: String, _passage: assistants::Passage) -> Result<assistants::Question, String> {
        Err("no assistant".into())
    }

    fn chapter_summary(
        _assistant: String,
        _passage: assistants::Passage,
        _language: String,
    ) -> Result<assistants::Summary, String> {
        Err("no assistant".into())
    }
}

export!(Lab);
