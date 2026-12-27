use std::fmt::Debug;
use std::ops::Deref;

use wordperch_core::db::Db;

mod shelf;
mod spoken;
mod watch;

pub use shelf::Lab;
use shelf::{Bench, clip, film, typed};
pub use spoken::subtitles_belong_to_one_copy_and_go_with_it;
pub use watch::{
    a_film_tells_what_is_in_its_file, a_folder_can_be_kept_from_a_reader,
    a_place_outlives_the_plugin_that_had_the_film, an_episode_borrows_the_pictures_it_lacks,
    an_episode_given_another_number_stays_the_same, films_and_series_stand_in_order_for_who_may_watch,
    the_next_episode_follows_the_last_one,
};

use crate::{Ages, Changes, GROWN_UP, Relation, Saved, Subject};

pub const BOOK: &str = "book-1";
pub const OTHER_BOOK: &str = "book-2";
pub const CONNECTION: &str = "home";
pub const SERIES: &str = "9";
pub const READER: &str = "ann";
pub const OTHER_READER: &str = "bob";

const FILES: &str = "video-files";
const OTHER_FILES: &str = "video-more";

pub fn a_link_stays_and_finds_the_trailer_again<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::new(tx);
    bench.begin(FILES, &[READER])?;
    bench.change(FILES, vec![film("f", "The Harbour", 2020, &[]), clip("t", "f")], &[])?;
    let found = bench.search("harbour")?;
    let book = Subject::Book(BOOK.to_owned());
    let harbour = found.first().ok_or("a film in the list can be found")?;
    let link = bench.link(&book, &shelf::known(&harbour.id))?;
    assert!(matches!(link, Saved::Link(_)), "{link:?}");
    let trailer = bench.trailer(READER, &book)?.ok_or("a linked film has its trailer")?;
    assert_eq!((trailer.source.as_str(), trailer.item.as_str()), (FILES, "t"));

    bench.keep_only(&[])?;
    assert_eq!(
        bench.trailer(READER, &book)?,
        None,
        "a removed plugin has nothing to play"
    );
    let shown = bench.films(READER, &book)?;
    assert_eq!(
        shown.first().map(|film| (film.title.as_str(), film.trailer)),
        Some(("The Harbour", false)),
        "the link stays"
    );

    bench.change(
        FILES,
        vec![film("again", "The Harbour", 2020, &[]), clip("t2", "again")],
        &[],
    )?;
    let trailer = bench.trailer(READER, &book)?.ok_or("the trailer is found again")?;
    assert_eq!(trailer.item, "t2");
    Ok(())
}

pub fn an_identifier_joins_and_a_name_alone_only_suggests<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::new(tx);
    bench.begin(FILES, &[READER])?;
    let (one, other) = (Subject::Book(BOOK.to_owned()), Subject::Book(OTHER_BOOK.to_owned()));
    bench.link(&one, &typed("The Harbour", Some(2020), Some("tt0000001")))?;
    bench.link(&other, &typed("Low Tide", Some(1999), None))?;
    let films = vec![
        film("f", "Harbour, The", 2020, &["tt0000001"]),
        clip("t", "f"),
        film("g", "Low tide!", 1999, &[]),
        clip("u", "g"),
        film("h", "Another Harbour", 1950, &["tt0000001"]),
    ];
    bench.change(FILES, films, &[])?;
    let found = bench.trailer(READER, &one)?.ok_or("the identifier joins them")?;
    assert_eq!(found.item, "t");
    assert_eq!(bench.trailer(READER, &other)?, None, "a name alone joins nothing");
    let link = bench.links(&other)?.remove(0);
    let suggested = link.suggested.first().ok_or("the film of that name is suggested")?;
    assert_eq!(suggested.trailers, 1);
    let changed = bench.relink(&link.id, &shelf::known(&suggested.id))?;
    assert!(matches!(changed, Saved::Link(_)), "{changed:?}");
    assert!(bench.trailer(READER, &other)?.is_some());
    Ok(())
}

