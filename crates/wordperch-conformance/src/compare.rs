//! Comparing two servers: the same scenarios on identical copies, their replies and their databases.
//!
//! Values that legitimately differ between two runs are normalised before comparing:
//! - identifiers (UUIDs, long hex ids, opaque tokens): each side numbers them in the order it first saw them, so
//!   `<id3>` is the third distinct identifier on both sides;
//! - times: keys or columns named like a time (`createdAt`, `updated_at`, `expires`, ...) with a number or an ISO
//!   date become `<time>`;
//! - the per-row random parts listed in [`RANDOM`], such as encryption nonces and token verifiers;
//! - secrets handed out in replies ([`mask_secret`]): session and invitation tokens, pairing codes and proofs, API
//!   keys, reading-app logins. Error codes (`{"code": "owner_exists"}`) are never masked;
//! - in headers ([`normalize_header`]): cookie values, rate-limit reset times, `Retry-After` seconds and the
//!   random query values of a redirect;
//! - a PDF's own reading ([`pdf_text`]): Kotlin reads a PDF as `wp-pdf-text-1` with `PDFBox`, the front door as
//!   `wp-pdf-text-2` with pdfium (#266). Only what that changes is masked, and only in the PDF scenarios
//!   (`suite::prepare::PDF`): the text version, the drawn page's bytes and its tag's version suffix, and the
//!   word boxes' four coordinates. Every text, offset, page size, status and other header is still compared, and in
//!   the database only `reading_edition.text_version` of a PDF edition is masked.
//! - a comic's drawn pages ([`comic_page`]): both servers draw the same picture at the same size, but Java's JPEG
//!   writer and the content helper's give different bytes. Only a drawn page's bytes are masked, and only in the
//!   comic scenarios (`suite::prepare::COMIC`); its status, tag and every other header are compared.
//! - a plugin's package ([`plugin_package`], #269): Kotlin installs a fixture's JAR and the front door its WebAssembly
//!   twin, so a plugin's `file` and `sha256`, the plugin API version (`api`, `pluginApi` and the "this server has 1.13."
//!   of a refusal) and Kotlin's class-loader leak list (`retainedAfterUnload`) are masked, only in the plugin scenarios
//!   (`suite::plugins::PLUGIN`), and so are an upload's two by-design refusals: the 415 code (`expected_plugin_jar`,
//!   `expected_plugin_package`) and an `invalid_plugin` reason, which comes from each package format's reader.
//!   Everything else, statuses, codes, texts and rows included, is compared.
//! - Admin's overview ([`measured`]): each process's own `uptimeSeconds` and the machine's load in `health`, compared by
//!   presence only. Its counts, version and library address are compared.
//! - a backup that may still wait or already run ([`open_backup`]): the list an owner's request replies with is read
//!   while the runner wakes, in either process. Only a `queued` or `running` backup's state, progress, estimate and
//!   actions are masked, and only in the backup scenarios (`suite::jobs::BACKUP`); once it ends, all is compared.
//! - Home's daily picks ([`daily_picks`], M10 S5a): Home orders a curated or themed row by a hash of each book's ID,
//!   and each install gives the synthetic catalogue's books IDs of its own, so a row's order, a full row's choice and
//!   what it leaves the rows after it differ even between two Kotlin servers. Only in the Home scenarios
//!   (`suite::home::DAILY`), Next in your series is compared in title order (its books are claimed before any picked
//!   row), the picked rows' books are masked, and an owner's preview row's `sample` is compared by its length. Every
//!   other part of Home, the Back on your shelf and Borrowed rows whole, and each row's ID, title and reason are
//!   compared.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::client::Exchange;
use crate::database;
use crate::golden::Recording;

/// Columns or keys whose value is random per write on every correct server (an AEAD ciphertext with a fresh
/// nonce, a random salt, a fresh token hash or verifier, the last characters of a random key). They are compared
/// by presence only, and blobs by their length.
pub const RANDOM: &[&str] = &[
    "ciphertext",
    "nonce",
    "salt",
    "secret",
    "token_hash",
    "sealed",
    "encrypted",
    "wrapped_key",
    "verifier",
    // The verifier of the owner's session, which recovery makes for each server.
    "owner_session",
    "digest",
    "hint",
    // A reading app's password login (`wp-` and ten random characters).
    "login",
];

/// Query parameters of a redirect whose values are random per request (OpenID Connect and PKCE).
pub const RANDOM_QUERY: &[&str] = &[
    "state",
    "nonce",
    "code",
    "code_challenge",
    "code_verifier",
    "session_state",
    "logout_hint",
    "id_token_hint",
];

/// Numbers each distinct identifier in order of first appearance.
#[derive(Debug)]
pub struct Ids {
    numbers: HashMap<String, usize>,
    /// Identifiers both sides have: they came from the shared starting copy and stay as they are, so one extra
    /// identifier on one side doesn't renumber everything after it.
    shared: Arc<HashSet<String>>,
}

impl Ids {
    pub fn new(shared: Arc<HashSet<String>>) -> Self {
        Self {
            numbers: HashMap::new(),
            shared,
        }
    }

    fn label(&mut self, value: &str) -> String {
        if self.shared.contains(value) {
            return value.to_owned();
        }
        let next = self.numbers.len() + 1;
        format!("<id{}>", self.numbers.entry(value.to_owned()).or_insert(next))
    }
}

