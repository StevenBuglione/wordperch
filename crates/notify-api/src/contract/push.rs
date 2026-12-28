use std::fmt::Debug;

use wordperch_core::db::Db;
use wordperch_core::language::Language;
use wordperch_reading_api::inbox::Item;

use super::{DAY, LAST_READ, NOW, OTHER, READER, SESSION, empty, held, refused, some};
use crate::push::{Device, DeviceInput, Owner, Push, Rules};

const SIGNED_IN: Owner<'static> = Owner {
    principal: READER,
    session: SESSION,
};

const RELAY_ON: Rules = Rules {
    relay_on: true,
    allow_private: false,
};

fn relay(name: &str, form: &str) -> DeviceInput {
    DeviceInput {
        name: name.to_owned(),
        transport: "relay".to_owned(),
        endpoint: "a1".repeat(32),
        p256dh: None,
        auth: None,
        form: form.to_owned(),
        utc_offset_minutes: -300,
        language: None,
    }
}

fn web(endpoint: &str) -> DeviceInput {
    DeviceInput {
        transport: "webpush".to_owned(),
        endpoint: endpoint.to_owned(),
        ..relay("Laptop", "computer")
    }
}

fn item(id: &str, kind: &str, at: i64) -> Item {
    Item {
        id: id.to_owned(),
        kind: kind.to_owned(),
        title: format!("{id} title"),
        body: String::new(),
        book_id: None,
        at,
        unread: true,
        waits_for: None,
        device_id: None,
        helper_id: None,
    }
}

fn found<D, N>(db: &D::Conn, principal: &str, id: &str) -> Result<Device, String>
where
    D: Db,
    D::Error: Debug,
    N: Push<D>,
{
    some(id, held(id, N::device(db, principal, id))?)
}

pub fn a_device_is_saved_listed_and_removed_by_its_reader<D, N>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    N: Push<D>,
{
    assert!(N::valid_device("device-phone"));
    assert!(!N::valid_device("short"));
    assert!(!N::valid_device("device phone"));
    held(
        "save the phone",
        N::save(
            db,
            SIGNED_IN,
            "device-phone",
            &relay("  My\t phone ", "phone"),
            RELAY_ON,
            NOW,
        ),
    )?;
    held(
        "save the tablet",
        N::save(
            db,
            SIGNED_IN,
            "device-tablet",
            &relay("Tablet", "tablet"),
            RELAY_ON,
            NOW,
        ),
    )?;
    let phone = found::<D, N>(db, READER, "device-phone")?;
    assert_eq!((phone.name.as_str(), phone.transport.as_str()), ("My phone", "relay"));
    assert_eq!((phone.form.as_str(), phone.utc_offset_minutes), ("phone", -300));
    assert_eq!((phone.pushed_through, phone.failures), (NOW, 0));
    held(
        "rename the phone",
        N::save(
            db,
            SIGNED_IN,
            "device-phone",
            &relay("Kitchen phone", "phone"),
            RELAY_ON,
            NOW + 5,
        ),
    )?;
    let mut names: Vec<String> = held("devices", N::for_principal(db, READER))?
        .into_iter()
        .map(|d| d.name)
        .collect();
    names.sort();
    assert_eq!(names, ["Kitchen phone", "Tablet"]);
    assert!(held("another reader's device", N::device(db, OTHER, "device-phone"))?.is_none());
    assert!(held("another reader's devices", N::for_principal(db, OTHER))?.is_empty());
    held("remove by another reader", N::remove(db, OTHER, "device-phone"))?;
    assert_eq!(held("devices kept", N::for_principal(db, READER))?.len(), 2);
    held("remove the phone", N::remove(db, READER, "device-phone"))?;
    assert!(held("removed phone", N::device(db, READER, "device-phone"))?.is_none());
    held("remove every device", N::remove_all(db, READER))?;
    assert!(held("no devices", N::for_principal(db, READER))?.is_empty());
    Ok(())
}

const RELAY_OFF: Rules = Rules {
    relay_on: false,
    allow_private: false,
};

