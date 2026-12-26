use std::collections::HashMap;

use rusqlite::{Connection, params};
use wordperch_library_api::tidy::{About, Decision, Place, Side, Step, Suggestion};
use wordperch_store::{Error, Result, uuid};

use super::Apart;

const UNREADABLE: Error = Error::Internal("the names of a decision could not be read");
const GONE: Error = Error::Internal("the side that stays is not in the suggestion");

#[derive(Default)]
struct Kept {
    joined: HashMap<Place, Place>,
    apart: Vec<(Place, Place)>,
}

pub(super) struct Decided(HashMap<About, Kept>);

impl Decided {
    pub(super) fn read(db: &Connection) -> Result<Self> {
        let mut found = HashMap::new();
        for about in About::ALL {
            let joined = pairs(
                db,
                "SELECT connection_id,upstream_id,shown_connection,shown_id FROM tidy_joined WHERE about=?",
                about,
            )?;
            let apart = pairs(
                db,
                "SELECT one_connection,one_id,other_connection,other_id FROM tidy_apart WHERE about=?",
                about,
            )?;
            let kept = Kept {
                joined: joined.into_iter().collect(),
                apart,
            };
            found.insert(about, kept);
        }
        Ok(Self(found))
    }

    pub(super) fn apart(&self, about: About) -> Apart {
        let Some(kept) = self.0.get(&about) else {
            return Apart::default();
        };
        let shown = |place: &Place| kept.joined.get(place).unwrap_or(place).clone();
        kept.apart
            .iter()
            .map(|(one, other)| (shown(one), shown(other)))
            .collect()
    }
}

fn pairs(db: &Connection, sql: &str, about: About) -> rusqlite::Result<Vec<(Place, Place)>> {
    db.prepare_cached(sql)?
        .query_map([about.name()], |r| {
            let place = |at: usize| {
                Ok::<_, rusqlite::Error>(Place {
                    connection: r.get(at)?,
                    id: r.get(at + 1)?,
                })
            };
            Ok((place(0)?, place(2)?))
        })?
        .collect()
}

pub(super) fn credited(db: &Connection) -> rusqlite::Result<HashMap<(String, String), Place>> {
    db.prepare_cached("SELECT copy_id,person_id,connection_id,author_id FROM shown_writer")?
        .query_map([], |r| {
            let place = Place {
                connection: r.get(2)?,
                id: r.get(3)?,
            };
            Ok(((r.get(0)?, r.get(1)?), place))
        })?
        .collect()
}

pub(super) fn decide(db: &Connection, suggestion: &Suggestion, decision: Decision, now: i64) -> Result<()> {
    let step = uuid()?;
    let about = suggestion.about.name();
    let names: Vec<&str> = suggestion.sides.iter().map(|side| side.name.as_str()).collect();
    let itself = matches!(decision, Decision::JoinItself { .. });
    let (stays, outcome) = match decision {
        Decision::Join { stays } | Decision::JoinItself { stays } => (stays, "joined"),
        Decision::KeepApart => (suggestion.stays, "apart"),
    };
    let stays = suggestion.sides.get(stays).ok_or(GONE)?;
    db.prepare_cached("INSERT INTO tidy_step(id,about,outcome,name,names,at,itself) VALUES(?,?,?,?,?,?,?)")?
        .execute(params![
            step,
            about,
            outcome,
            stays.name,
            serde_json::to_string(&names).map_err(|_| UNREADABLE)?,
            now,
            itself
        ])?;
    match decision {
        Decision::Join { .. } | Decision::JoinItself { .. } => {
            join(db, suggestion, stays, &step)?;
            settle(db)
        }
        Decision::KeepApart => keep_apart(db, suggestion, &step),
    }
}

fn join(db: &Connection, suggestion: &Suggestion, stays: &Side, step: &str) -> Result<()> {
    let to = &stays.place;
    for side in suggestion.sides.iter().filter(|side| side.place != *to) {
        db.prepare_cached(
            "INSERT INTO tidy_joined(about,connection_id,upstream_id,to_connection,to_id,shown_connection,shown_id,step)
             VALUES(?1,?2,?3,?4,?5,?4,?5,?6)
             ON CONFLICT DO UPDATE SET to_connection=excluded.to_connection,to_id=excluded.to_id,step=excluded.step",
        )?
        .execute(params![
            suggestion.about.name(),
            side.place.connection,
            side.place.id,
            to.connection,
            to.id,
            step
        ])?;
    }
    Ok(())
}

