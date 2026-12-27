use std::fmt::Debug;
use std::ops::Deref;

use wordperch_core::db::Db;

use super::shelf::{Bench, Lab, clip, film, playing};
use super::{BOOK, CONNECTION, FILES, OTHER_FILES, OTHER_READER, READER, held, shelf};
use crate::{
    Card, Contents, Description, Entry, FilePlace, Kind, Mark, Order, Page, Picture, PictureKind, Relation, Report,
    Shelf, Subject, Viewer,
};

const HOUR: u64 = 3_600_000;

fn part(id: &str, kind: Kind, of: &str, number: u32) -> Entry {
    let mut entry = film(id, &format!("Part {number}"), 2020, &[]);
    entry.item.kind = kind;
    entry.item.parent = Some(of.to_owned());
    entry.item.number = Some(number);
    if kind == Kind::Episode { playing(entry) } else { entry }
}

fn series(id: &str, title: &str, episodes: u32) -> Vec<Entry> {
    let mut whole = film(id, title, 2020, &[]);
    whole.item.kind = Kind::Series;
    let season = format!("{id}-s1");
    let mut entries = vec![whole, part(&season, Kind::Season, id, 1)];
    entries.extend((1..=episodes).map(|number| part(&format!("{id}-e{number}"), Kind::Episode, &season, number)));
    entries
}

fn titles(cards: &[Card]) -> Vec<&str> {
    cards.iter().map(|card| card.title.as_str()).collect()
}

fn on_a_shared_screen(viewer: Viewer<'_>) -> Viewer<'_> {
    Viewer { shared: true, ..viewer }
}

impl<'c, D: Db, V: Lab<D>> Bench<'_, 'c, D, V>
where
    D::Failure: Debug,
    D::Tx<'c>: Deref<Target = D::Conn>,
{
    fn shelf(&self, viewer: Viewer<'_>, page: &Page<'_>) -> Result<Shelf, String> {
        held("shelf", V::shelf(self.tx, viewer, page))
    }

    fn all(&self, reader: &str) -> Result<Vec<Card>, String> {
        Ok(self.shelf(self.viewer(reader, None), &whole(None))?.cards)
    }

    fn going(&self, reader: &str) -> Result<Vec<Card>, String> {
        held("going", V::going(self.tx, self.viewer(reader, None), 20))
    }

    fn last(&self, reader: &str) -> Result<Option<i64>, String> {
        let viewer = self.viewer(reader, None);
        let first = self.going(reader)?;
        first.first().map_or(Ok(None), |card| {
            held("last watched", V::last_watched(self.tx, viewer, card))
        })
    }

    fn watch(&self, work: &str, at_ms: u64, now: i64) -> Result<(), String> {
        let report = Report {
            play: &format!("play-{now}"),
            started_at: now,
            at_ms,
            duration_ms: Some(HOUR),
            device: Some("Tablet"),
            now,
        };
        held("report", V::report(self.tx, READER, work, &report))
    }
}

const fn whole(kind: Option<Kind>) -> Page<'static> {
    Page {
        kind,
        order: Order::Title,
        words: None,
        after: None,
        most: 50,
    }
}