fn invalid_devices() -> Vec<(&'static str, &'static str, DeviceInput, Rules, &'static str)> {
    let phone = relay("Phone", "phone");
    let device = "invalid_push_device";
    vec![
        ("a short id", "short", phone.clone(), RELAY_ON, device),
        (
            "a relay that is off",
            "device-phone",
            phone.clone(),
            RELAY_OFF,
            "push_relay_off",
        ),
        (
            "a relay token that is not hex",
            "device-phone",
            DeviceInput {
                endpoint: "zz".repeat(32),
                ..phone.clone()
            },
            RELAY_ON,
            device,
        ),
        ("a blank name", "device-phone", relay(" \t ", "phone"), RELAY_ON, device),
        (
            "an unknown form",
            "device-phone",
            relay("Phone", "watch"),
            RELAY_ON,
            device,
        ),
        (
            "an offset past fourteen hours",
            "device-phone",
            DeviceInput {
                utc_offset_minutes: 15 * 60,
                ..phone.clone()
            },
            RELAY_ON,
            device,
        ),
        (
            "a plain http endpoint",
            "device-laptop",
            web("http://push.example.test/x"),
            RELAY_ON,
            "invalid_push_endpoint",
        ),
        (
            "web push without its keys",
            "device-laptop",
            web("https://push.example.test/x"),
            RELAY_ON,
            device,
        ),
        (
            "an unknown transport",
            "device-laptop",
            DeviceInput {
                transport: "smoke".to_owned(),
                ..phone
            },
            RELAY_ON,
            device,
        ),
    ]
}

pub fn a_device_is_refused_until_it_is_valid<D, N>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    N: Push<D>,
{
    let save = |id: &str, input: &DeviceInput, rules: Rules| N::save(db, SIGNED_IN, id, input, rules, NOW);
    for (step, id, input, rules, code) in invalid_devices() {
        refused(step, save(id, &input, rules), code)?;
    }
    assert!(held("nothing saved", N::for_principal(db, READER))?.is_empty());
    refused(
        "an endpoint with a user",
        N::endpoint_form("https://u@push.example.test/", false),
        "invalid_push_endpoint",
    )?;
    let endpoint = held("endpoint", N::endpoint_form("https://push.example.test:0443/x", false))?;
    assert_eq!(endpoint.audience(), "https://push.example.test:443");
    let private = held("private endpoint", N::endpoint_form("http://10.0.0.2/x", true))?;
    assert_eq!(private.audience(), "http://10.0.0.2");
    for n in 0..20 {
        held(
            "fill the devices",
            save(&format!("device-{n:02}"), &relay("Phone", "phone"), RELAY_ON),
        )?;
    }
    refused(
        "a twenty-first device",
        save("device-extra", &relay("Phone", "phone"), RELAY_ON),
        "too_many_push_devices",
    )?;
    held(
        "save a device already kept",
        save("device-07", &relay("Seventh", "phone"), RELAY_ON),
    )?;
    assert_eq!(found::<D, N>(db, READER, "device-07")?.name, "Seventh");
    Ok(())
}

pub fn devices_keep_their_marks_until_they_fail_or_lose_their_sign_in<D, N>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    N: Push<D>,
{
    let start = NOW - 1000;
    held(
        "save the phone",
        N::save(db, SIGNED_IN, "device-phone", &relay("Phone", "phone"), RELAY_ON, start),
    )?;
    held(
        "save a device with no sign-in",
        N::save(
            db,
            Owner {
                principal: OTHER,
                session: &[11],
            },
            "device-other",
            &relay("Phone", "phone"),
            RELAY_ON,
            start,
        ),
    )?;
    held(
        "save a device unused for months",
        N::save(
            db,
            SIGNED_IN,
            "device-stale",
            &relay("Old", "phone"),
            RELAY_ON,
            NOW - 61 * DAY,
        ),
    )?;
    let phone = found::<D, N>(db, READER, "device-phone")?;
    held("delivered", N::delivered(db, &phone, NOW - 500, NOW))?;
    held("delivered earlier", N::delivered(db, &phone, NOW - 900, NOW))?;
    assert_eq!(found::<D, N>(db, READER, "device-phone")?.pushed_through, NOW - 500);
    held("fail", N::failed(db, &phone, &"x".repeat(300)))?;
    held("fail again", N::failed(db, &phone, "gone away"))?;
    assert_eq!(found::<D, N>(db, READER, "device-phone")?.failures, 2);
    held("delivered again", N::delivered(db, &phone, NOW - 400, NOW))?;
    assert_eq!(found::<D, N>(db, READER, "device-phone")?.failures, 0);
    assert_eq!(held("principals", N::principals(db, NOW))?, [READER]);
    assert!(held("no sign-in", N::device(db, OTHER, "device-other"))?.is_none());
    assert!(held("stale", N::device(db, READER, "device-stale"))?.is_none());
    for _ in 0..20 {
        held("fail for good", N::failed(db, &phone, "unreachable"))?;
    }
    empty(
        "principals after failures",
        &held("principals after failures", N::principals(db, NOW))?,
    );
    assert!(held("failed phone", N::device(db, READER, "device-phone"))?.is_none());
    Ok(())
}

