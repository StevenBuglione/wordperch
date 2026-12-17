//! Readers' push devices and what each is told (Kotlin `push/PushDevices.kt`): registration with Kotlin's checks in
//! Kotlin's order, the `push_device` statements, and which Inbox news goes to a device when.

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};
use wordperch_crypto::webpush;
use wordperch_domain::kotlin;
use wordperch_reading::inbox::Item;

/// The device forms a reader routes news to.
pub const FORMS: [&str; 3] = ["phone", "tablet", "computer"];
/// A reader who saved their place this recently is still reading.
pub const READING_SECONDS: i64 = 10 * 60;
/// A device that hasn't checked in for this long is gone: its subscription is dropped.
pub const STALE_SECONDS: i64 = 60 * 86_400;
/// Delivery keeps failing: the subscription is dropped after this many tries in a row.
pub const MAX_FAILURES: i64 = 20;
/// The most devices one reader keeps.
const MAX_DEVICES: i64 = 20;

/// `PushDeviceInput`: what a device sends to be told about news while WordPerch is closed.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DeviceInput {
    pub name: String,
    /// `webpush` (a browser), `unifiedpush` (an Android distributor) or `relay` (an iPhone or iPad).
    pub transport: String,
    pub endpoint: String,
    #[serde(default)]
    pub p256dh: Option<String>,
    #[serde(default)]
    pub auth: Option<String>,
    #[serde(default = "phone")]
    pub form: String,
    #[serde(default)]
    pub utc_offset_minutes: i32,
}

fn phone() -> String {
    "phone".into()
}

/// `PushConfig`: the key push services check the server's messages against, and whether the relay is on.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub web_push_key: String,
    pub relay: bool,
}

/// `PushTestResult`.
#[derive(Debug, Clone, Serialize)]
pub struct TestResult {
    pub sent: bool,
}

/// `PushMessage`, written as Kotlin's `Json { encodeDefaults = false }` writes it: `book` only when there is one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub book: Option<String>,
    pub at: i64,
}

/// One registered device, as the round and the test send read it.
#[derive(Debug, Clone)]
pub struct Device {
    pub principal: String,
    pub id: String,
    pub name: String,
    pub transport: String,
    pub endpoint: String,
    pub p256dh: Option<String>,
    pub auth: Option<String>,
    pub form: String,
    pub utc_offset_minutes: i64,
    pub pushed_through: i64,
    pub failures: i64,
}