/// Every identifier in a value, including those inside text.
pub fn identifiers<S: std::hash::BuildHasher>(value: &Value, out: &mut HashSet<String, S>) {
    match value {
        Value::String(text) => {
            if is_identifier(text) {
                out.insert(text.clone());
            }
            for token in tokens(text) {
                let (_, id) = split_uuid(token);
                if is_identifier(id) {
                    out.insert(id.to_owned());
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|v| identifiers(v, out)),
        Value::Object(map) => map.values().for_each(|v| identifiers(v, out)),
        _ => {}
    }
}

/// The words of `text` an identifier could be: runs of letters, digits and `-`, and `_` inside a prefixed random
/// identifier (`shelf-…`, `font-…`), whose base64url may hold one.
fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        let inside =
            c.is_ascii_alphanumeric() || c == '-' || (c == '_' && start.is_some_and(|s| prefixed(&text[s..i])));
        match (inside, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push(&text[s..i]);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push(&text[s..]);
    }
    out
}

/// A word that ends in a UUID after a `-` (`kept-<uuid>`, an Inbox item's ID) as the word with its `-`, and the
/// UUID; any other token as nothing, and itself.
fn split_uuid(token: &str) -> (&str, &str) {
    match token.len().checked_sub(36) {
        Some(at) if at > 1 && token.as_bytes()[at - 1] == b'-' && is_identifier(&token[at..]) => token.split_at(at),
        _ => ("", token),
    }
}

/// The prefixes of the random identifiers the server makes for shelves and fonts: 12 random bytes in base64url.
const PREFIXED: &[&str] = &["shelf-", "font-"];

fn prefixed(token: &str) -> bool {
    PREFIXED.iter().any(|p| token.starts_with(p))
}

fn is_identifier(text: &str) -> bool {
    let random = PREFIXED.iter().any(|p| {
        text.strip_prefix(p).is_some_and(|rest| {
            rest.len() == 16
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
    });
    // The owner's Home dates: `date-` and eight hex digits of a random UUID.
    let dated = text
        .strip_prefix("date-")
        .is_some_and(|rest| rest.len() == 8 && rest.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
    if random || dated {
        return true;
    }
    let uuid = text.len() == 36
        && text.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        });
    let hex = text.len() >= 24 && text.bytes().all(|b| b.is_ascii_hexdigit());
    uuid || hex
}

/// A key or column that holds a time.
pub fn is_time_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        "at", "time", "date", "created", "updated", "expires", "expiry", "seen", "since", "until", "started", "ended",
        "deadline", "epoch",
    ]
    .iter()
    .any(|end| lower.ends_with(end))
        || lower.ends_with("_ms")
        || lower.ends_with("millis")
        // How long an answer took to write (`elapsedMs`).
        || lower == "elapsedms"
        // Reading time is kept per hour (`reader_reading_time.hour`): the hour a run reads in.
        || lower == "hour"
}

fn is_random_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    RANDOM.iter().any(|r| lower.contains(r))
}

fn looks_like_iso_time(text: &str) -> bool {
    text.len() >= 19 && text.as_bytes()[4] == b'-' && text.as_bytes()[10] == b'T'
}