pub fn a_series_link_covers_its_books_until_it_is_removed<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::new(tx);
    bench.begin(FILES, &[READER])?;
    bench.change(
        FILES,
        vec![film("f", "The Harbour", 2020, &["tt0000001"]), clip("t", "f")],
        &[],
    )?;
    let series = Subject::Series {
        connection: CONNECTION.to_owned(),
        series: SERIES.to_owned(),
    };
    let wanted = typed("The Harbour", Some(2020), Some("tt0000001"));
    let Saved::Link(link) = bench.link(&series, &wanted)? else {
        return Err("the series is linked".to_owned());
    };
    assert_eq!(bench.link(&series, &wanted)?, Saved::Already);
    assert_eq!(bench.books(READER)?, [BOOK, OTHER_BOOK]);
    assert_eq!(bench.books(OTHER_READER)?, Vec::<String>::new());
    let mut loosely = wanted;
    loosely.relation = Relation::LooselyBased;
    bench.relink(&link, &loosely)?;
    let relation = bench.links(&series)?.first().map(|link| link.relation);
    assert_eq!(relation, Some(Relation::LooselyBased));
    assert!(bench.unlink(&link)? && !bench.unlink(&link)?);
    assert_eq!(bench.books(READER)?, Vec::<String>::new());
    assert_eq!(bench.relink(&link, &loosely)?, Saved::NoSuchLink);
    assert_eq!(bench.link(&series, &shelf::known("nothing"))?, Saved::NoSuchFilm);
    Ok(())
}

pub fn only_who_may_watch_is_shown_a_trailer<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::new(tx);
    bench.begin(FILES, &[READER])?;
    let mut adult = film("f", "The Harbour", 2020, &["tt0000001"]);
    adult.item.minimum_age = Some(18);
    bench.change(FILES, vec![adult, clip("t", "f")], &[])?;
    let book = Subject::Book(BOOK.to_owned());
    bench.link(&book, &typed("The Harbour", Some(2020), Some("tt0000001")))?;
    let trailer = bench.trailer(READER, &book)?.ok_or("its readers may watch")?;
    let below = |below, unknown| Some(Ages { below, unknown });
    assert!(bench.may_go_on(READER, None, &trailer)?);
    assert!(bench.may_go_on(READER, below(19, false), &trailer)?);
    let grown_up = below(GROWN_UP, true);
    assert!(
        !bench.may_go_on(READER, grown_up, &trailer)?,
        "a shared screen never shows films for adults"
    );
    bench.change(FILES, vec![film("f", "The Harbour", 2020, &["tt0000001"])], &[])?;
    assert!(bench.may_go_on(READER, below(6, true), &trailer)?);
    assert!(
        !bench.may_go_on(READER, below(6, false), &trailer)?,
        "an unknown age isn't an age of 0"
    );
    assert_eq!(bench.trailer(OTHER_READER, &book)?, None);
    bench.allow(FILES, &[OTHER_READER])?;
    assert_eq!(bench.viewers(FILES)?, [OTHER_READER]);
    assert!(!bench.may_go_on(READER, None, &trailer)?, "taken away while it plays");
    bench.begin(FILES, &[READER])?;
    assert_eq!(
        bench.viewers(FILES)?,
        [OTHER_READER],
        "a plugin that comes back keeps what was decided"
    );
    Ok(())
}