pub fn films_and_series_stand_in_order_for_who_may_watch<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::new(tx);
    let mine = bench.viewer(READER, None);
    bench.begin(FILES, &[READER])?;
    assert!(!held("none", V::there_are(tx, mine, Kind::Film))?);
    let mut entries = vec![
        playing(film("z", "Zébra", 2001, &[])),
        playing(film("h", "The Harbour", 2020, &[])),
        film("n", "Nothing to play", 2020, &[]),
        clip("t", "n"),
    ];
    entries.extend(series("a", "Archipelago", 2));
    entries.extend(series("e", "Empty", 0));
    bench.change(FILES, entries, &[])?;
    assert_eq!(titles(&bench.all(READER)?), ["Archipelago", "The Harbour", "Zébra"]);
    assert_eq!(bench.all(OTHER_READER)?, Vec::new());
    let films = bench.shelf(mine, &whole(Some(Kind::Film)))?.cards;
    assert_eq!(titles(&films), ["The Harbour", "Zébra"]);
    for (words, found) in [
        ("harb", &["The Harbour"][..]),
        ("HÁR the", &["The Harbour"]),
        ("arbour", &[]),
        ("a", &["Archipelago"]),
        ("zebra", &["Zébra"]),
        ("nothing", &[]),
        ("%", &[]),
    ] {
        for order in [Order::Title, Order::Added] {
            let page = Page {
                order,
                words: Some(words),
                ..whole(None)
            };
            assert_eq!(titles(&bench.shelf(mine, &page)?.cards), found, "{words}");
            assert_eq!(bench.shelf(bench.viewer(OTHER_READER, None), &page)?.cards, Vec::new());
        }
    }
    assert!(held("films", V::there_are(tx, mine, Kind::Film))?);
    assert!(held("series", V::there_are(tx, mine, Kind::Series))?);
    for order in [Order::Title, Order::Added] {
        let (mut seen, mut after) = (Vec::new(), None);
        loop {
            let page = Page {
                order,
                after: after.as_deref(),
                most: 1,
                ..whole(None)
            };
            let found = bench.shelf(mine, &page)?;
            seen.extend(found.cards.into_iter().map(|card| card.title));
            let Some(next) = found.after else { break };
            after = Some(next);
        }
        seen.sort();
        assert_eq!(seen, ["Archipelago", "The Harbour", "Zébra"], "{order:?}");
    }
    let harbour = films.first().ok_or("the harbour is there")?;
    held("off", V::keep_off_tv(tx, READER, &harbour.work, true))?;
    let shared = on_a_shared_screen(mine);
    let there = bench.shelf(shared, &whole(Some(Kind::Film)))?.cards;
    assert_eq!(titles(&there), ["Zébra"], "kept off the TV");
    assert_eq!(held("card", V::card(tx, shared, &harbour.work))?, None);
    assert_eq!(bench.shelf(mine, &whole(Some(Kind::Film)))?.cards.len(), 2);
    Ok(())
}

pub fn a_place_outlives_the_plugin_that_had_the_film<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::new(tx);
    bench.begin(FILES, &[READER, OTHER_READER])?;
    bench.change(FILES, vec![playing(film("h", "The Harbour", 2020, &[]))], &[])?;
    let work = bench.all(READER)?.remove(0).work;
    bench.watch(&work, 20_000, 10)?;
    assert_eq!(bench.going(READER)?, Vec::new(), "a first look is no place");
    bench.watch(&work, HOUR / 2, 20)?;
    let place = bench.going(READER)?.remove(0).place.ok_or("the place is kept")?;
    assert_eq!((place.at_ms, place.said_by.as_deref()), (HOUR / 2, Some("Tablet")));
    assert_eq!(bench.going(OTHER_READER)?, Vec::new(), "a place is one reader's own");
    assert_eq!((bench.last(READER)?, bench.last(OTHER_READER)?), (Some(20), None));

    bench.keep_only(&[])?;
    assert_eq!(bench.going(READER)?, Vec::new(), "there is nothing to play");
    bench.begin(FILES, &[READER])?;
    bench.change(FILES, vec![playing(film("other", "Harbour, The", 2020, &[]))], &[])?;
    assert_eq!(bench.going(READER)?, Vec::new(), "another name is another film");
    bench.change(
        FILES,
        vec![playing(film("again", "The Harbour", 2020, &[]))],
        &["other"],
    )?;
    assert_eq!(
        bench.going(READER)?.first().map(|card| card.work.as_str()),
        Some(work.as_str())
    );

    bench.watch(&work, HOUR / 100 * 97, 30)?;
    assert_eq!(bench.going(READER)?, Vec::new(), "watched to the end");
    let mine = bench.viewer(READER, None);
    let card = held("card", V::card(tx, mine, &work))?.ok_or("the film stays")?;
    assert!(card.place.is_some_and(|place| place.finished && !place.going));
    let history = held("history", V::history(tx, mine, None, 10))?;
    assert_eq!(history.iter().map(|one| one.started_at).collect::<Vec<_>>(), [30, 20]);
    held("forget", V::forget_history(tx, READER))?;
    assert_eq!(held("history", V::history(tx, mine, None, 10))?, Vec::new());
    held("unwatched", V::mark(tx, READER, &work, false, 40))?;
    let card = held("card", V::card(tx, mine, &work))?.ok_or("the film stays")?;
    assert_eq!(card.place, None);
    Ok(())
}