/// Replaces identifiers, times and random values, recursively. Also rewrites identifiers inside strings such as
/// paths (`/api/v2/bookmarks/<id2>`).
pub fn normalize(value: &Value, key: Option<&str>, ids: &mut Ids) -> Value {
    if let Some(key) = key {
        if is_random_name(key) && !value.is_null() {
            // A blob from the database dump keeps its length: a 32-byte verifier stays one.
            let blob = value
                .as_str()
                .and_then(|t| t.strip_prefix("<blob "))
                .and_then(|t| t.split(" bytes").next());
            return Value::String(blob.map_or_else(|| "<random>".into(), |n| format!("<random blob {n} bytes>")));
        }
        if is_time_name(key) && (value.is_number() || value.as_str().is_some_and(looks_like_iso_time)) {
            return Value::String("<time>".into());
        }
    }
    if let Value::String(text) = value
        && let Some(mask) = mask_secret(key, text)
    {
        return Value::String(mask);
    }
    match value {
        // An MCP tool answers with its JSON as text (`content[].text`): its times and IDs are masked like a reply's.
        Value::String(text) if key == Some("text") && text.starts_with(['{', '[']) => {
            match serde_json::from_str::<Value>(text) {
                Ok(inner @ (Value::Object(_) | Value::Array(_))) => {
                    Value::String(normalize(&inner, None, ids).to_string())
                }
                _ => Value::String(normalize_text(text, ids)),
            }
        }
        Value::String(text) => Value::String(normalize_text(text, ids)),
        Value::Array(items) => Value::Array(items.iter().map(|v| normalize(v, None, ids)).collect()),
        Value::Object(map) => {
            // A named setting whose name is a time's (`inbox.seenAt`) holds a time as its value.
            let timed = map.get("name").and_then(Value::as_str).is_some_and(is_time_name);
            let mut out = Map::new();
            // MCP's `initialize` names the server's own version (#268): each server has one of its own.
            let server_info = key == Some("serverInfo");
            // Admin's overview names each process's own uptime and the machine's load at that moment.
            let overview = map.contains_key("uptimeSeconds") && map.contains_key("health");
            for (k, v) in map {
                if server_info && k == "version" {
                    out.insert(k.clone(), Value::String("<version>".into()));
                    continue;
                }
                if overview && (k == "uptimeSeconds" || k == "health") {
                    out.insert(k.clone(), measured(v));
                    continue;
                }
                let numeric = v.is_number()
                    || v.as_str()
                        .is_some_and(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()));
                let value = if timed && k == "value" && numeric {
                    Value::String("<time>".into())
                } else {
                    normalize(v, Some(k), ids)
                };
                out.insert(k.clone(), value);
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

/// A measure of the running machine: a number, or each value of an object, compared by presence only.
fn measured(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(map.keys().map(|k| (k.clone(), measured(&Value::Null))).collect()),
        _ => Value::String("<measure>".into()),
    }
}

/// A random 32-byte token in unpadded base64url, as sessions, invitations and pairing proofs use.
fn is_token(text: &str) -> bool {
    text.len() == 43
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        // An error code (`[a-z_]+`) is never a token, whatever its length.
        && !text.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

/// A reply with the values a server picks by the order of random IDs masked: a writer's cover in the list of writers
/// and in a search's writers is the book with the lowest ID (`min(book_id)`), and each server gives the books it
/// syncs IDs of its own.
fn chosen_by_id<'a>(target: &str, body: &'a Value) -> std::borrow::Cow<'a, Value> {
    let path = target.split('?').next().unwrap_or(target);
    let listed = path.ends_with("/authors");
    if !listed && !path.ends_with("/search") {
        return std::borrow::Cow::Borrowed(body);
    }
    let mut body = body.clone();
    // A reading app's list of writers links each one's cover the same way.
    if let Some(lines) = body.get_mut("xml").and_then(Value::as_array_mut).filter(|_| listed) {
        for line in lines {
            if let Some(text) = line
                .as_str()
                .filter(|t| t.starts_with("<link rel=\"http://opds-spec.org/image"))
            {
                let href = text.find("/books/").zip(text.find("/cover\""));
                if let Some((from, to)) = href.filter(|(from, to)| from < to) {
                    *line = Value::String(format!("{}/books/<one of their books>{}", &text[..from], &text[to..]));
                }
            }
        }
    }
    if let Some(authors) = body.get_mut("authors").and_then(Value::as_array_mut) {
        for author in authors {
            if let Some(cover) = author.get_mut("cover").filter(|c| c.is_string()) {
                *cover = Value::String("<one of their books>".into());
            }
        }
    }
    std::borrow::Cow::Owned(body)
}

/// A sealed catalogue cursor (`nextCursor`): an AEAD ciphertext with a fresh nonce in unpadded base64url, so
/// different on every server; a live one carries the prefix `live.`.
fn is_sealed_cursor(text: &str) -> bool {
    let sealed = text.strip_prefix("live.").unwrap_or(text);
    sealed.len() >= 40
        && sealed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A request's `cursor=` value as `<cursor>` when it is a sealed one the server handed out.
fn mask_cursor(target: &str) -> std::borrow::Cow<'_, str> {
    let Some((path, query)) = target.split_once('?') else {
        return target.into();
    };
    if !query
        .split('&')
        .any(|p| p.strip_prefix("cursor=").is_some_and(is_sealed_cursor))
    {
        return target.into();
    }
    let masked: Vec<&str> = query
        .split('&')
        .map(|p| match p.strip_prefix("cursor=") {
            Some(c) if is_sealed_cursor(c) => "cursor=<cursor>",
            _ => p,
        })
        .collect();
    format!("{path}?{}", masked.join("&")).into()
}

/// A TV's pairing code: eight characters from an alphabet without vowels or look-alikes.
fn is_pairing_code(text: &str) -> bool {
    text.len() == 8 && text.bytes().all(|b| b"23456789BCDFGHJKMNPQRSTVWXYZ".contains(&b))
}

/// What a secret handed out in a reply becomes, or `None` for any other value. `key` is the JSON key it sits
/// under. Only values shaped like a secret are masked, so a refusal's `{"code": "owner_exists"}` stays as it is.
pub fn mask_secret(key: Option<&str>, text: &str) -> Option<String> {
    for prefix in ["wpk_", "wpa_", "wpt_"] {
        if let Some(rest) = text.strip_prefix(prefix)
            && rest.len() >= 16
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Some(format!("<{prefix}key>"));
        }
    }
    match key {
        Some("code") if is_pairing_code(text) => Some("<pairing code>".into()),
        Some("nextCursor") if is_sealed_cursor(text) => Some("<cursor>".into()),
        // A reading app's generated login (`wp-` and ten letters or digits), in a reply and its column.
        Some("login")
            if text.len() == 13 && text.starts_with("wp-") && text[3..].bytes().all(|b| b.is_ascii_alphanumeric()) =>
        {
            Some("<app login>".into())
        }
        _ if is_token(text) => Some("<token>".into()),
        _ => None,
    }
}

/// A reply header's value as it is compared: random and time-dependent parts replaced, the rest kept exactly.
pub fn normalize_header(name: &str, value: &str, ids: &mut Ids) -> String {
    match name {
        "set-cookie" => normalize_cookie(value),
        "location" => normalize_location(value, ids),
        // Seconds until the window ends: they count down, so only their form is compared.
        "retry-after" if !value.trim().is_empty() && value.trim().bytes().all(|b| b.is_ascii_digit()) => {
            "<seconds>".into()
        }
        // An HTTP date, or the window's end.
        "retry-after" | "x-ratelimit-reset" => "<time>".into(),
        "vary" => {
            let mut parts: Vec<String> = value.split(',').map(|p| p.trim().to_ascii_lowercase()).collect();
            parts.sort();
            parts.join(", ")
        }
        _ => value.to_owned(),
    }
}

/// `name=value; attributes`: the value is masked unless empty (a cookie being cleared), and an `Expires` other
/// than the epoch becomes `<time>`. Attributes keep their order and spelling.
fn normalize_cookie(value: &str) -> String {
    let mut parts = value.split(';');
    let mut out = match parts.next().and_then(|p| p.split_once('=')) {
        Some((name, v)) if v.trim().is_empty() => format!("{name}="),
        Some((name, _)) => format!("{name}=<token>"),
        None => value.split(';').next().unwrap_or_default().to_owned(),
    };
    for part in parts {
        out.push(';');
        let trimmed = part.trim_start();
        let lead = &part[..part.len() - trimmed.len()];
        match trimmed.split_once('=') {
            Some((attribute, when))
                if attribute.eq_ignore_ascii_case("expires") && !when.contains("01 Jan 1970 00:00:00") =>
            {
                out.push_str(lead);
                out.push_str(attribute);
                out.push_str("=<time>");
            }
            _ => out.push_str(part),
        }
    }
    out
}

