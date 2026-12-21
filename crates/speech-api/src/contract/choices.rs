use std::fmt::Debug;

use wordperch_core::db::Db;

use crate::{Choices, KeyChange, Service};

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

pub fn a_changed_destination_needs_a_new_yes<D: Db, C: Choices<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let allowed = |reader: &str, to: &str| held("allowed", C::allowed(db, reader, "server", to));
    assert!(!allowed("ann", "voices.home")?);
    held("allow", C::allow(db, "ann", "server", "voices.home", 10))?;
    assert!(allowed("ann", "voices.home")?);
    assert!(!allowed("ann", "elsewhere.home")?);
    assert!(!allowed("bob", "voices.home")?);
    held("allow again", C::allow(db, "ann", "server", "elsewhere.home", 11))?;
    assert!(allowed("ann", "elsewhere.home")?);
    assert!(!allowed("ann", "voices.home")?);
    held("withdraw", C::withdraw(db, "ann", "server"))?;
    assert!(!allowed("ann", "elsewhere.home")?);
    Ok(())
}

pub fn the_service_keeps_its_key_until_it_is_replaced<D: Db, C: Choices<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let key = || -> Result<Option<Vec<u8>>, String> {
        Ok(held("service", C::service(db))?.and_then(|saved| saved.sealed_key))
    };
    assert!(held("service", C::service(db))?.is_none());
    let mut service = Service {
        address: "http://voices.home:8880".to_owned(),
        voices: vec!["alto".to_owned()],
        ..Service::default()
    };
    held("save", C::save(db, &service, KeyChange::Set(b"sealed"), 10))?;
    assert_eq!(key()?.as_deref(), Some(&b"sealed"[..]));
    "small".clone_into(&mut service.model);
    held("save again", C::save(db, &service, KeyChange::Keep, 11))?;
    assert_eq!(key()?.as_deref(), Some(&b"sealed"[..]));
    assert_eq!(
        held("service", C::service(db))?.map(|saved| saved.service),
        Some(service.clone())
    );
    held("save without a key", C::save(db, &service, KeyChange::Remove, 12))?;
    assert_eq!(key()?, None);
    held("save", C::save(db, &service, KeyChange::Set(b"other"), 13))?;
    held("forget", C::forget(db))?;
    assert!(held("service", C::service(db))?.is_none());
    held("save", C::save(db, &service, KeyChange::Keep, 14))?;
    assert_eq!(key()?, None);
    Ok(())
}