pub fn news_is_due_when_the_reader_is_away_and_routed_to_the_device<D, N>(db: &D::Conn) -> Result<(), String>
where
    D: Db,
    D::Error: Debug,
    D::Failure: Debug,
    N: Push<D>,
{
    assert_eq!(held("last read", N::last_read_at(db, READER))?, LAST_READ);
    assert_eq!(held("never read", N::last_read_at(db, OTHER))?, 0);
    held(
        "save the phone",
        N::save(
            db,
            SIGNED_IN,
            "device-phone",
            &relay("Phone", "phone"),
            RELAY_ON,
            NOW - 1000,
        ),
    )?;
    let phone = found::<D, N>(db, READER, "device-phone")?;
    let routed = |name: &str| match name {
        "notify.newBooks" => Some("phone".to_owned()),
        "notify.admin" => Some("every".to_owned()),
        "notify.quiet" => Some("off".to_owned()),
        _ => None,
    };
    let items = [
        item("book-new", "book", NOW - 100),
        item("reply", "reply", NOW - 200),
        item("xray", "xray", NOW - 150),
        item("old", "book", NOW - 2000),
    ];
    assert!(N::due(&phone, &items, &routed, LAST_READ, NOW).is_none());
    let later = NOW + 3600;
    let (sent, through) = some("due later", N::due(&phone, &items, &routed, LAST_READ, later))?;
    let ids: Vec<&str> = sent.iter().map(|m| m.id.as_str()).collect();
    assert_eq!((ids, through), (vec!["reply", "book-new"], NOW - 100));
    let reading = |name: &str| match name {
        "notify.whileReading" => Some("alert".to_owned()),
        other => routed(other),
    };
    assert!(N::due(&phone, &items, &reading, LAST_READ, NOW).is_some());
    let tablet = Device {
        form: "tablet".to_owned(),
        ..phone.clone()
    };
    let (tablet_sent, _) = some("tablet", N::due(&tablet, &items, &routed, LAST_READ, later))?;
    assert_eq!(tablet_sent.len(), 1);
    let many: Vec<Item> = (0..4).map(|n| item(&format!("n{n}"), "book", NOW - 50 + n)).collect();
    let (count, many_through) = some("many", N::due(&phone, &many, &routed, LAST_READ, later))?;
    let first = some("the count", count.first())?;
    assert_eq!(first.title, "4 new things in your Inbox");
    assert_eq!((first.body.as_str(), many_through), ("n3 title", NOW - 47));
    let spanish = Device {
        language: Language::Spanish,
        ..phone.clone()
    };
    let (count, _) = some("many in Spanish", N::due(&spanish, &many, &routed, LAST_READ, later))?;
    assert_eq!(
        some("the count", count.first())?.title,
        "4 novedades en tu bandeja de entrada"
    );
    let test = N::test_message(&phone, NOW);
    assert_eq!(
        (test.kind.as_str(), test.title.as_str()),
        ("test", "Alerts work on Phone")
    );
    assert_eq!((test.id, test.at, test.book), (format!("test-{NOW}"), NOW, None));
    assert_eq!(
        N::test_message(&spanish, NOW).title,
        "Las notificaciones funcionan en Phone"
    );
    Ok(())
}
