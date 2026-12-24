use std::fmt::Debug;

use wordperch_core::db::Db;
use wordperch_crypto::copies::SetKey;
use wordperch_crypto::tink::{Aead, Keyset};

use crate::{Choices, Confirmed, Last, Opened, Place, Problem, Ready, Sent, Shown};

fn keys() -> Aead {
    Keyset::generate().and_then(|keyset| keyset.aead()).expect("a key")
}

fn place(bucket: &str) -> Place {
    Place {
        address: "https://storage.example".to_owned(),
        bucket: bucket.to_owned(),
        region: "synthetic-1".to_owned(),
        key_id: "SYNTHETICKEY".to_owned(),
        secret: "synthetic-secret".to_owned(),
    }
}

fn end(shown: &Shown) -> String {
    shown.0.end().to_string()
}

fn opened<D: Db, C: Choices<D>>(db: &D::Conn, keys: &Aead) -> Opened
where
    D::Failure: Debug,
{
    match C::open(db, keys).expect("the settings") {
        Ready::On(opened) => *opened,
        other @ (Ready::Off | Ready::Locked) => unreachable!("{other:?}"),
    }
}

fn sent(number: i64, at: i64) -> Sent {
    Sent {
        last: Last {
            number,
            copy: format!("copy-{number}"),
            name: format!("wordperch-{number}"),
            made_at: at,
            sent_at: at + 5,
            bytes: 77,
        },
        earlier_gone: false,
    }
}

pub fn nothing_is_copied_until_the_recovery_key_is_confirmed<D: Db, C: Choices<D>>(db: &D::Conn)
where
    D::Failure: Debug,
{
    let keys = keys();
    assert_eq!(C::status(db).expect("nothing"), None);
    assert!(matches!(C::open(db, &keys).expect("nothing"), Ready::Off));
    assert_eq!(
        C::confirm(db, &keys, "ABCD", 1).expect("nothing"),
        Confirmed::NothingToConfirm
    );
    let first = C::enter(db, &keys, &place("one")).expect("entered").expect("a key");
    let status = C::status(db).expect("a status").expect("set up");
    assert_eq!((status.on, status.unconfirmed), (false, true));
    assert!(matches!(C::open(db, &keys).expect("unconfirmed"), Ready::Off));
    let second = C::enter(db, &keys, &place("one"))
        .expect("entered")
        .expect("another key");
    assert_ne!(*first.0.written(), *second.0.written());
    assert_eq!(
        C::confirm(db, &keys, &end(&first), 1).expect("read"),
        Confirmed::Mistyped
    );
    let typed = format!(" {} ", end(&second).to_lowercase());
    assert_eq!(C::confirm(db, &keys, &typed, 1).expect("read"), Confirmed::Done);
    assert_eq!(
        C::confirm(db, &keys, &typed, 1).expect("read"),
        Confirmed::NothingToConfirm
    );
    let opened = opened::<D, C>(db, &keys);
    assert_eq!(opened.place, place("one"));
    let made = SetKey::new(&second.0, &opened.set.id).expect("a key");
    assert_eq!(opened.set.key.as_bytes(), made.as_bytes());
    assert!(opened.former.is_empty());
}

pub fn a_changed_key_keeps_the_copies_and_another_bucket_starts_over<D: Db, C: Choices<D>>(db: &D::Conn)
where
    D::Failure: Debug,
{
    let keys = keys();
    let shown = C::enter(db, &keys, &place("one")).expect("entered").expect("a key");
    C::confirm(db, &keys, &end(&shown), 1).expect("confirmed");
    let set = opened::<D, C>(db, &keys).set.id;
    assert_eq!(C::begin(db, &set, 9).expect("a number"), Some(1));
    assert_eq!(C::begin(db, "another", 9).expect("no number"), None);
    assert!(C::sent(db, &set, &sent(1, 100)).expect("kept"));
    assert!(!C::sent(db, "another", &sent(2, 100)).expect("not kept"));
    C::failed(db, Problem::KeyRefused, 200).expect("noted");
    C::failed(db, Problem::Unreachable, 300).expect("noted");
    let trouble = C::status(db).expect("a status").and_then(|status| status.trouble);
    let trouble = trouble.expect("trouble");
    assert_eq!((trouble.problem, trouble.since), (Problem::Unreachable, 200));

    let changed = Place {
        secret: "another secret".to_owned(),
        ..place("one")
    };
    assert!(C::enter(db, &keys, &changed).expect("entered").is_none());
    let status = C::status(db).expect("a status").expect("set up");
    assert_eq!((status.trouble, status.tried_at), (None, None));
    assert_eq!(status.last, Some(sent(1, 100).last));
    assert_eq!(opened::<D, C>(db, &keys).place, changed);

    assert!(C::enter(db, &keys, &place("two")).expect("entered").is_none());
    let status = C::status(db).expect("a status").expect("set up");
    assert_eq!(status.last, None);
    assert_eq!(opened::<D, C>(db, &keys).set.id, set, "the recovery key stays the same");
    assert_eq!(
        C::begin(db, &set, 9).expect("a number"),
        Some(2),
        "numbers never start over"
    );
}

pub fn a_new_recovery_key_replaces_the_old_one_once_it_is_confirmed<D: Db, C: Choices<D>>(db: &D::Conn)
where
    D::Failure: Debug,
{
    let keys = keys();
    assert!(C::renew(db, &keys).expect("nothing to renew").is_none());
    let shown = C::enter(db, &keys, &place("one")).expect("entered").expect("a key");
    C::confirm(db, &keys, &end(&shown), 1).expect("confirmed");
    let before = opened::<D, C>(db, &keys).set;
    let new = C::renew(db, &keys).expect("renewed").expect("a key");
    assert_eq!(
        opened::<D, C>(db, &keys).set.id,
        before.id,
        "until then copies use the old key"
    );
    let gone = Sent {
        earlier_gone: true,
        ..sent(1, 100)
    };
    C::sent(db, &before.id, &gone).expect("kept");
    let status = C::status(db).expect("a status").expect("set up");
    assert_eq!((status.on, status.unconfirmed, status.gone_at), (true, true, Some(105)));
    assert_eq!(C::confirm(db, &keys, &end(&new), 2).expect("read"), Confirmed::Done);
    let now = opened::<D, C>(db, &keys);
    assert_ne!(now.set.id, before.id);
    let former: Vec<&str> = now.former.iter().map(|set| set.id.as_str()).collect();
    assert_eq!(former, [before.id.as_str()]);
    let status = C::status(db).expect("a status").expect("set up");
    assert_eq!((status.last, status.gone_at), (None, None));
    C::emptied(db, &before.id).expect("removed");
    assert!(opened::<D, C>(db, &keys).former.is_empty());
    C::forget(db).expect("turned off");
    assert_eq!(C::status(db).expect("nothing"), None);
}

pub fn a_restore_without_storage_says_so_until_it_is_set_up_again<D: Db, C: Choices<D>>(db: &D::Conn)
where
    D::Failure: Debug,
{
    let keys = keys();
    assert!(!C::lost(db).expect("read"));
    assert!(C::restored(db).expect("read"));
    assert!(C::lost(db).expect("read"));
    C::enter(db, &keys, &place("copies")).expect("read");
    assert!(!C::lost(db).expect("read"));
    assert!(
        !C::restored(db).expect("read"),
        "a storage that is still set up keeps copying"
    );
    C::forget(db).expect("read");
    assert!(!C::lost(db).expect("read"), "the owner chose to stop");
}