/// `PushDevices.validDevice`: `[A-Za-z0-9_-]{8,64}`.
pub fn valid_device(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The parts of a push endpoint that sending needs, as `java.net.URI` finds them.
#[derive(Debug, Clone)]
pub struct Endpoint {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
}

impl Endpoint {
    /// The VAPID audience: scheme, host as written, and the port when the address names one.
    pub fn audience(&self) -> String {
        match self.port {
            Some(port) => format!("{}://{}:{port}", self.scheme, self.host),
            None => format!("{}://{}", self.scheme, self.host),
        }
    }
}

/// `checkEndpointForm`: an absolute https URL (http only on an allowed home network) of at most 1000 characters,
/// with a server host and no credentials or fragment; `invalid_push_endpoint` otherwise.
pub fn endpoint_form(endpoint: &str, allow_private: bool) -> Result<Endpoint> {
    let refused = Error::Failure("invalid_push_endpoint");
    if kotlin::utf16_len(endpoint) > 1000 {
        return Err(refused);
    }
    let uri = wordperch_accounts::identity::java_server_uri(endpoint).ok_or(Error::Failure("invalid_push_endpoint"))?;
    if uri.scheme != "https" && !(allow_private && uri.scheme == "http") {
        return Err(refused);
    }
    Ok(Endpoint {
        scheme: uri.scheme.to_owned(),
        host: uri.host.to_owned(),
        port: match uri.port {
            Some(digits) if !digits.is_empty() => {
                Some(digits.parse().map_err(|_| Error::Failure("invalid_push_endpoint"))?)
            }
            _ => None,
        },
    })
}

/// Java's `\s+` replaced by one space.
pub(crate) fn collapse_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r') {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}

/// What the owner set up that registration depends on: whether the relay is on, and whether push services on the
/// home network are allowed.
#[derive(Debug, Clone, Copy)]
pub struct Rules {
    pub relay_on: bool,
    pub allow_private: bool,
}

/// The checks of `PushDevices.save` before it writes, in Kotlin's order.
pub fn check(id: &str, input: &DeviceInput, rules: Rules) -> Result<String> {
    let invalid = || Error::Failure("invalid_push_device");
    if !valid_device(id) {
        return Err(invalid());
    }
    let name = kotlin::trim(&collapse_spaces(&input.name)).to_owned();
    if name.is_empty() || kotlin::utf16_len(&name) > 60 || name.chars().any(kotlin::is_iso_control) {
        return Err(invalid());
    }
    if !FORMS.contains(&input.form.as_str()) || !(-14 * 60..=14 * 60).contains(&input.utc_offset_minutes) {
        return Err(invalid());
    }
    match input.transport.as_str() {
        "webpush" | "unifiedpush" => {
            endpoint_form(&input.endpoint, rules.allow_private)?;
            let key = input.p256dh.as_deref().and_then(webpush::unb64);
            let auth = input.auth.as_deref().map(webpush::unb64);
            if !key.is_some_and(|k| webpush::valid_public_key(&k)) || !matches!(auth, Some(Some(a)) if a.len() == 16) {
                return Err(invalid());
            }
        }
        "relay" => {
            if !rules.relay_on {
                return Err(Error::Failure("push_relay_off"));
            }
            let token = &input.endpoint;
            if !(64..=200).contains(&token.len())
                || !token.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err(invalid());
            }
        }
        _ => return Err(invalid()),
    }
    Ok(name)
}

/// `PushDevices.save`: checks `input` and stores it as `principal`'s device `id`, tied to the session `session`.
/// News already in the Inbox is not pushed: a device starts from now.
pub fn save(
    db: &Connection,
    principal: &str,
    session: &[u8],
    id: &str,
    input: &DeviceInput,
    rules: Rules,
    now: i64,
) -> Result<()> {
    let name = check(id, input, rules)?;
    let count: i64 = db.query_row(
        "SELECT COUNT(*) FROM push_device WHERE principal_id=? AND device_id<>?",
        [principal, id],
        |r| r.get(0),
    )?;
    if count >= MAX_DEVICES {
        return Err(Error::Failure("too_many_push_devices"));
    }
    db.execute(
        "INSERT INTO push_device(principal_id, device_id, device_name, transport, endpoint, p256dh, auth, form, utc_offset_minutes,
             pushed_through, failures, created_at, updated_at, session_verifier)
         VALUES(?,?,?,?,?,?,?,?,?,?,0,?,?,?)
         ON CONFLICT(principal_id, device_id) DO UPDATE SET device_name=excluded.device_name, transport=excluded.transport,
             session_verifier=excluded.session_verifier,
             endpoint=excluded.endpoint, p256dh=excluded.p256dh, auth=excluded.auth, form=excluded.form,
             utc_offset_minutes=excluded.utc_offset_minutes, updated_at=excluded.updated_at,
             failures=CASE WHEN push_device.endpoint=excluded.endpoint THEN push_device.failures ELSE 0 END",
        params![
            principal,
            id,
            name,
            input.transport,
            input.endpoint,
            input.p256dh,
            input.auth,
            input.form,
            input.utc_offset_minutes,
            now,
            now,
            now,
            session
        ],
    )?;
    Ok(())
}

pub fn remove(db: &Connection, principal: &str, id: &str) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM push_device WHERE principal_id=? AND device_id=?",
        [principal, id],
    )?;
    Ok(())
}

pub fn remove_all(db: &Connection, principal: &str) -> rusqlite::Result<()> {
    db.execute("DELETE FROM push_device WHERE principal_id=?", [principal])?;
    Ok(())
}