/// A redirect: identifiers in the path numbered, random query values (`state`, `nonce`, ...) masked.
fn normalize_location(value: &str, ids: &mut Ids) -> String {
    let Some((path, query)) = value.split_once('?') else {
        return normalize_text(value, ids);
    };
    let query: Vec<String> = query
        .split('&')
        .map(|pair| match pair.split_once('=') {
            Some((k, _)) if RANDOM_QUERY.contains(&k) => format!("{k}=<random>"),
            Some((k, v)) => format!("{k}={}", normalize_text(v, ids)),
            None => pair.to_owned(),
        })
        .collect();
    format!("{}?{}", normalize_text(path, ids), query.join("&"))
}

/// Each compared header's normalised values, in the order they came, by name.
fn headers(exchange: &Exchange, ids: &mut Ids) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for (name, value) in &exchange.headers {
        let value = normalize_header(name, value, ids);
        match out.iter_mut().find(|(n, _)| n == name) {
            Some((_, values)) => values.push(value),
            None => out.push((name.clone(), vec![value])),
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Random tokens inside free text (a one-use link's `ticket=…`) as `<token>`: runs of base64url characters that are
/// exactly a token, whose `_` would otherwise split them.
fn mask_tokens(text: &str) -> std::borrow::Cow<'_, str> {
    let base64url = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if !text.split(|c: char| !base64url(c)).any(is_token) {
        return text.into();
    }
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        out.push_str(if is_token(run) { "<token>" } else { run });
        run.clear();
    };
    for c in text.chars() {
        if base64url(c) {
            run.push(c);
        } else {
            flush(&mut run, &mut out);
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    out.into()
}

/// Identifiers inside free text, split on the usual separators.
pub fn normalize_text(text: &str, ids: &mut Ids) -> String {
    if is_identifier(text) {
        return ids.label(text);
    }
    if looks_like_iso_time(text) && text.len() <= 35 {
        return "<time>".into();
    }
    let masked = mask_tokens(text);
    let text = masked.as_ref();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    for token in tokens(text) {
        // Tokens come in order, so each is found after the previous one.
        let at = rest.find(token).unwrap_or(0);
        out.push_str(&rest[..at]);
        let (prefix, id) = split_uuid(token);
        out.push_str(prefix);
        out.push_str(&if is_identifier(id) {
            ids.label(id)
        } else {
            id.to_owned()
        });
        rest = &rest[at + token.len()..];
    }
    out.push_str(rest);
    out
}

/// One difference between the two servers.
#[derive(Debug)]
pub struct Difference {
    pub scenario: String,
    pub what: String,
}

/// Compares two servers' runs of the same scenarios: their exchanges, then their databases (at most `rows`
/// differences per table). An identifier both runs saw, such as the prepared book's, compares as itself; any other
/// compares by the order it first appeared in.
pub fn recordings(a: &Recording, b: &Recording, rows: usize) -> Vec<Difference> {
    let seen = |run: &Recording| {
        let mut out = HashSet::new();
        for e in &run.exchanges {
            identifiers(&Value::String(e.target.clone()), &mut out);
            if let Some(body) = &e.body {
                identifiers(body, &mut out);
            }
        }
        database::identifiers(&run.database, &mut out);
        out
    };
    let shared: Arc<HashSet<String>> = Arc::new(seen(a).intersection(&seen(b)).cloned().collect());
    let (mut ids_a, mut ids_b) = (Ids::new(Arc::clone(&shared)), Ids::new(shared));
    let mut differences = exchanges(&a.exchanges, &b.exchanges, &mut ids_a, &mut ids_b);
    differences.extend(database::compare(
        &a.database,
        &b.database,
        &mut ids_a,
        &mut ids_b,
        rows,
    ));
    differences
}

/// Compares two recordings of the same scenarios, exchange by exchange.
pub fn exchanges(a: &[Exchange], b: &[Exchange], ids_a: &mut Ids, ids_b: &mut Ids) -> Vec<Difference> {
    // Scenario by scenario, so one that stops early on one side doesn't put every later request out of step.
    let mut scenarios: Vec<&str> = Vec::new();
    for e in a.iter().chain(b) {
        if !scenarios.contains(&e.scenario.as_str()) {
            scenarios.push(&e.scenario);
        }
    }
    let mut found = Vec::new();
    for scenario in scenarios {
        let x: Vec<&Exchange> = a.iter().filter(|e| e.scenario == scenario).collect();
        let y: Vec<&Exchange> = b.iter().filter(|e| e.scenario == scenario).collect();
        scenario_exchanges(scenario, &x, &y, ids_a, ids_b, &mut found);
    }
    found
}

fn scenario_exchanges(
    scenario: &str,
    a: &[&Exchange],
    b: &[&Exchange],
    ids_a: &mut Ids,
    ids_b: &mut Ids,
    found: &mut Vec<Difference>,
) {
    let mut note = |what: String| {
        found.push(Difference {
            scenario: scenario.to_owned(),
            what,
        });
    };
    let pdf = scenario.starts_with(crate::suite::prepare::PDF);
    let comic = scenario.starts_with(crate::suite::prepare::COMIC);
    let backup = scenario.starts_with(crate::suite::jobs::BACKUP);
    let plugin = scenario.starts_with(crate::suite::plugins::PLUGIN);
    let home = scenario.starts_with(crate::suite::home::DAILY);
    let masked = |e: &&Exchange| match (pdf, comic, backup, plugin) {
        (true, ..) => pdf_text(e),
        (_, true, ..) => comic_page(e),
        (_, _, true, _) => open_backup(e),
        (.., true) => plugin_package(e),
        _ if home => daily_picks(e),
        _ => (*e).clone(),
    };
    let (a, b): (Vec<Exchange>, Vec<Exchange>) = (a.iter().map(masked).collect(), b.iter().map(masked).collect());
    for (x, y) in a.iter().zip(&b) {
        let target_a = normalize_text(&mask_cursor(&x.target), ids_a);
        let target_b = normalize_text(&mask_cursor(&y.target), ids_b);
        let label = format!("{} {}", x.method, target_a);
        if (x.method.as_str(), &target_a) != (y.method.as_str(), &target_b) {
            note(format!("requests differ: {label} vs {} {target_b}", y.method));
            return;
        }
        if x.status != y.status {
            note(format!("{label}: HTTP {} vs {}", x.status, y.status));
            continue;
        }
        let (headers_a, headers_b) = (headers(x, ids_a), headers(y, ids_b));
        if headers_a != headers_b {
            let mut names: Vec<&String> = headers_a.iter().chain(&headers_b).map(|(n, _)| n).collect();
            names.sort();
            names.dedup();
            for name in names {
                let find = |h: &[(String, Vec<String>)]| h.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone());
                let (a, b) = (find(&headers_a), find(&headers_b));
                if a != b {
                    let show = |v: Option<Vec<String>>| v.map_or_else(|| "absent".to_owned(), |v| format!("{v:?}"));
                    note(format!(
                        "{label}: header {name}: {} vs {}",
                        clip(&show(a), 200),
                        clip(&show(b), 200)
                    ));
                }
            }
        }
        if x.raw != y.raw {
            note(format!(
                "{label}: non-JSON bodies differ ({} vs {})",
                x.raw
                    .map_or_else(|| "none".to_owned(), |(n, h)| format!("{n} bytes {h:016x}")),
                y.raw
                    .map_or_else(|| "none".to_owned(), |(n, h)| format!("{n} bytes {h:016x}"))
            ));
        }
        let body_a = x
            .body
            .as_ref()
            .map(|v| normalize(&chosen_by_id(&x.target, v), None, ids_a));
        let body_b = y
            .body
            .as_ref()
            .map(|v| normalize(&chosen_by_id(&y.target, v), None, ids_b));
        if body_a != body_b {
            note(format!(
                "{label}: replies differ at {}",
                first_difference(body_a.as_ref(), body_b.as_ref(), String::new())
            ));
        }
    }
    if a.len() != b.len() {
        note(format!("{} requests vs {}", a.len(), b.len()));
    }
}

/// The PDF text versions, Kotlin's and the front door's.
const PDF_TEXT_VERSIONS: [&str; 2] = ["wp-pdf-text-1", "wp-pdf-text-2"];

/// An exchange of a PDF scenario with what the two readings of a PDF legitimately change masked (see the module).
pub fn pdf_text(exchange: &Exchange) -> Exchange {
    let mut out = exchange.clone();
    let path = exchange.target.split('?').next().unwrap_or_default();
    let segments: Vec<&str> = path.split('/').collect();
    // `.../pages/{page}`: a drawn page; `.../pages/{page}/words`: its words.
    let page = segments.len() >= 2 && segments[segments.len() - 2] == "pages";
    let words = segments.last() == Some(&"words");
    if page {
        out.raw = out.raw.map(|(_, _)| (0, 0));
        for (name, value) in &mut out.headers {
            if name == "etag" {
                for version in ["-1\"", "-2\""] {
                    if let Some(kept) = value.strip_suffix(version) {
                        *value = format!("{kept}-<pdf-text>\"");
                    }
                }
            }
        }
    }
    if let Some(body) = &mut out.body {
        mask_pdf(body, words);
    }
    out
}

/// A reply of a plugin scenario with what a JAR and its WebAssembly twin legitimately change masked (see the module).
pub fn plugin_package(exchange: &Exchange) -> Exchange {
    let mut out = exchange.clone();
    if let Some(body) = &mut out.body {
        mask_plugin(body);
    }
    out
}

fn mask_plugin(value: &mut Value) {
    match value {
        Value::Object(map) => {
            // An upload's refusals name the package each server takes (decision 7): 415 `expected_plugin_jar` on
            // Kotlin, `expected_plugin_package` on Rust, and a non-plugin's reason from a JAR's or a component's reader.
            match map.get("code").and_then(Value::as_str) {
                Some("expected_plugin_jar" | "expected_plugin_package") => {
                    map.insert("code".into(), Value::String("<expected_plugin_package>".into()));
                }
                Some("invalid_plugin") if map.contains_key("detail") => {
                    map.insert("detail".into(), Value::String("<detail>".into()));
                }
                _ => {}
            }
            // A plugin as Admin lists it (`PluginInfo`): its package's file name and digest.
            let info = ["id", "status", "file"].iter().all(|k| map.contains_key(*k));
            for (key, item) in map.iter_mut() {
                let package = info && matches!(key.as_str(), "file" | "sha256") && !item.is_null();
                if package || matches!(key.as_str(), "api" | "pluginApi" | "retainedAfterUnload") {
                    *item = Value::String(format!("<{key}>"));
                } else {
                    mask_plugin(item);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(mask_plugin),
        Value::String(text) => {
            // `plugin_api_mismatch`: "...; this server has 1.13." on Kotlin, "...; this server has 2.0." on Rust.
            if let Some(at) = text.find("this server has ") {
                let start = at + "this server has ".len();
                let end = text[start..]
                    .find(|c: char| !c.is_ascii_digit() && c != '.')
                    .map_or(text.len(), |n| start + n);
                let version = text[start..end].trim_end_matches('.');
                if !version.is_empty() {
                    text.replace_range(start..start + version.len(), "<api>");
                }
            }
        }
        _ => {}
    }
}

/// A list of jobs with each backup that waits or runs masked (see the module).
pub fn open_backup(exchange: &Exchange) -> Exchange {
    let mut out = exchange.clone();
    if let Some(jobs) = out
        .body
        .as_mut()
        .and_then(|b| b.get_mut("jobs"))
        .and_then(Value::as_array_mut)
    {
        for job in jobs.iter_mut().filter(|j| j["kind"] == "backup") {
            if matches!(job["state"].as_str(), Some("queued" | "running")) {
                for key in ["state", "done", "total", "etaSeconds", "actions", "startedAt"] {
                    job[key] = Value::String("<open>".into());
                }
            }
        }
    }
    out
}

/// A Home reply with the order of its daily picks masked (see the module).
pub fn daily_picks(exchange: &Exchange) -> Exchange {
    let mut out = exchange.clone();
    let Some(body) = out.body.as_mut() else {
        return out;
    };
    if let Some(shelves) = body.get_mut("shelves").and_then(Value::as_array_mut) {
        for shelf in shelves.iter_mut() {
            match shelf["id"].as_str() {
                Some("shelf" | "borrowed") => {}
                Some("series") => {
                    if let Some(books) = shelf.get_mut("books").and_then(Value::as_array_mut) {
                        books.sort_by(|a, b| a["title"].as_str().cmp(&b["title"].as_str()));
                    }
                }
                _ => shelf["books"] = Value::String("<daily picks>".into()),
            }
        }
    }
    for day in ["today", "tomorrow"] {
        if let Some(rows) = body
            .get_mut(day)
            .and_then(|d| d.get_mut("rows"))
            .and_then(Value::as_array_mut)
        {
            for row in rows {
                let length = row["sample"].as_array().map_or(0, Vec::len);
                row["sample"] = Value::from(length);
            }
        }
    }
    out
}

/// `.../pages/{page}`, a drawn page, with its bytes masked (see the module).
pub fn comic_page(exchange: &Exchange) -> Exchange {
    let mut out = exchange.clone();
    let path = exchange.target.split('?').next().unwrap_or_default();
    let segments: Vec<&str> = path.split('/').collect();
    if segments.len() >= 2 && segments[segments.len() - 2] == "pages" {
        out.raw = out.raw.map(|(_, _)| (0, 0));
    }
    out
}

fn mask_pdf(value: &mut Value, words: bool) {
    match value {
        Value::Object(map) => {
            for (key, item) in map.iter_mut() {
                let version = key == "textVersion" && item.as_str().is_some_and(|v| PDF_TEXT_VERSIONS.contains(&v));
                if version || (words && matches!(key.as_str(), "x" | "y" | "w" | "h") && item.is_number()) {
                    *item = Value::String("<pdf-text>".into());
                } else {
                    mask_pdf(item, words);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| mask_pdf(v, words)),
        _ => {}
    }
}

/// A database row with a PDF edition's text version masked (see the module).
pub fn pdf_row(table: &str, row: &mut Map<String, Value>) {
    if table != "reading_edition" {
        return;
    }
    if let Some(version) = row.get_mut("text_version")
        && version.as_str().is_some_and(|v| PDF_TEXT_VERSIONS.contains(&v))
    {
        *version = Value::String("<pdf-text>".into());
    }
}

/// A JSON pointer to the first place two values differ, with both values.
pub fn first_difference(a: Option<&Value>, b: Option<&Value>, at: String) -> String {
    match (a, b) {
        (Some(Value::Object(x)), Some(Value::Object(y))) => {
            let mut keys: Vec<&String> = x.keys().chain(y.keys()).collect();
            keys.sort();
            keys.dedup();
            for k in keys {
                if x.get(k) != y.get(k) {
                    return first_difference(x.get(k), y.get(k), format!("{at}/{k}"));
                }
            }
            at
        }
        (Some(Value::Array(x)), Some(Value::Array(y))) if x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                if p != q {
                    return first_difference(Some(p), Some(q), format!("{at}/{i}"));
                }
            }
            at
        }
        (x, y) => format!(
            "{} ({} vs {})",
            if at.is_empty() { "/" } else { &at },
            short(x),
            short(y)
        ),
    }
}

fn short(value: Option<&Value>) -> String {
    clip(&value.map_or_else(|| "absent".to_owned(), Value::to_string), 80)
}

/// Text cut to about `limit` bytes, for reports.
pub fn clip(text: &str, limit: usize) -> String {
    if text.len() > limit {
        format!("{}...", &text[..text.floor_char_boundary(limit)])
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::Arc;

    use serde_json::json;

    use super::*;

    const TOKEN: &str = "Xy3_-abcdefghijklmnopqrstuvwxyzABCDEFGHIJKL";

    fn ids() -> Ids {
        Ids::new(Arc::new(HashSet::new()))
    }

    fn norm(value: &Value) -> Value {
        normalize(value, None, &mut ids())
    }

    #[test]
    fn a_writers_cover_is_one_of_their_books() {
        let found = json!({"books": [{"id": "b"}], "authors": [{"id": 1, "cover": "x"}], "xml": ["<link rel=\"http://opds-spec.org/image\" href=\"/opds/books/x/cover\"/>"]});
        let masked = chosen_by_id("/api/v2/search?query=a", &found);
        assert_eq!(masked["authors"][0]["cover"], "<one of their books>");
        // A search's own books, and a reading app's search feed, keep theirs.
        assert_eq!((&masked["books"], &masked["xml"]), (&found["books"], &found["xml"]));
        let listed = chosen_by_id("/opds/authors", &found);
        assert!(
            listed["xml"][0]
                .as_str()
                .is_some_and(|l| l.contains("<one of their books>"))
        );
        assert_eq!(*chosen_by_id("/api/v2/books", &found), found);
    }

    #[test]
    fn a_plugins_package_and_api_version_are_masked_and_nothing_else() {
        let exchange = |file: &str, sha: &str, api: &str| Exchange {
            body: Some(json!({
                "plugins": [{"id": "fixture.greeter", "status": "ACTIVE", "file": file, "sha256": sha, "problem": null,
                    "granted": ["storage"]}],
                "retainedAfterUnload": if api == "1.13" { json!(["fixture.greeter 1.0.0"]) } else { json!([]) },
                "detail": format!("Made for plugin API 1.0 and later; this server has {api}."),
                "listing": {"pluginApi": {"min": api}, "sha256": "cc"},
            })),
            scenario: "a plugin".into(),
            method: "GET".into(),
            target: "/api/v2/admin/plugins".into(),
            operation: None,
            status: 200,
            headers: Vec::new(),
            raw: None,
            problems: Vec::new(),
        };
        let kotlin = plugin_package(&exchange("greeter-v1.jar", "aa", "1.13"));
        let rust = plugin_package(&exchange("fixture.greeter.wasm", "bb", "2.0"));
        assert_eq!(kotlin.body, rust.body);
        let body = kotlin.body.expect("a body");
        assert_eq!(body["plugins"][0]["file"], "<file>");
        assert_eq!(
            body["detail"],
            "Made for plugin API 1.0 and later; this server has <api>."
        );
        // Only a plugin's own digest is masked: a digest elsewhere is still compared.
        assert_eq!(body["listing"]["sha256"], "cc");
        assert_eq!(body["plugins"][0]["granted"], json!(["storage"]));
        let mut failed = exchange("x.wasm", "bb", "2.0");
        if let Some(body) = &mut failed.body {
            body["plugins"][0]["status"] = json!("FAILED");
        }
        assert_ne!(plugin_package(&failed).body, rust.body);
    }

    #[test]
    fn json_in_mcp_text_is_masked() {
        let reply = |at: &str| {
            let inner = json!({"id": "7d1f0c2a-4b8e-4c1d-9a3e-5f6b7c8d9e01", "updatedAt": at, "text": "a note"});
            json!({"result": {"content": [{"type": "text", "text": inner.to_string()}]}})
        };
        let first = normalize(&reply("2026-12-17T22:00:00.999Z"), None, &mut ids());
        let second = normalize(&reply("2026-12-17T22:00:01.001Z"), None, &mut ids());
        assert_eq!(first, second);
        let text = first["result"]["content"][0]["text"].as_str().unwrap_or_default();
        assert!(text.contains("<time>") && text.contains("a note"), "{text}");
        // Text that only looks like JSON stays text.
        let plain = json!({"text": "[not json"});
        assert_eq!(normalize(&plain, None, &mut ids())["text"], "[not json");
    }

    #[test]
    fn the_overviews_uptime_and_load_are_masked() {
        let overview = json!({"version": "0.1.0", "uptimeSeconds": 12, "readers": 2,
            "health": {"cpuPercent": null, "memoryPercent": 41, "diskTotalBytes": 9}});
        assert_eq!(
            norm(&overview),
            json!({"version": "0.1.0", "uptimeSeconds": "<measure>", "readers": 2,
                "health": {"cpuPercent": "<measure>", "memoryPercent": "<measure>", "diskTotalBytes": "<measure>"}})
        );
        assert_eq!(norm(&json!({"health": 3})), json!({"health": 3}), "only the overview's");
    }

    #[test]
    fn tokens_inside_text_are_masked() {
        let mut ids = ids();
        assert_eq!(
            normalize_text(
                "api/v2/highlights/export?ticket=gH6C6JVj4m9RU4RTUATII2DV7WZi8_ZMyDrSbeiE2eA",
                &mut ids
            ),
            "api/v2/highlights/export?ticket=<token>"
        );
        assert_eq!(
            normalize_text("invalid_highlight_query", &mut ids),
            "invalid_highlight_query"
        );
    }

    #[test]
    fn shelf_and_font_ids_are_identifiers() {
        let mut ids = ids();
        assert_eq!(
            normalize_text("/api/v2/me/shelves/shelf-Ab_9-xYzAb_9-xYz/books", &mut ids),
            "/api/v2/me/shelves/<id1>/books"
        );
        assert_eq!(normalize_text("font-0123456789abcdef", &mut ids), "<id2>");
        assert_eq!(
            normalize_text("kept-47d3e2e0-6515-4fc4-8434-397500031ae5", &mut ids),
            "kept-<id3>"
        );
        assert_eq!(
            normalize_text("/api/v2/admin/home/dates/date-0a1b2c3d", &mut ids),
            "/api/v2/admin/home/dates/<id4>"
        );
        assert_eq!(normalize_text("date-0A1B2C3D", &mut ids), "date-0A1B2C3D");
        // Shorter, or another prefix, stays: `invalid_shelf` is an error code.
        assert_eq!(
            normalize_text("shelf-not_found/invalid_shelf", &mut ids),
            "shelf-not_found/invalid_shelf"
        );
        assert_eq!(
            norm(&json!({"principal_id": "r", "name": "inbox.seenAt", "value": "1800000000"})),
            json!({"principal_id": "r", "name": "inbox.seenAt", "value": "<time>"})
        );
        assert_eq!(
            norm(&json!({"name": "ask.keepDays", "value": "90"})),
            json!({"name": "ask.keepDays", "value": "90"})
        );
    }

    #[test]
    fn error_codes_stay_as_they_are() {
        for code in ["owner_exists", "request_rate_limited", "display_pairing_invalid"] {
            assert_eq!(norm(&json!({"code": code})), json!({"code": code}));
        }
        // Even an error code exactly as long as a token.
        let long = "a".repeat(20) + "_" + &"b".repeat(22);
        assert_eq!(long.len(), 43);
        assert_eq!(norm(&json!({"code": long})), json!({"code": long}));
        // Lower-case words of eight letters aren't pairing codes either.
        assert_eq!(norm(&json!({"code": "rejected"})), json!({"code": "rejected"}));
    }

    #[test]
    fn secrets_in_replies_are_masked() {
        assert_eq!(TOKEN.len(), 43);
        let reply = json!({
            "id": "0b6b2c1e-8d1f-4c55-9a43-3c2f6c3e9a10",
            "code": "BCDF2345",
            "proof": TOKEN,
            "expiresAt": 1_800_000_000,
        });
        assert_eq!(
            norm(&reply),
            json!({"id": "<id1>", "code": "<pairing code>", "proof": "<token>", "expiresAt": "<time>"})
        );
        assert_eq!(
            norm(&json!({"code": TOKEN, "expiresAt": 1})),
            json!({"code": "<token>", "expiresAt": "<time>"})
        );
        let key = format!("wpk_{TOKEN}");
        assert_eq!(
            norm(&json!({"secret": key, "key": {"hint": "JKL", "label": "Script"}})),
            json!({"secret": "<random>", "key": {"hint": "<random>", "label": "Script"}})
        );
        assert_eq!(norm(&json!([key])), json!(["<wpk_key>"]));
        assert_eq!(
            norm(&json!({"token": format!("wpa_{TOKEN}")})),
            json!({"token": "<wpa_key>"})
        );
    }

    #[test]
    fn database_secrets_and_expiries_are_masked() {
        let row = json!({
            "verifier": "<blob 32 bytes 0123456789abcdef>",
            "code_digest": "<blob 32 bytes fedcba9876543210>",
            "token_verifier": "<blob 32 bytes 0000000000000001>",
            "expiry": 1_800_000_000,
            "hint": "WXYZ",
            "attempts": 0,
        });
        assert_eq!(
            norm(&row),
            json!({
                "verifier": "<random blob 32 bytes>",
                "code_digest": "<random blob 32 bytes>",
                "token_verifier": "<random blob 32 bytes>",
                "expiry": "<time>",
                "hint": "<random>",
                "attempts": 0,
            })
        );
        assert!(is_time_name("voice_turn_expiry"));
    }

    #[test]
    fn cookies_keep_their_attributes() {
        let ids = &mut ids();
        let set = format!(
            "wordperch-reader={TOKEN}; Max-Age=34560000; Path=/; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING"
        );
        assert_eq!(
            normalize_header("set-cookie", &set, ids),
            "wordperch-reader=<token>; Max-Age=34560000; Path=/; HttpOnly; SameSite=Strict; $x-enc=URI_ENCODING"
        );
        let clear = "wordperch-reader=; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/; HttpOnly";
        assert_eq!(normalize_header("set-cookie", clear, ids), clear);
        assert_eq!(
            normalize_header("set-cookie", "a=b; Expires=Fri, 18 Dec 2026 10:00:00 GMT; Secure", ids),
            "a=<token>; Expires=<time>; Secure"
        );
    }

    #[test]
    fn redirects_and_rate_limits_are_masked() {
        let ids = &mut ids();
        assert_eq!(
            normalize_header(
                "location",
                "https://id.example/authorize?client_id=wordperch&state=abc&nonce=def&code_challenge=ghi&scope=openid",
                ids
            ),
            "https://id.example/authorize?client_id=wordperch&state=<random>&nonce=<random>&code_challenge=<random>&scope=openid"
        );
        assert_eq!(
            normalize_header("location", "/reader/?signin=signed_in", ids),
            "/reader/?signin=signed_in"
        );
        assert_eq!(normalize_header("x-ratelimit-reset", "1800000000", ids), "<time>");
        assert_eq!(normalize_header("x-ratelimit-remaining", "14", ids), "14");
        assert_eq!(normalize_header("retry-after", "57", ids), "<seconds>");
        assert_eq!(
            normalize_header("vary", "Origin, Accept-Encoding", ids),
            "accept-encoding, origin"
        );
        assert_eq!(normalize_header("cache-control", "no-store", ids), "no-store");
    }

    fn exchange(headers: &[(&str, &str)]) -> Exchange {
        Exchange {
            scenario: "s".into(),
            method: "POST".into(),
            target: "/api/v2/admin/keys".into(),
            operation: None,
            status: 429,
            headers: headers
                .iter()
                .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
                .collect(),
            body: Some(json!({"code": "api_key_limit"})),
            raw: None,
            problems: Vec::new(),
        }
    }

    #[test]
    fn duplicated_headers_are_compared() {
        let twice = exchange(&[("cache-control", "no-store"), ("cache-control", "no-store")]);
        let once = exchange(&[("cache-control", "no-store")]);
        let found = exchanges(std::slice::from_ref(&twice), &[once], &mut ids(), &mut ids());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].what.contains("header cache-control"), "{}", found[0].what);
        assert!(
            exchanges(
                std::slice::from_ref(&twice),
                std::slice::from_ref(&twice),
                &mut ids(),
                &mut ids()
            )
            .is_empty()
        );
    }

    #[test]
    fn only_a_waiting_or_running_backup_is_masked() {
        let listed = |state: &str, done: u64| {
            let mut e = exchange(&[]);
            e.body = Some(json!({"jobs": [
                {"kind": "backup", "state": state, "done": done, "total": 1, "actions": []},
                {"kind": "pdf_pages", "state": "running", "done": 3, "total": 9, "actions": ["pause"]},
            ]}));
            e
        };
        let (queued, running) = (open_backup(&listed("queued", 0)), open_backup(&listed("running", 1)));
        assert_eq!(queued.body, running.body);
        assert_eq!(queued.body.as_ref().unwrap()["jobs"][1]["done"], 3);
        assert_ne!(
            open_backup(&listed("done", 1)).body,
            open_backup(&listed("failed", 1)).body
        );
    }
}
