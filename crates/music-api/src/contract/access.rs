use std::fmt::Debug;
use std::ops::Deref;

use wordperch_core::db::Db;

use crate::{Access, HELD_FOR, Place, Places};

const FILES: &str = "music-files";

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

pub fn only_the_readers_the_owner_chose_may_listen<D: Db, A: Access<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let allowed = |reader: &str, source: &str| held("allowed", A::allowed(tx, reader, source));
    let allow = |source: &str, readers: &[&str], now| {
        let readers: Vec<String> = readers.iter().map(|one| (*one).to_owned()).collect();
        held("allow", A::allow(tx, source, &readers, now))
    };
    assert!(!allowed("ann", FILES)?, "nobody listens before the owner says so");
    allow(FILES, &["ann"], 10)?;
    assert!(allowed("ann", FILES)?);
    assert!(!allowed("bob", FILES)?);
    assert!(!allowed("ann", "hello-music")?);
    allow("hello-music", &["ann", "bob"], 11)?;
    allow(FILES, &["bob"], 12)?;
    assert!(!allowed("ann", FILES)? && allowed("ann", "hello-music")?);
    assert_eq!(held("listeners", A::listeners(tx, FILES))?, ["bob"]);
    allow(FILES, &["bob", "nobody", "bob"], 13)?;
    assert_eq!(held("listeners", A::listeners(tx, FILES))?, ["bob"]);
    allow(FILES, &[], 14)?;
    assert_eq!(held("listeners", A::listeners(tx, FILES))?, Vec::<String>::new());
    Ok(())
}

pub fn one_reader_holds_a_place_at_a_time<D: Db, P: Places<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let place = |id: &str| Place {
        id: id.to_owned(),
        name: id.to_uppercase(),
        lost: false,
    };
    let choose = |reader: &str, id: &str, now| held("choose", P::choose(tx, reader, "remote", &place(id), now));
    let chosen = |reader: &str| held("chosen", P::chosen(tx, reader, "remote"));
    let taken = |reader: &str, now| held("taken", P::taken(tx, reader, "remote", now));
    assert_eq!(chosen("ann")?, None);
    assert!(choose("ann", "study", 100)?);
    assert_eq!(chosen("ann")?, Some(place("study")));
    assert_eq!(held("elsewhere", P::chosen(tx, "ann", "other"))?, None);
    assert!(!choose("bob", "study", 101)?, "another reader is using it");
    assert_eq!((chosen("bob")?, taken("bob", 101)?), (None, vec!["study".to_owned()]));
    assert_eq!(taken("ann", 101)?, Vec::<String>::new());
    assert!(choose("bob", "kitchen", 102)?);
    assert!(choose("ann", "hall", 103)?);
    assert!(choose("bob", "study", 104)?, "ann left it");
    held("used", P::used(tx, "bob", "remote", 1000))?;
    assert_eq!(taken("ann", 1000 + HELD_FOR)?, ["study"]);
    assert_eq!(taken("ann", 1001 + HELD_FOR)?, Vec::<String>::new());
    assert!(choose("ann", "study", 1001 + HELD_FOR)?, "nobody used it for hours");
    assert_eq!(chosen("bob")?, None);
    held("lost", P::lost(tx, "ann", "remote", 1100 + HELD_FOR))?;
    assert_eq!(
        chosen("ann")?,
        Some(Place {
            lost: true,
            ..place("study")
        })
    );
    assert!(choose("ann", "study", 1101 + HELD_FOR)?);
    assert_eq!(chosen("ann")?, Some(place("study")));
    held("leave", P::leave(tx, "ann", "remote"))?;
    assert_eq!(chosen("ann")?, None);
    Ok(())
}