pub fn the_next_episode_follows_the_last_one<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::new(tx);
    let mine = bench.viewer(READER, None);
    bench.begin(FILES, &[READER])?;
    bench.change(FILES, series("a", "Archipelago", 2), &[])?;
    let whole = bench.all(READER)?.remove(0).work;
    let about = || held("about", V::about(tx, mine, &whole))?.ok_or_else(|| "the series is there".to_owned());
    let seen = about()?;
    let episodes = &seen.seasons.first().ok_or("it has a season")?.episodes;
    let [one, two] = episodes.as_slice() else {
        return Err(format!("two episodes: {episodes:?}"));
    };
    let within = one.within.as_ref().ok_or("an episode knows its series")?;
    assert_eq!(
        (within.title.as_str(), within.season, within.episode),
        ("Archipelago", Some(1), Some(1))
    );
    assert_eq!(seen.next.as_ref(), Some(&one.work), "it starts at the beginning");
    bench.watch(&one.work, HOUR, 10)?;
    assert_eq!(titles(&bench.going(READER)?), ["Part 2"]);
    assert_eq!(
        bench.last(READER)?,
        Some(10),
        "the next episode carries the last one on"
    );
    let next = held("after", V::after(tx, mine, &one.work))?.map(|card| card.work);
    assert_eq!(next.as_ref(), Some(&two.work));
    bench.watch(&two.work, HOUR, 20)?;
    assert_eq!(bench.going(READER)?, Vec::new(), "nothing is left");
    bench.change(FILES, vec![part("a-e3", Kind::Episode, "a-s1", 3)], &[])?;
    assert_eq!(titles(&bench.going(READER)?), ["Part 3"], "a new episode");
    held("watched", V::mark(tx, READER, &whole, true, 30))?;
    assert_eq!(bench.going(READER)?, Vec::new());
    assert_eq!(about()?.next, None);
    let known: Vec<String> = bench.known(FILES)?.into_keys().collect();
    bench.change(FILES, series("a", "Archipelago", 3), &[])?;
    assert_eq!(bench.known(FILES)?.into_keys().collect::<Vec<_>>(), known);
    let again = about()?;
    let episodes = again.seasons.first().map(|season| season.episodes.as_slice());
    assert!(
        episodes.is_some_and(|all| all.len() == 3 && all.iter().all(|one| one.place.is_some())),
        "a list read again keeps every place"
    );
    Ok(())
}

