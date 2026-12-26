use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension as _, Row, params, params_from_iter};
use wordperch_core::names::fold;
use wordperch_store::{CachedReads as _, Error, Result};
use wordperch_video_api::{
    About, Card, FilePlace, Format, Kind, Order, Page, PictureKind, Place, Playable, Season, Shelf, Viewer, Within,
};

use crate::contents::{CONTENTS, contents, file, millis};
use crate::shown::{MAY_WATCH, OPEN_COPIES, SUITS, asked, text};
use crate::{trailers, watching};

const APART: char = '\u{1f}';

struct Named {
    card: Card,
    season: Option<String>,
    root: String,
}

fn kind(name: &str) -> Kind {
    Kind::named(name).unwrap_or(Kind::Film)
}

fn named(row: &Row<'_>) -> rusqlite::Result<Named> {
    let kind = kind(&row.get::<_, String>(1)?);
    let root: String = row.get(5)?;
    let within = (kind == Kind::Episode || kind == Kind::Season).then(|| {
        Ok::<_, rusqlite::Error>(Within {
            series: root.clone(),
            title: row.get(6)?,
            season: row.get(7)?,
            episode: row.get(8)?,
        })
    });
    Ok(Named {
        card: Card {
            work: row.get(0)?,
            kind,
            title: row.get(2)?,
            year: row.get(3)?,
            duration_ms: None,
            pictures: Vec::new(),
            place: None,
            within: within.transpose()?,
        },
        season: row.get(4)?,
        root,
    })
}

fn find(db: &Connection, viewer: Viewer<'_>, work: &str) -> Result<Option<Named>> {
    let query = format!(
        "SELECT w.id, w.kind, w.title, w.year, w.parent, r.id, r.title, CASE w.kind WHEN 'SEASON' THEN w.number
             ELSE (SELECT s.number FROM screen_works s WHERE s.id=w.parent) END,
             CASE w.kind WHEN 'EPISODE' THEN w.number END
         FROM screen_works w JOIN screen_works r ON r.id=COALESCE(
             (SELECT COALESCE(p.parent, p.id) FROM screen_works p WHERE p.id=w.parent), w.id)
         WHERE w.id=?6 AND {MAY_WATCH} AND {SUITS}"
    );
    let values = params_from_iter(asked(viewer, [text(work)])?);
    Ok(db.query_row_cached(&query, values, named).optional()?)
}