pub fn an_unknown_age_counts_as_too_high<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::sharing(tx, &[FILES, OTHER_FILES]);
    bench.begin(FILES, &[READER])?;
    bench.begin(OTHER_FILES, &[READER])?;
    let named = |age| {
        let mut one = film("f", "The Harbour", 2020, &["tt0000001"]);
        one.item.minimum_age = age;
        shelf::playing(one)
    };
    let limited = Some(Ages {
        below: 16,
        unknown: false,
    });
    let (book, nowhere) = (Subject::Book(BOOK.to_owned()), Subject::Book(OTHER_BOOK.to_owned()));
    bench.link(&book, &typed("The Harbour", Some(2020), Some("tt0000001")))?;
    bench.link(&nowhere, &typed("Low Tide", Some(1999), None))?;
    assert_eq!(bench.films(READER, &nowhere)?.len(), 1);
    assert_eq!(
        bench.films_for(READER, limited, &nowhere)?,
        [],
        "a film that isn't here has no known age"
    );

    bench.change(FILES, vec![named(None), clip("t", "f")], &[])?;
    let film = bench.films(READER, &book)?.remove(0).work;
    let trailer = bench
        .trailer(READER, &book)?
        .ok_or("its reader without a limit may watch")?;
    let hidden = |step: &str| -> Result<(), String> {
        assert_eq!(bench.films_for(READER, limited, &book)?, [], "{step}");
        assert_eq!(bench.playable(READER, limited, &film)?, None, "{step}");
        assert!(!bench.may_go_on(READER, limited, &trailer)?, "{step}");
        Ok(())
    };
    hidden("no age")?;

    let mut child = clip("t", "f");
    child.item.minimum_age = Some(0);
    bench.change(FILES, vec![child], &[])?;
    hidden("a trailer for everyone says nothing about its film")?;

    bench.change(OTHER_FILES, vec![named(Some(12))], &[])?;
    assert_eq!(bench.films_for(READER, limited, &book)?.len(), 1);
    let played = bench
        .playable(READER, limited, &film)?
        .ok_or("the copy whose age is known")?;
    assert_eq!(played.source, OTHER_FILES, "never the copy without an age");

    bench.change(OTHER_FILES, vec![named(Some(18))], &[])?;
    bench.change(FILES, vec![named(Some(12))], &[])?;
    hidden("the higher age wins")?;
    Ok(())
}

pub fn a_list_changes_only_what_changed<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::new(tx);
    bench.begin(FILES, &[READER])?;
    let films = vec![film("f", "One", 2020, &[]), clip("t", "f"), film("g", "Two", 2021, &[])];
    bench.change(FILES, films, &[])?;
    let known: Vec<String> = bench.known(FILES)?.into_keys().collect();
    assert_eq!(known, ["f", "g", "t"]);
    bench.change(FILES, vec![film("f", "One again", 2020, &[])], &["g"])?;
    let titles: Vec<String> = bench.search("")?.into_iter().map(|film| film.identity.title).collect();
    assert_eq!(titles, ["One again"], "a film nobody linked goes with its last copy");
    held("no change", V::change(tx, FILES, &Changes::default(), 9))?;
    Ok(())
}

fn held<T, E: Debug>(step: &str, result: Result<T, E>) -> Result<T, String> {
    result.map_err(|error| format!("{step}: {error:?}"))
}

#[macro_export]
macro_rules! video_contract {
    ($db:ty, $video:ty, $fresh:expr, $begin:expr) => {
        $crate::video_contract!(@each $db, $video, $fresh, $begin;
            a_link_stays_and_finds_the_trailer_again,
            an_identifier_joins_and_a_name_alone_only_suggests,
            a_series_link_covers_its_books_until_it_is_removed,
            only_who_may_watch_is_shown_a_trailer,
            an_unknown_age_counts_as_too_high,
            a_list_changes_only_what_changed,
            films_and_series_stand_in_order_for_who_may_watch,
            a_place_outlives_the_plugin_that_had_the_film,
            the_next_episode_follows_the_last_one,
            an_episode_given_another_number_stays_the_same,
            an_episode_borrows_the_pictures_it_lacks,
            a_folder_can_be_kept_from_a_reader,
            a_film_tells_what_is_in_its_file,
            subtitles_belong_to_one_copy_and_go_with_it
        );
    };
    (@each $db:ty, $video:ty, $fresh:expr, $begin:expr; $($name:ident),+) => {
        $(
            #[test]
            fn $name() {
                let mut db = $fresh;
                let tx = $begin(&mut db);
                $crate::contract::$name::<$db, $video>(&tx).unwrap();
            }
        )+
    };
}