fn keep_apart(db: &Connection, suggestion: &Suggestion, step: &str) -> Result<()> {
    for (at, one) in suggestion.sides.iter().enumerate() {
        for other in suggestion.sides.iter().skip(at + 1) {
            let (one, other) = ((&one.place).min(&other.place), (&one.place).max(&other.place));
            db.prepare_cached(
                "INSERT OR IGNORE INTO tidy_apart(about,one_connection,one_id,other_connection,other_id,step)
                 VALUES(?,?,?,?,?,?)",
            )?
            .execute(params![
                suggestion.about.name(),
                one.connection,
                one.id,
                other.connection,
                other.id,
                step
            ])?;
        }
    }
    Ok(())
}

fn settle(db: &Connection) -> Result<()> {
    for about in About::ALL {
        let to: HashMap<Place, Place> = pairs(
            db,
            "SELECT connection_id,upstream_id,to_connection,to_id FROM tidy_joined WHERE about=?",
            about,
        )?
        .into_iter()
        .collect();
        for from in to.keys() {
            let mut shown = from;
            for _ in 0..to.len() {
                match to.get(shown) {
                    Some(next) => shown = next,
                    None => break,
                }
            }
            db.prepare_cached(
                "UPDATE tidy_joined SET shown_connection=?4,shown_id=?5
                 WHERE about=?1 AND connection_id=?2 AND upstream_id=?3 AND (shown_connection<>?4 OR shown_id<>?5)",
            )?
            .execute(params![
                about.name(),
                from.connection,
                from.id,
                shown.connection,
                shown.id
            ])?;
        }
    }
    Ok(())
}

fn part(db: &Connection, step: &str) -> Result<bool> {
    let itself = db
        .prepare_cached("UPDATE tidy_step SET outcome='apart',itself=0 WHERE id=? AND itself=1")?
        .execute([step])?;
    if itself == 0 {
        return Ok(false);
    }
    db.prepare_cached(
        "INSERT OR IGNORE INTO tidy_apart(about,one_connection,one_id,other_connection,other_id,step)
         SELECT about,connection_id,upstream_id,to_connection,to_id,step FROM tidy_joined
         WHERE step=?1 AND (connection_id,upstream_id)<(to_connection,to_id)
         UNION ALL
         SELECT about,to_connection,to_id,connection_id,upstream_id,step FROM tidy_joined
         WHERE step=?1 AND (connection_id,upstream_id)>(to_connection,to_id)",
    )?
    .execute([step])?;
    db.prepare_cached("DELETE FROM tidy_joined WHERE step=?")?
        .execute([step])?;
    settle(db)?;
    Ok(true)
}

pub(super) fn undo(db: &Connection, step: &str) -> Result<bool> {
    if part(db, step)? {
        return Ok(true);
    }
    let gone = db.prepare_cached("DELETE FROM tidy_step WHERE id=?")?.execute([step])? == 1;
    if gone {
        settle(db)?;
    }
    Ok(gone)
}

pub(super) fn steps<'a>(db: &Connection, find: impl Fn(About, &Place) -> Option<&'a Side>) -> Result<Vec<Step>> {
    let rows = db
        .prepare_cached(
            "SELECT s.id,s.about,s.outcome,s.name,s.names,s.at,min(j.shown_connection),min(j.shown_id)
             FROM tidy_step s LEFT JOIN tidy_joined j ON j.step=s.id
             WHERE j.step IS NOT NULL OR EXISTS(SELECT 1 FROM tidy_apart a WHERE a.step=s.id)
             GROUP BY s.id ORDER BY s.at DESC,s.id LIMIT 100",
        )?
        .query_map([], |r| {
            let shown = r.get::<_, Option<String>>(6)?.zip(r.get(7)?);
            let step = Step {
                id: r.get(0)?,
                about: if r.get_ref(1)?.as_str()? == About::Series.name() {
                    About::Series
                } else {
                    About::Author
                },
                apart: r.get_ref(2)?.as_str()? == "apart",
                name: r.get(3)?,
                names: Vec::new(),
                books: 0,
                at: r.get(5)?,
            };
            Ok((step, r.get::<_, String>(4)?, shown))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(step, names, shown)| {
            let side = shown.and_then(|(connection, id)| find(step.about, &Place { connection, id }));
            Ok(Step {
                names: serde_json::from_str(&names).map_err(|_| UNREADABLE)?,
                books: side.map_or(0, |side| side.books),
                ..step
            })
        })
        .collect()
}
