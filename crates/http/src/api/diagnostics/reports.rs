use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::Response;
use wordperch_accounts_api::devices::Devices as _;
use wordperch_contract::types as t;
use wordperch_library_api::events::Events as _;
use wordperch_signals::device::{self, App, Did, Happened, Reported, Stack, Trouble};
use wordperch_signals::record::{self, Record, Reporter};
use wordperch_signals::trace::{SpanId, TraceId};
use wordperch_signals::{Development, Label, Name, development, hub};
use wordperch_store::Error;
use wordperch_telemetry_api::{Records as _, Taken};

use super::super::account::{Call, Stop, ok, token};
use super::super::signed_in::{sent_origin, session_token};
use super::super::support::error;
use super::super::{Api, limit};
use super::{routes, unreadable, who};
use crate::Services;

const BODY: usize = 256 * 1024;
const ENTRIES: usize = 200;
const TEXT: usize = 16 * 1024;
const OLDEST: i64 = 14 * 24 * 60 * 60 * 1000;

fn refused() -> Stop {
    Stop::Reply(error(StatusCode::BAD_REQUEST, "invalid_device_report"))
}

struct Reading<'a> {
    names: &'a routes::Names,
    reporter: Reporter,
    app: App,
    now: i64,
    development: Option<Development>,
}

fn count(value: Option<i64>) -> Option<u32> {
    u32::try_from(value?).ok()
}

fn length(value: Option<i64>) -> Option<Duration> {
    count(value).map(|ms| Duration::from_millis(ms.into()))
}

fn numbers_fit(entry: &t::DeviceReport) -> bool {
    [
        entry.duration_ms,
        entry.shown,
        entry.slow,
        entry.frozen,
        entry.longest_ms,
        entry.status,
        entry.connect_ms,
        entry.first_sound_ms,
        entry.dropouts,
        entry.route_changes,
    ]
    .into_iter()
    .flatten()
    .all(|value| u32::try_from(value).is_ok())
        && entry.status.is_none_or(|status| (100..600).contains(&status))
}

fn trouble(entry: &t::DeviceReport, what: Trouble) -> Option<Happened> {
    let stack = Stack::parse(entry.stack.as_deref().unwrap_or_default());
    if entry.error_type.is_none() && entry.stack.is_none() {
        return None;
    }
    Some(Happened::Trouble {
        what,
        error: device::error_type(entry.error_type.as_deref().unwrap_or("other")),
        stack,
        took: length(entry.duration_ms),
    })
}

fn happened(names: &routes::Names, entry: &t::DeviceReport) -> Option<Happened> {
    use t::DeviceReportKind as Kind;
    match entry.kind {
        Kind::Error => trouble(entry, Trouble::Error),
        Kind::Crash => trouble(entry, Trouble::Crash),
        Kind::Hang => trouble(entry, Trouble::Hang),
        Kind::MemoryStop => Some(Happened::Trouble {
            what: Trouble::MemoryStop,
            error: device::error_type("LOW_MEMORY"),
            stack: Stack::default(),
            took: None,
        }),
        Kind::Frames => Some(Happened::Frames {
            shown: count(entry.shown)?,
            slow: count(entry.slow)?,
            frozen: count(entry.frozen)?,
            longest: length(entry.longest_ms)?,
        }),
        Kind::Request => Some(Happened::Request {
            route: names.template(entry.route.as_deref()?),
            status: entry.status.and_then(|status| u16::try_from(status).ok()),
            took: length(entry.duration_ms)?,
        }),
        Kind::Start => Some(Happened::Started {
            took: length(entry.duration_ms)?,
        }),
        Kind::BookOpen => Some(Happened::Opened {
            took: length(entry.duration_ms)?,
        }),
        Kind::Voice => Some(Happened::Voice {
            connected: length(entry.connect_ms),
            first_sound: length(entry.first_sound_ms),
            dropouts: count(entry.dropouts).unwrap_or_default(),
            route_changes: count(entry.route_changes).unwrap_or_default(),
        }),
        Kind::Action => None,
    }
}

const fn action(kind: t::DeviceActionKind) -> Label {
    Label::new(match kind {
        t::DeviceActionKind::Opened => "opened",
        t::DeviceActionKind::Closed => "closed",
        t::DeviceActionKind::Tapped => "tapped",
        t::DeviceActionKind::Requested => "requested",
        t::DeviceActionKind::Searched => "searched",
        t::DeviceActionKind::Spoke => "spoke",
    })
}