/// `PushDevices.principals`: drops devices gone stale, failing for good or whose sign-in ended, then names every
/// reader with a device left.
pub fn principals(db: &Connection, now: i64) -> rusqlite::Result<Vec<String>> {
    db.execute(
        "DELETE FROM push_device WHERE updated_at<? OR failures>=?",
        params![now - STALE_SECONDS, MAX_FAILURES],
    )?;
    // A device whose sign-in ended (signed out, or a month unused) is told nothing more.
    db.execute(
        "DELETE FROM push_device WHERE NOT EXISTS (SELECT 1 FROM reader_session s WHERE s.verifier=push_device.session_verifier AND s.reader_id=push_device.principal_id AND s.expiry>?)",
        [now],
    )?;
    db.prepare("SELECT DISTINCT principal_id FROM push_device")?
        .query_map([], |r| r.get(0))?
        .collect()
}

const COLUMNS: &str =
    "SELECT principal_id, device_id, device_name, transport, endpoint, p256dh, auth, form, utc_offset_minutes,
     pushed_through, failures FROM push_device";

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Device> {
    Ok(Device {
        principal: r.get(0)?,
        id: r.get(1)?,
        name: r.get(2)?,
        transport: r.get(3)?,
        endpoint: r.get(4)?,
        p256dh: r.get(5)?,
        auth: r.get(6)?,
        form: r.get(7)?,
        utc_offset_minutes: r.get(8)?,
        pushed_through: r.get(9)?,
        failures: r.get(10)?,
    })
}

pub fn for_principal(db: &Connection, principal: &str) -> rusqlite::Result<Vec<Device>> {
    db.prepare(&format!("{COLUMNS} WHERE principal_id=?"))?
        .query_map([principal], row)?
        .collect()
}

pub fn device(db: &Connection, principal: &str, id: &str) -> rusqlite::Result<Option<Device>> {
    db.query_row(
        &format!("{COLUMNS} WHERE principal_id=? AND device_id=?"),
        [principal, id],
        row,
    )
    .optional()
}

/// The device took everything up to `through`.
pub fn delivered(db: &Connection, device: &Device, through: i64, now: i64) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE push_device SET pushed_through=MAX(pushed_through, ?), failures=0, last_error=NULL, last_sent_at=? WHERE principal_id=? AND device_id=?",
        params![through, now, device.principal, device.id],
    )?;
    Ok(())
}

/// One more failure in a row, with why (cut at 200 characters).
pub fn failed(db: &Connection, device: &Device, error: &str) -> rusqlite::Result<()> {
    db.execute(
        "UPDATE push_device SET failures=failures+1, last_error=? WHERE principal_id=? AND device_id=?",
        params![kotlin::take(error, 200), device.principal, device.id],
    )?;
    Ok(())
}

/// `ReaderAccountStore.lastReadAt`: when the reader last saved their place anywhere.
pub fn last_read_at(db: &Connection, principal: &str) -> rusqlite::Result<i64> {
    db.query_row(
        "SELECT COALESCE(MAX(saved_at), 0) FROM reading_checkpoint WHERE principal_id=?",
        [principal],
        |r| r.get(0),
    )
}

/// Whether `now` falls in the reader's `quiet` hours (`22-7`, or `off`) by the device's own clock.
pub fn quiet(device: &Device, quiet: &str, now: i64) -> bool {
    if quiet == "off" {
        return false;
    }
    let mut bounds = quiet.split('-').map(str::parse::<i64>);
    let (Some(Ok(from)), Some(Ok(to)), None) = (bounds.next(), bounds.next(), bounds.next()) else {
        return false;
    };
    let hour = (((now + device.utc_offset_minutes * 60) / 3600) % 24 + 24) % 24;
    if from > to {
        hour >= from || hour < to
    } else {
        (from..to).contains(&hour)
    }
}