pub fn an_episode_given_another_number_stays_the_same<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::sharing(tx, &[FILES, OTHER_FILES]);
    let mine = bench.viewer(READER, None);
    bench.begin(FILES, &[READER])?;
    bench.begin(OTHER_FILES, &[READER])?;
    let named = || {
        let mut entries = series("a", "Archipelago", 2);
        entries.iter_mut().take(1).for_each(|whole| {
            whole.item.identifiers = film("a", "Archipelago", 2020, &["tt0000001"]).item.identifiers;
        });
        entries
    };
    bench.change(FILES, named(), &[])?;
    let whole = bench.all(READER)?.remove(0).work;
    let episodes = || -> Result<Vec<(Option<u32>, String)>, String> {
        let about = held("about", V::about(tx, mine, &whole))?.ok_or("the series is there")?;
        let all = about.seasons.into_iter().flat_map(|season| season.episodes);
        Ok(all
            .map(|one| (one.within.and_then(|within| within.episode), one.work))
            .collect())
    };
    let first = episodes()?.remove(0).1;
    bench.watch(&first, HOUR / 2, 10)?;
    let moved = || vec![part("a-e1", Kind::Episode, "a-s1", 5)];
    bench.change(FILES, moved(), &[])?;
    let after = episodes()?;
    assert_eq!(after.len(), 2, "{after:?}");
    assert_eq!(
        after.last(),
        Some(&(Some(5), first.clone())),
        "it moved behind the other one"
    );
    let going = bench.going(READER)?;
    assert_eq!(going.first().map(|card| card.work.as_str()), Some(first.as_str()));

    bench.change(OTHER_FILES, moved_series(named()), &[])?;
    assert_eq!(bench.all(READER)?.len(), 1, "the identifier joins both copies");
    assert_eq!(episodes()?.last(), Some(&(Some(5), first.clone())));
    bench.change(FILES, vec![part("a-e1", Kind::Episode, "a-s1", 1)], &[])?;
    let apart = episodes()?;
    assert_eq!(
        apart.last(),
        Some(&(Some(5), first.clone())),
        "the other copy keeps its place"
    );
    assert!(
        apart
            .first()
            .is_some_and(|(number, work)| *number == Some(1) && *work != first),
        "{apart:?}"
    );
    Ok(())
}

fn moved_series(mut entries: Vec<Entry>) -> Vec<Entry> {
    entries.retain(|entry| entry.item.id != "a-e1");
    entries.push(part("a-e1", Kind::Episode, "a-s1", 5));
    entries
}

pub fn an_episode_borrows_the_pictures_it_lacks<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::new(tx);
    let mine = bench.viewer(READER, None);
    bench.begin(FILES, &[READER])?;
    let drawn = |kind, stamp: &str| Picture {
        kind,
        place: FilePlace {
            folder: "folder".to_owned(),
            path: format!("{stamp}.jpg"),
            stamp: stamp.to_owned(),
        },
    };
    let mut entries = series("a", "Archipelago", 1);
    for entry in &mut entries {
        entry.pictures = match entry.item.kind {
            Kind::Series => vec![
                drawn(PictureKind::Poster, "series"),
                drawn(PictureKind::Backdrop, "sea"),
                drawn(PictureKind::Still, "unused"),
            ],
            Kind::Season => vec![drawn(PictureKind::Poster, "season")],
            Kind::Film | Kind::Episode => vec![drawn(PictureKind::Still, "still")],
            Kind::Collection | Kind::Clip => Vec::new(),
        };
    }
    bench.change(FILES, entries, &[])?;
    let whole = bench.all(READER)?.remove(0).work;
    let about = held("about", V::about(tx, mine, &whole))?.ok_or("the series is there")?;
    let episode = about.next.ok_or("it starts with its first episode")?;
    for (kind, stamp) in [
        (PictureKind::Still, "still"),
        (PictureKind::Poster, "season"),
        (PictureKind::Backdrop, "sea"),
    ] {
        let found = held("picture", V::picture(tx, mine, &episode, kind))?.map(|(_, place)| place.stamp);
        assert_eq!(found.as_deref(), Some(stamp), "{kind:?}");
    }
    Ok(())
}

