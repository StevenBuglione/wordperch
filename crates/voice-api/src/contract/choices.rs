use wordperch_core::db::Db;

use crate::{Choices, Chosen, KeyChange, Service};

fn done<T, F: std::fmt::Debug>(result: Result<T, F>) -> T {
    result.unwrap_or_else(|failure| unreachable!("the store answered {failure:?}"))
}

pub fn a_reader_agrees_to_one_destination_at_a_time<D: Db<Failure: std::fmt::Debug>, C: Choices<D>>(db: &D::Conn) {
    let allowed = |who: &str, to: &str| done(C::allowed(db, who, "server", to));
    assert!(!allowed("ann", "voice.example"));
    done(C::allow(db, "ann", "server", "voice.example", 1));
    assert!(allowed("ann", "voice.example") && !allowed("bob", "voice.example"));
    assert!(!allowed("ann", "other.example"), "a new destination asks again");
    done(C::allow(db, "ann", "server", "other.example", 2));
    assert!(allowed("ann", "other.example") && !allowed("ann", "voice.example"));
    done(C::withdraw(db, "ann", "server"));
    assert!(!allowed("ann", "other.example"));
}

pub fn the_key_stays_until_it_is_replaced_or_removed<D: Db<Failure: std::fmt::Debug>, C: Choices<D>>(db: &D::Conn) {
    let key = || done(C::service(db)).and_then(|saved| saved.sealed_key);
    assert_eq!(done(C::service(db)), None);
    let service = Service {
        address: "https://voice.example".into(),
        model: "talker".into(),
        ..Service::default()
    };
    done(C::save(db, &service, KeyChange::Set(b"sealed"), 1));
    assert_eq!(done(C::service(db)).map(|saved| saved.service), Some(service.clone()));
    assert_eq!(key().as_deref(), Some(b"sealed".as_slice()));
    done(C::save(db, &service, KeyChange::Keep, 2));
    assert!(key().is_some());
    done(C::save(db, &service, KeyChange::Remove, 3));
    assert_eq!(key(), None);
    done(C::save(db, &service, KeyChange::Set(b"again"), 4));
    done(C::forget(db));
    assert_eq!(done(C::service(db)), None);
    done(C::save(db, &service, KeyChange::Keep, 5));
    assert_eq!(key(), None, "forgetting the service forgets its key");
}

pub fn each_reader_picks_an_agent_and_the_owner_picks_the_first<D: Db<Failure: std::fmt::Debug>, C: Choices<D>>(
    db: &D::Conn,
) {
    let chosen = |agent: &str, voice: Option<&str>| Chosen {
        agent: agent.into(),
        voice: voice.map(str::to_owned),
    };
    assert_eq!((done(C::chosen(db, "ann")), done(C::first(db))), (None, None));
    done(C::choose(db, "ann", &chosen("server", Some("alto")), 1));
    done(C::choose(db, "ann", &chosen("hello-talk", None), 2));
    assert_eq!(done(C::chosen(db, "ann")), Some(chosen("hello-talk", None)));
    assert_eq!(done(C::chosen(db, "bob")), None);
    done(C::set_first(db, Some("server")));
    assert_eq!(done(C::first(db)).as_deref(), Some("server"));
    done(C::set_first(db, None));
    assert_eq!(done(C::first(db)), None);
}

#[macro_export]
macro_rules! voice_choices_contract {
    ($db:ty, $choices:ty, $fresh:expr) => {
        $crate::voice_choices_contract!(@each $db, $choices, $fresh;
            a_reader_agrees_to_one_destination_at_a_time,
            the_key_stays_until_it_is_replaced_or_removed,
            each_reader_picks_an_agent_and_the_owner_picks_the_first,
        );
    };
    (@each $db:ty, $choices:ty, $fresh:expr; $($check:ident),* $(,)?) => {
        $(
            #[test]
            fn $check() {
                $crate::contract::$check::<$db, $choices>(&$fresh);
            }
        )*
    };
}