/// The Inbox kinds that alert on a device of `form`, by the reader's routing: `notify.newBooks`, `notify.xray` and
/// `notify.admin`, each `every`, `phone` or neither.
pub fn alerting(prefs: &dyn Fn(&str) -> Option<String>, form: &str) -> Vec<&'static str> {
    let kinds: [(&str, &[&'static str]); 3] = [
        ("newBooks", &["book", "books"]),
        ("xray", &["xray"]),
        ("admin", &["admin", "reply"]),
    ];
    kinds
        .iter()
        .filter(|(name, _)| match prefs(&format!("notify.{name}")).as_deref() {
            Some("every") => true,
            Some("phone") => form == "phone",
            _ => false,
        })
        .flat_map(|(_, kinds)| kinds.iter().copied())
        .collect()
}

/// `PushDevices.due`: what to send `device` from `items` now, and how far that reaches. News it hasn't been sent, of
/// kinds the reader routes to it, still unread; nothing in quiet hours, or while the reader reads unless they asked
/// for alerts then. More than three at once become one count.
pub fn due(
    device: &Device,
    items: &[Item],
    prefs: &dyn Fn(&str) -> Option<String>,
    last_read_at: i64,
    now: i64,
) -> Option<(Vec<Message>, i64)> {
    let allowed = alerting(prefs, &device.form);
    let mut fresh: Vec<&Item> = items
        .iter()
        .filter(|i| i.unread && i.at > device.pushed_through && allowed.contains(&i.kind.as_str()))
        .collect();
    fresh.sort_by_key(|i| i.at);
    let quiet_hours = prefs("notify.quiet").unwrap_or_else(|| "off".into());
    if fresh.is_empty() || quiet(device, &quiet_hours, now) {
        return None;
    }
    if prefs("notify.whileReading").as_deref() != Some("alert") && now - last_read_at < READING_SECONDS {
        return None;
    }
    let through = fresh.iter().map(|i| i.at).max()?;
    let messages = if fresh.len() <= 3 {
        fresh
            .iter()
            .map(|i| Message {
                id: i.id.clone(),
                kind: i.kind.clone(),
                title: i.title.clone(),
                body: i.body.clone(),
                book: i.book_id.clone(),
                at: i.at,
            })
            .collect()
    } else {
        vec![Message {
            id: format!("inbox-{through}"),
            kind: "inbox".into(),
            title: format!("{} new things in your Inbox", fresh.len()),
            body: fresh.last()?.title.clone(),
            book: None,
            at: through,
        }]
    };
    Some((messages, through))
}

/// The test message `pushTest` sends.
pub fn test_message(device: &Device, now: i64) -> Message {
    Message {
        id: format!("test-{now}"),
        kind: "test".into(),
        title: format!("Alerts work on {}", device.name),
        body: "News from your server will arrive here, even while WordPerch is closed.".into(),
        book: None,
        at: now,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(form: &str, offset: i64, through: i64) -> Device {
        Device {
            principal: "r".into(),
            id: "device-1".into(),
            name: "Pixel".into(),
            transport: "webpush".into(),
            endpoint: "https://push.example/x".into(),
            p256dh: None,
            auth: None,
            form: form.into(),
            utc_offset_minutes: offset,
            pushed_through: through,
            failures: 0,
        }
    }

    fn item(id: &str, kind: &str, at: i64) -> Item {
        Item {
            id: id.into(),
            kind: kind.into(),
            title: format!("{id} title"),
            body: String::new(),
            book_id: None,
            at,
            unread: true,
            waits_for: None,
        }
    }

    fn prefs(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| pairs.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v).to_owned())
    }

    const fn rules(relay_on: bool) -> Rules {
        Rules {
            relay_on,
            allow_private: false,
        }
    }

    #[test]
    fn devices_are_checked_in_kotlins_order() {
        let input = |transport: &str, endpoint: &str| DeviceInput {
            name: "  My\t phone ".into(),
            transport: transport.into(),
            endpoint: endpoint.into(),
            p256dh: None,
            auth: None,
            form: "phone".into(),
            utc_offset_minutes: 0,
        };
        let code = |r: Result<String>| match r {
            Err(Error::Failure(code)) => code,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            code(check("short", &input("webpush", "https://a.example"), rules(false))),
            "invalid_push_device"
        );
        assert_eq!(
            code(check("device-1", &input("webpush", "http://a.example"), rules(false))),
            "invalid_push_endpoint"
        );
        assert_eq!(
            code(check("device-1", &input("webpush", "https://a.example"), rules(false))),
            "invalid_push_device"
        );
        assert_eq!(
            code(check("device-1", &input("relay", "ab"), rules(false))),
            "push_relay_off"
        );
        assert_eq!(
            code(check("device-1", &input("relay", "ab"), rules(true))),
            "invalid_push_device"
        );
        assert_eq!(
            check("device-1", &input("relay", &"a1".repeat(32)), rules(true)).unwrap(),
            "My phone"
        );
        assert_eq!(
            code(check("device-1", &input("smoke", "x"), rules(true))),
            "invalid_push_device"
        );
        assert!(endpoint_form("https://u@a.example/", false).is_err());
        assert!(endpoint_form("https://a.example/#x", false).is_err());
        assert_eq!(
            endpoint_form("https://a.example:0443/x", false).unwrap().audience(),
            "https://a.example:443"
        );
        assert_eq!(
            endpoint_form("http://10.0.0.2/x", true).unwrap().audience(),
            "http://10.0.0.2"
        );
    }

    /// `pushMessages` in `tests/fixtures/crypto/webpush.json`: Kotlin's encoding of `PushMessage`, which every
    /// message this crate encrypts must repeat byte for byte.
    #[test]
    fn messages_are_written_as_kotlin_writes_them() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/crypto/webpush.json");
        let vectors: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for entry in vectors["pushMessages"].as_array().unwrap() {
            let json = entry["json"].as_str().unwrap();
            let message: Message = serde_json::from_str(json).unwrap();
            assert_eq!(serde_json::to_string(&message).unwrap(), json);
        }
    }

    #[test]
    fn quiet_hours_follow_the_devices_clock() {
        let at = |hour: i64| hour * 3600;
        assert!(quiet(&device("phone", 0, 0), "22-7", at(23)));
        assert!(quiet(&device("phone", 0, 0), "22-7", at(6)));
        assert!(!quiet(&device("phone", 0, 0), "22-7", at(7)));
        assert!(quiet(&device("phone", -120, 0), "22-7", at(1)));
        assert!(quiet(&device("phone", 0, 0), "9-17", at(9)));
        assert!(!quiet(&device("phone", 0, 0), "off", at(23)));
    }

    #[test]
    fn news_goes_where_the_reader_routes_it_and_many_become_a_count() {
        let routed = prefs(&[
            ("notify.newBooks", "phone"),
            ("notify.admin", "every"),
            ("notify.quiet", "off"),
        ]);
        let items = vec![
            item("b", "book", 20),
            item("r", "reply", 15),
            item("x", "xray", 12),
            item("old", "book", 5),
        ];
        let (sent, through) = due(&device("phone", 0, 10), &items, &routed, 0, 10_000).unwrap();
        assert_eq!(sent.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["r", "b"]);
        assert_eq!(through, 20);
        let (tablet, _) = due(&device("tablet", 0, 10), &items, &routed, 0, 10_000).unwrap();
        assert_eq!(tablet.len(), 1);
        assert!(due(&device("phone", 0, 10), &items, &routed, 10_000 - 60, 10_000).is_none());
        let many: Vec<Item> = (0..4).map(|n| item(&format!("n{n}"), "book", 30 + n)).collect();
        let (count, through) = due(&device("phone", 0, 10), &many, &routed, 0, 10_000).unwrap();
        assert_eq!(count[0].title, "4 new things in your Inbox");
        assert_eq!(count[0].body, "n3 title");
        assert_eq!((count[0].id.as_str(), through), ("inbox-33", 33));
    }
}