pub fn a_folder_can_be_kept_from_a_reader<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::new(tx);
    bench.begin(FILES, &[READER, OTHER_READER])?;
    let mut entries = vec![
        playing(film("k", "Kites", 2020, &[])),
        playing(film("n", "Night", 2020, &[])),
    ];
    for (entry, section) in entries.iter_mut().zip(["children", "grown-ups"]) {
        entry.item.section = Some(section.to_owned());
    }
    bench.change(FILES, entries, &[])?;
    let readers = [READER.to_owned()];
    assert!(held("admit", V::admit(tx, FILES, "grown-ups", &readers, 9))?);
    assert!(!held("admit", V::admit(tx, FILES, "nowhere", &readers, 9))?);
    assert_eq!(titles(&bench.all(READER)?), ["Kites", "Night"]);
    assert_eq!(titles(&bench.all(OTHER_READER)?), ["Kites"]);
    let admitted = held("admitted", V::admitted(tx, FILES))?;
    let told: Vec<_> = admitted
        .iter()
        .map(|one| (one.section.name.as_str(), one.readers.len()))
        .collect();
    assert_eq!(told, [("CHILDREN", 2), ("GROWN-UPS", 1)]);
    bench.allow(FILES, &[OTHER_READER])?;
    assert_eq!(titles(&bench.all(OTHER_READER)?), ["Kites", "Night"]);
    assert_eq!(bench.all(READER)?, Vec::new());
    Ok(())
}

pub fn a_film_tells_what_is_in_its_file<D: Db, V: Lab<D>>(tx: &D::Tx<'_>) -> Result<(), String>
where
    D::Failure: Debug,
    for<'c> D::Tx<'c>: Deref<Target = D::Conn>,
{
    let bench = Bench::<D, V>::new(tx);
    let mine = bench.viewer(READER, None);
    bench.begin(FILES, &[READER])?;
    let mut harbour = playing(film("h", "The Harbour", 2020, &[]));
    harbour.description = Some(Description {
        id: "h".to_owned(),
        summary: Some("A keeper waits.".to_owned()),
        genres: vec!["Drama".to_owned()],
    });
    let place = FilePlace {
        folder: "folder".to_owned(),
        path: "poster.jpg".to_owned(),
        stamp: "7".to_owned(),
    };
    harbour.pictures = vec![Picture {
        kind: PictureKind::Poster,
        place: place.clone(),
    }];
    bench.change(FILES, vec![harbour, clip("t", "h")], &[])?;
    let work = bench.all(READER)?.remove(0).work;
    let series = Subject::Series {
        connection: CONNECTION.to_owned(),
        series: super::SERIES.to_owned(),
    };
    bench.link(&series, &shelf::known(&work))?;
    let unread = held("unread", V::unread(tx, FILES, 10))?;
    let [(item, file)] = unread.as_slice() else {
        return Err(format!("only the film is read, not its trailer: {unread:?}"));
    };
    let contents = Contents {
        duration_ms: Some(HOUR),
        picture: Some("avc1.640028".to_owned()),
        width: 1920,
        height: 1080,
        sounds: vec!["mp4a.40.2".to_owned()],
        marks: vec![Mark {
            start_ms: 0,
            title: Some("The Quay".to_owned()),
        }],
    };
    held("read", V::read(tx, FILES, item, file, &contents))?;
    assert_eq!(held("unread", V::unread(tx, FILES, 10))?, Vec::new());
    let about = held("about", V::about(tx, mine, &work))?.ok_or("the film is there")?;
    assert_eq!(
        (about.summary.as_deref(), about.genres.len()),
        (Some("A keeper waits."), 1)
    );
    assert_eq!(about.playable.map(|one| one.contents), Some(contents));
    assert_eq!(about.card.duration_ms, Some(HOUR));
    assert_eq!(about.card.pictures, [(PictureKind::Poster, "7".to_owned())]);
    assert!(about.trailer);
    let books = about.books.iter().map(|(book, relation)| (book.as_str(), *relation));
    assert_eq!(books.collect::<Vec<_>>().first(), Some(&(BOOK, Relation::Adaptation)));
    let picture = held("picture", V::picture(tx, mine, &work, PictureKind::Poster))?;
    assert_eq!(picture, Some((FILES.to_owned(), place)));
    let theirs = bench.viewer(OTHER_READER, None);
    assert_eq!(
        held("picture", V::picture(tx, theirs, &work, PictureKind::Poster))?,
        None
    );
    Ok(())
}