fn best(db: &Connection, viewer: Viewer<'_>, work: &str) -> Result<Option<Playable>> {
    let mut query = db.prepare_cached(&format!(
        "WITH open AS (SELECT i.source, i.item {OPEN_COPIES})
         SELECT v.source, v.item, v.version, v.folder, v.path, v.stamp, {CONTENTS} FROM open o
         JOIN video_versions v ON v.source=o.source AND v.item=o.item
         LEFT JOIN video_contents t ON t.source=v.source AND t.item=v.item AND t.version=v.version
         ORDER BY COALESCE(t.width, 0) DESC, v.source, v.item, v.version"
    ))?;
    let rows = query.query_map(params_from_iter(asked(viewer, [text(work)])?), |row| {
        Ok(Playable {
            source: row.get(0)?,
            item: row.get(1)?,
            file: file(row, 2)?,
            contents: contents(row, 6)?,
        })
    })?;
    for found in rows {
        let found = found?;
        if Format::of(&found.file.place.path).is_some() {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

type Picture = (PictureKind, String, FilePlace);

fn drawn(db: &Connection, viewer: Viewer<'_>, work: &str) -> Result<Vec<Picture>> {
    let mut query = db.prepare_cached(&format!(
        "WITH open AS (SELECT i.source, i.item {OPEN_COPIES})
         SELECT p.kind, p.source, p.folder, p.path, p.stamp FROM open o
         JOIN video_pictures p ON p.source=o.source AND p.item=o.item ORDER BY p.source, p.item, p.kind"
    ))?;
    let rows = query.query_map(params_from_iter(asked(viewer, [text(work)])?), |row| {
        let kind: String = row.get(0)?;
        let place = FilePlace {
            folder: row.get(2)?,
            path: row.get(3)?,
            stamp: row.get(4)?,
        };
        Ok((kind, row.get(1)?, place))
    })?;
    let mut out: Vec<Picture> = Vec::new();
    for found in rows {
        let (name, source, place) = found?;
        let all = [PictureKind::Poster, PictureKind::Backdrop, PictureKind::Still];
        let kind = all.into_iter().find(|kind| kind.name() == name);
        if let Some(kind) = kind.filter(|kind| out.iter().all(|(other, _, _)| other != kind)) {
            out.push((kind, source, place));
        }
    }
    Ok(out)
}

fn pictures(db: &Connection, viewer: Viewer<'_>, named: &Named) -> Result<Vec<Picture>> {
    let mut out = drawn(db, viewer, &named.card.work)?;
    let around = named.season.iter().chain([&named.root]);
    for work in around.filter(|work| **work != named.card.work) {
        for picture in drawn(db, viewer, work)? {
            if out.iter().all(|(kind, _, _)| *kind != picture.0) {
                out.push(picture);
            }
        }
    }
    Ok(out)
}

fn place(db: &Connection, reader: &str, work: &str) -> Result<Option<Place>> {
    let found = db.query_row_cached(
        "SELECT at_ms, duration_ms, going, finished_at IS NOT NULL, changed_at, said_by FROM watch_places
         WHERE principal_id=? AND work=?",
        [reader, work],
        |row| {
            Ok(Place {
                at_ms: millis(row, 0)?.unwrap_or_default(),
                duration_ms: millis(row, 1)?,
                going: row.get(2)?,
                finished: row.get(3)?,
                changed_at: row.get(4)?,
                said_by: row.get(5)?,
            })
        },
    );
    Ok(found.optional()?)
}

fn filled(db: &Connection, viewer: Viewer<'_>, named: Named, playable: Option<&Playable>) -> Result<Card> {
    let pictures = pictures(db, viewer, &named)?.into_iter();
    Ok(Card {
        pictures: pictures.map(|(kind, _, place)| (kind, place.stamp)).collect(),
        place: place(db, viewer.reader, &named.card.work)?,
        duration_ms: playable.and_then(|one| one.contents.duration_ms),
        ..named.card
    })
}

pub(crate) fn card(db: &Connection, viewer: Viewer<'_>, work: &str) -> Result<Option<Card>> {
    let Some(named) = find(db, viewer, work)? else {
        return Ok(None);
    };
    let playable = best(db, viewer, work)?;
    if playable.is_none() && matches!(named.card.kind, Kind::Film | Kind::Episode) {
        return Ok(None);
    }
    filled(db, viewer, named, playable.as_ref()).map(Some)
}

pub(crate) fn playable(db: &Connection, viewer: Viewer<'_>, work: &str) -> Result<Option<Playable>> {
    if find(db, viewer, work)?.is_none() {
        return Ok(None);
    }
    best(db, viewer, work)
}

pub(crate) fn picture(
    db: &Connection,
    viewer: Viewer<'_>,
    work: &str,
    kind: PictureKind,
) -> Result<Option<(String, FilePlace)>> {
    let Some(named) = find(db, viewer, work)? else {
        return Ok(None);
    };
    let mut found = pictures(db, viewer, &named)?.into_iter();
    Ok(found
        .find(|(one, _, _)| *one == kind)
        .map(|(_, source, place)| (source, place)))
}

pub(crate) fn there_are(db: &Connection, viewer: Viewer<'_>, kind: Kind) -> Result<bool> {
    if viewer.sources.is_empty() {
        return Ok(false);
    }
    let query = format!("SELECT EXISTS(SELECT 1 FROM screen_works r WHERE r.kind=?6 AND {MAY_WATCH} AND {SUITS})");
    let values = params_from_iter(asked(viewer, [text(kind.name())])?);
    Ok(db.query_row_cached(&query, values, |row| row.get(0))?)
}

const NAMED: &str = "(?10 IS NULL OR r.id IN (SELECT value FROM json_each(?10)))";

fn named_so(db: &Connection, page: &Page<'_>) -> Result<Value> {
    let Some(words) = page.words.map(fold) else {
        return Ok(Value::Null);
    };
    let asked: Vec<&str> = words.split_whitespace().collect();
    let mut query = db.prepare_cached("SELECT id, title FROM screen_works WHERE filed IS NOT NULL")?;
    let mut rows = query.query([])?;
    let mut found: Vec<String> = Vec::new();
    while let Some(row) = rows.next()? {
        let title = fold(&row.get::<_, String>(1)?);
        if asked
            .iter()
            .all(|word| title.split_whitespace().any(|one| one.starts_with(word)))
        {
            found.push(row.get(0)?);
        }
    }
    let found = serde_json::to_string(&found).map_err(|_| Error::Internal("the films found could not be named"))?;
    Ok(found.into())
}

fn by_title(db: &Connection, viewer: Viewer<'_>, page: &Page<'_>) -> Result<Vec<(String, String)>> {
    let after = page.after.and_then(|after| after.split_once(APART));
    let (filed, id) = after.unwrap_or_default();
    let mut query = db.prepare_cached(&format!(
        "SELECT r.id, r.filed FROM screen_works r WHERE r.filed IS NOT NULL AND (?6 IS NULL OR r.kind=?6)
         AND (r.filed, r.id)>(?7, ?8) AND {NAMED} AND {MAY_WATCH} AND {SUITS} ORDER BY r.filed, r.id LIMIT ?9"
    ))?;
    let more = [
        page.kind.map(|kind| kind.name().to_owned()).into(),
        text(filed),
        text(id),
        i64::from(page.most).into(),
        named_so(db, page)?,
    ];
    let rows = query.query_map(params_from_iter(asked(viewer, more)?), |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn by_added(db: &Connection, viewer: Viewer<'_>, page: &Page<'_>) -> Result<Vec<(String, String)>> {
    let after = page.after.and_then(|after| after.split_once(APART));
    let after = after.and_then(|(added, id)| Some((added.parse::<i64>().ok()?, id)));
    let (added, id) = after.unwrap_or((i64::MAX, ""));
    let mut query = db.prepare_cached(&format!(
        "SELECT r.id, r.added_at FROM screen_works r WHERE r.filed IS NOT NULL AND (?6 IS NULL OR r.kind=?6)
         AND (r.added_at, r.id)<(?7, ?8) AND {NAMED} AND {MAY_WATCH} AND {SUITS} ORDER BY r.added_at DESC, r.id DESC LIMIT ?9"
    ))?;
    let more: [Value; 5] = [
        page.kind.map(|kind| kind.name().to_owned()).into(),
        added.into(),
        text(id),
        i64::from(page.most).into(),
        named_so(db, page)?,
    ];
    let rows = query.query_map(params_from_iter(asked(viewer, more)?), |row| {
        Ok((row.get(0)?, row.get::<_, i64>(1)?.to_string()))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn shelf(db: &Connection, viewer: Viewer<'_>, page: &Page<'_>) -> Result<Shelf> {
    if viewer.sources.is_empty() || page.most == 0 {
        return Ok(Shelf::default());
    }
    let rows = match page.order {
        Order::Title => by_title(db, viewer, page)?,
        Order::Added => by_added(db, viewer, page)?,
    };
    let full = u32::try_from(rows.len()).is_ok_and(|count| count == page.most);
    let last = rows.last().filter(|_| full);
    let after = last.map(|(id, key)| format!("{key}{APART}{id}"));
    let cards = rows.iter().map(|(id, _)| card(db, viewer, id));
    let cards: Vec<Option<Card>> = cards.collect::<Result<_>>()?;
    Ok(Shelf {
        cards: cards.into_iter().flatten().collect(),
        after,
    })
}

type Told = (Option<String>, Vec<String>);

fn told(db: &Connection, viewer: Viewer<'_>, work: &str) -> Result<Told> {
    let mut query = db.prepare_cached(&format!(
        "WITH open AS (SELECT i.source, i.item {OPEN_COPIES})
         SELECT d.summary, d.genres FROM open o JOIN video_descriptions d ON d.source=o.source AND d.item=o.item
         ORDER BY d.source, d.item"
    ))?;
    let rows = query.query_map(params_from_iter(asked(viewer, [text(work)])?), |row| {
        Ok((row.get::<_, Option<String>>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut told = Told::default();
    for row in rows {
        let (summary, genres) = row?;
        told.0 = told.0.or(summary);
        if told.1.is_empty() {
            told.1 = serde_json::from_str(&genres).unwrap_or_default();
        }
    }
    Ok(told)
}

fn seasons(db: &Connection, viewer: Viewer<'_>, series: &str) -> Result<Vec<Season>> {
    let mut query = db.prepare_cached(
        "SELECT id, number, title FROM screen_works WHERE parent=? AND kind='SEASON'
         ORDER BY number=0, number IS NULL, number, name, id",
    )?;
    let found = query.query_map([series], |row| {
        Ok(Season {
            work: row.get(0)?,
            number: row.get(1)?,
            title: row.get(2)?,
            episodes: Vec::new(),
        })
    })?;
    let mut out = Vec::new();
    for season in found {
        let mut season = season?;
        for episode in episodes(db, &season.work)? {
            season.episodes.extend(card(db, viewer, &episode)?);
        }
        if !season.episodes.is_empty() {
            out.push(season);
        }
    }
    Ok(out)
}

fn episodes(db: &Connection, season: &str) -> Result<Vec<String>> {
    let mut query = db.prepare_cached(
        "SELECT id FROM screen_works WHERE parent=? AND kind='EPISODE' ORDER BY number IS NULL, number, name, id",
    )?;
    let rows = query.query_map([season], |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn off_tv(db: &Connection, reader: &str, root: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM watch_off_tv WHERE principal_id=? AND work=?)",
        params![reader, root],
        |row| row.get(0),
    )?)
}

pub(crate) fn about(db: &Connection, viewer: Viewer<'_>, work: &str) -> Result<Option<About>> {
    let Some(named) = find(db, viewer, work)? else {
        return Ok(None);
    };
    let root = named.root.clone();
    let playable = best(db, viewer, work)?;
    if playable.is_none() && matches!(named.card.kind, Kind::Film | Kind::Episode) {
        return Ok(None);
    }
    let card = filled(db, viewer, named, playable.as_ref())?;
    let (summary, genres) = told(db, viewer, work)?;
    let series = card.kind == Kind::Series;
    Ok(Some(About {
        summary,
        genres,
        trailer: trailers::trailer(db, viewer, work)?.is_some(),
        playable,
        books: trailers::based_on(db, &root)?,
        seasons: if series { seasons(db, viewer, work)? } else { Vec::new() },
        next: if series {
            watching::up_next(db, viewer, work)?
        } else {
            None
        }
        .map(|card| card.work),
        off_tv: off_tv(db, viewer.reader, &root)?,
        card,
    }))
}