impl Reading<'_> {
    fn read(&self, entry: &t::DeviceReport, out: &mut Vec<Record>) -> Option<()> {
        let long = |text: &Option<String>, most: usize| text.as_ref().is_some_and(|text| text.len() > most);
        if entry.at < 0
            || !numbers_fit(entry)
            || long(&entry.text, TEXT)
            || long(&entry.target, 80)
            || long(&entry.book, 64)
            || entry.stack.as_ref().is_some_and(|stack| stack.len() > device::FRAMES)
        {
            return None;
        }
        let trace = match &entry.trace {
            None => None,
            Some(text) => Some(TraceId::parse(text)?),
        };
        let span = match &entry.span {
            None => None,
            Some(text) => Some(SpanId::parse(text)?),
        };
        let at = entry.at.clamp(self.now - OLDEST, self.now);
        let screen = entry.screen.as_deref().map(device::screen);
        if entry.kind == t::DeviceReportKind::Action {
            let action = action(entry.action?);
            if let Some(development) = &self.development {
                out.push(
                    Did {
                        development,
                        from: self.reporter.clone(),
                        at,
                        trace,
                        span,
                        action,
                        screen,
                        target: entry.target.as_deref(),
                        book: entry.book.as_deref(),
                        text: entry.text.as_deref(),
                    }
                    .into(),
                );
            }
            return Some(());
        }
        let reported = Reported {
            from: self.reporter.clone(),
            app: self.app.clone(),
            at,
            trace,
            span,
            screen,
            happened: happened(self.names, entry)?,
        };
        if let Some(development) = &self.development
            && let Some(text) = entry.text.as_deref()
        {
            out.push(reported.told(development, text));
        }
        out.push(reported.into());
        Some(())
    }
}

fn app(sent: &t::DeviceReportApp) -> App {
    let name = |text: &Option<String>| Name::of(text.as_deref().unwrap_or("unknown"));
    App {
        platform: device::platform(&sent.platform),
        version: Name::of(&sent.version),
        system: name(&sent.system),
        model: Name::model(sent.model.as_deref().unwrap_or("unknown")),
    }
}

async fn reporter<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Reporter, Stop> {
    sent_origin(api, parts)?;
    let token = if display {
        token(api, parts, true)
            .await?
            .ok_or(Stop::Fail(Error::Failure("sign_in_required")))?
            .to_string()
    } else {
        session_token::<S>(parts)?
    };
    let grant = who(api, token, display).await?;
    let digest = grant.digest;
    let device = api
        .db(move |store| store.read(|db| S::AccountsDevices::id_of(db, &digest)))
        .await?;
    Ok(Reporter {
        reader: grant.id.into(),
        device: device.unwrap_or_else(|| "unknown".to_owned()).into(),
    })
}

async fn hidden<S: Services>(
    api: &Arc<Api<S>>,
    reading: &Reading<'_>,
    entries: &[t::DeviceReport],
) -> Result<HashSet<String>, Stop> {
    let books: HashSet<String> = entries.iter().filter_map(|entry| entry.book.clone()).collect();
    if reading.development.is_none() || books.is_empty() {
        return Ok(HashSet::new());
    }
    let reader = reading.reporter.reader.to_string();
    let found = api.db(move |store| {
        store.read(|db| {
            let checked = books.into_iter().map(|book| {
                let private = S::LibraryEvents::private_book(db, &reader, &book)?;
                Ok::<_, Error>(private.then_some(book))
            });
            checked.filter_map(Result::transpose).collect()
        })
    });
    Ok(found.await?)
}

pub(super) async fn take<S: Services>(api: &Arc<Api<S>>, call: &mut Call, display: bool) -> Result<Response, Stop> {
    let from = reporter(api, &call.parts, display).await?;
    if let limit::Spend::Refused(reply) = api.diagnostics.spend(&format!("{}/{}", from.reader, from.device)) {
        return Err(Stop::Reply(reply));
    }
    let sent: t::DeviceReports = call.json(BODY, "invalid_device_report").await?;
    let named =
        (8..=64).contains(&sent.batch.len()) && sent.batch.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if !named || sent.entries.len() > ENTRIES {
        return Err(refused());
    }
    let reading = Reading {
        names: &api.diagnostics.names,
        app: app(&sent.app),
        now: record::now(),
        development: development(&from.reader),
        reporter: from,
    };
    let hidden = hidden(api, &reading, &sent.entries).await?;
    let mut found = Vec::new();
    for entry in &sent.entries {
        let about = entry.book.as_ref();
        let told = if about.is_some_and(|book| hidden.contains(book)) {
            &mut Vec::new()
        } else {
            &mut found
        };
        reading.read(entry, told).ok_or_else(refused)?;
    }
    let entries = u32::try_from(sent.entries.len()).unwrap_or(u32::MAX);
    let device = format!("{}/{}", reading.reporter.reader, reading.reporter.device);
    let (handle, now) = (Arc::clone(api), reading.now);
    let taken = api
        .db(move |_| {
            handle
                .records()?
                .take(&device, &sent.batch, entries, now)
                .map_err(|error| unreadable(&error))
        })
        .await?;
    if taken == Taken::New {
        found.into_iter().for_each(hub::send);
    }
    Ok(ok(&t::DeviceReportsTaken {
        recorded: matches!(taken, Taken::New | Taken::Again),
        development: reading.development.is_some(),
    }))
}
