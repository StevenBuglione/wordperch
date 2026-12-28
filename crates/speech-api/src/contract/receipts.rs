use std::fmt::Debug;

use wordperch_core::db::Db;

use crate::{KEPT, LISTED, PAUSE, Payer, Receipt, Receipts, Sent};

const START: i64 = 1_800_000_000;
const TIDE: Sent<'static> = Sent {
    reader: "ann",
    book: "tide",
    speaker: "server",
    name: "voices.home:8880",
    destination: "voices.home:8880",
    payer: Payer::Owner,
    characters: 40,
};

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

fn sent<D: Db, R: Receipts<D>>(db: &D::Conn, sent: Sent<'_>, now: i64) -> Result<(), String>
where
    D::Failure: Debug,
{
    held("record", R::record(db, &sent, now))
}

fn listed<D: Db, R: Receipts<D>>(db: &D::Conn, reader: &str, now: i64) -> Result<Vec<Receipt>, String>
where
    D::Failure: Debug,
{
    held("recent", R::recent(db, reader, now))
}

pub fn a_stretch_of_listening_is_one_receipt<D: Db, R: Receipts<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    sent::<D, R>(db, TIDE, START)?;
    sent::<D, R>(db, Sent { characters: 25, ..TIDE }, START + 9)?;
    sent::<D, R>(db, Sent { characters: 5, ..TIDE }, START + 9 + PAUSE)?;
    let receipts = listed::<D, R>(db, "ann", START + 9 + PAUSE)?;
    let [one] = receipts.as_slice() else {
        return Err(format!("{receipts:?}"));
    };
    assert_eq!((one.passages, one.characters), (3, 70));
    assert_eq!((one.started_at, one.last_at), (START, START + 9 + PAUSE));
    assert_eq!(
        (one.book.as_str(), one.destination.as_str()),
        ("tide", "voices.home:8880")
    );
    assert_eq!(one.payer, Payer::Owner);
    Ok(())
}

pub fn a_pause_a_book_a_voice_or_an_address_starts_another<D: Db, R: Receipts<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    sent::<D, R>(db, TIDE, START)?;
    let later = START + PAUSE + 1;
    for (other, count) in [
        (TIDE, 2),
        (
            Sent {
                book: "lantern",
                ..TIDE
            },
            3,
        ),
        (
            Sent {
                speaker: "plugin.voices",
                ..TIDE
            },
            4,
        ),
        (
            Sent {
                destination: "elsewhere.home",
                ..TIDE
            },
            5,
        ),
        (
            Sent {
                payer: Payer::Reader,
                ..TIDE
            },
            6,
        ),
        (TIDE, 6),
    ] {
        sent::<D, R>(db, other, later)?;
        assert_eq!(listed::<D, R>(db, "ann", later)?.len(), count, "{other:?}");
    }
    Ok(())
}

pub fn receipts_are_each_readers_own<D: Db, R: Receipts<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    sent::<D, R>(db, TIDE, START)?;
    sent::<D, R>(db, Sent { reader: "bob", ..TIDE }, START)?;
    assert_eq!(listed::<D, R>(db, "ann", START)?.len(), 1);
    held("clear", R::clear(db, "ann"))?;
    assert_eq!(listed::<D, R>(db, "ann", START)?, []);
    assert_eq!(listed::<D, R>(db, "bob", START)?.len(), 1);
    Ok(())
}

pub fn receipts_are_kept_for_thirty_days<D: Db, R: Receipts<D>>(db: &D::Conn) -> Result<(), String>
where
    D::Failure: Debug,
{
    let most = i64::try_from(LISTED).unwrap_or(i64::MAX);
    for one in 0..=most {
        sent::<D, R>(db, TIDE, START + one * (PAUSE + 1))?;
    }
    let newest = START + most * (PAUSE + 1);
    let receipts = listed::<D, R>(db, "ann", newest)?;
    assert_eq!(receipts.len(), LISTED);
    assert_eq!(receipts.first().map(|one| one.last_at), Some(newest));
    held("expire", R::expire(db, newest + KEPT))?;
    assert_eq!(listed::<D, R>(db, "ann", newest)?.len(), 1);
    assert_eq!(listed::<D, R>(db, "ann", newest + KEPT + 1)?, []);
    held("expire", R::expire(db, newest + KEPT + 1))?;
    assert_eq!(listed::<D, R>(db, "ann", newest)?, []);
    Ok(())
}
