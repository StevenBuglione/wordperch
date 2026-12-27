use rusqlite::{Connection, OptionalExtension as _, Row as Found, params};
use wordperch_creations_api::run::Language;
use wordperch_creations_api::{Creation, Creations};
use wordperch_helpers_api::{Allowed, Clock, Door, Due, Edit, Helper, New, Reader, Refused, State, Version, limits};
use wordperch_store::{CachedReads as _, Error, Result, uuid};

use crate::schedule::{self, DAY, Next, Timed};
use crate::{events, stored, wording};

const HELPER: &str =
    "id, principal_id, example, name, icon, file, chosen, version, state, on_tv, messages, created_at, changed_at";

pub(crate) const fn broken() -> Error {
    Error::Internal("a kept helper can't be read")
}

const fn state_name(state: State) -> &'static str {
    match state {
        State::On => "on",
        State::Paused => "paused",
        State::Stopped => "stopped",
    }
}

fn helper(row: &Found<'_>) -> rusqlite::Result<Helper> {
    let state: String = row.get(8)?;
    let chosen: String = row.get(6)?;
    Ok(Helper {
        id: row.get(0)?,
        principal: row.get(1)?,
        example: row.get(2)?,
        name: row.get(3)?,
        icon: row.get(4)?,
        file: row.get(5)?,
        chosen: stored::read_chosen(&chosen).unwrap_or_default(),
        version: row.get(7)?,
        state: match state.as_str() {
            "on" => State::On,
            "paused" => State::Paused,
            _ => State::Stopped,
        },
        on_tv: row.get(9)?,
        messages: row.get(10)?,
        created_at: row.get(11)?,
        changed_at: row.get(12)?,
    })
}

pub(crate) fn list(db: &Connection, principal: &str) -> Result<Vec<Helper>> {
    let sql = format!("SELECT {HELPER} FROM helper WHERE principal_id=? ORDER BY created_at, rowid");
    let mut found = db.prepare_cached(&sql)?;
    let all = found.query_map([principal], helper)?;
    Ok(all.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn door(db: &Connection, principal: &str) -> Result<Door> {
    let sql = "SELECT CASE
            WHEN EXISTS(SELECT 1 FROM helper_server WHERE off=1)
              OR EXISTS(SELECT 1 FROM helper_reader WHERE principal_id=?1 AND off=1) THEN 0
            WHEN EXISTS(SELECT 1 FROM helper WHERE principal_id=?1) THEN 2
            WHEN EXISTS(SELECT 1 FROM helper_reader WHERE principal_id=?1 AND offer_closed_at IS NOT NULL) THEN 0
            ELSE 1 END";
    Ok(db.query_row_cached(sql, [principal], |row| {
        Ok(match row.get::<_, i64>(0)? {
            2 => Door::Helpers,
            1 => Door::MayOffer,
            _ => Door::Closed,
        })
    })?)
}

pub(crate) fn one(db: &Connection, principal: &str, id: &str) -> Result<Option<Helper>> {
    let sql = format!("SELECT {HELPER} FROM helper WHERE id=? AND principal_id=?");
    Ok(db.query_row_cached(&sql, [id, principal], helper).optional()?)
}

pub(crate) fn server_off(db: &Connection) -> Result<bool> {
    let sql = "SELECT EXISTS(SELECT 1 FROM helper_server WHERE off=1)";
    Ok(db.query_row_cached(sql, [], |row| row.get(0))?)
}

pub(crate) fn off(db: &Connection, principal: &str) -> Result<bool> {
    let sql = "SELECT EXISTS(SELECT 1 FROM helper_server WHERE off=1)
        OR EXISTS(SELECT 1 FROM helper_reader WHERE principal_id=? AND off=1)";
    Ok(db.query_row_cached(sql, [principal], |row| row.get(0))?)
}

pub(crate) fn turn_server(db: &Connection, off: bool) -> Result<()> {
    db.execute(
        "INSERT INTO helper_server(id, off) VALUES(1, ?) ON CONFLICT(id) DO UPDATE SET off=excluded.off",
        [off],
    )?;
    Ok(())
}

pub(crate) fn reader(db: &Connection, principal: &str) -> Result<Reader> {
    let sql = "SELECT zone, language, pace, offer_closed_at IS NOT NULL, off FROM helper_reader WHERE principal_id=?";
    let read = |row: &Found<'_>| {
        Ok(Reader {
            zone: row.get(0)?,
            language: match row.get::<_, Option<String>>(1)?.as_deref() {
                Some("en") => Some(Language::English),
                Some(_) => Some(Language::Spanish),
                None => None,
            },
            pace: row.get(2)?,
            offer_closed: row.get(3)?,
            off: row.get(4)?,
        })
    };
    Ok(db
        .query_row_cached(sql, [principal], read)
        .optional()?
        .unwrap_or_default())
}

pub(crate) fn turn_reader(db: &Connection, principal: &str, off: bool) -> Result<()> {
    db.execute(
        "INSERT INTO helper_reader(principal_id, off) VALUES(?, ?)
         ON CONFLICT(principal_id) DO UPDATE SET off=excluded.off",
        params![principal, off],
    )?;
    Ok(())
}

pub(crate) fn close_offer(db: &Connection, principal: &str, now: i64) -> Result<()> {
    db.execute(
        "INSERT INTO helper_reader(principal_id, offer_closed_at) VALUES(?, ?)
         ON CONFLICT(principal_id) DO UPDATE SET offer_closed_at=coalesce(offer_closed_at, excluded.offer_closed_at)",
        params![principal, now],
    )?;
    Ok(())
}

pub(crate) fn read<C: Creations>(helper: &Helper) -> Result<Creation> {
    C::read(&helper.file).map_err(|_| broken())
}

pub(crate) fn timed<C: Creations>(helper: &Helper) -> Result<Vec<Timed>> {
    Ok(schedule::times(&read::<C>(helper)?, &helper.chosen))
}

pub(crate) fn set_due(db: &Connection, helper: &Helper, timed: &Timed, next: Next) -> Result<()> {
    db.execute(
        "INSERT INTO helper_due(helper_id, principal_id, rule, nth, next_at, next_day, look_at)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?5)
         ON CONFLICT(helper_id, rule, nth) DO UPDATE SET next_at=?5, next_day=?6, look_at=?5",
        params![helper.id, helper.principal, timed.rule, timed.nth, next.at, next.day],
    )?;
    Ok(())
}

pub(crate) fn another_day(db: &Connection, due: &Due, now: i64) -> Result<()> {
    let days = (now - due.at).max(0) / DAY + 1;
    db.execute(
        "UPDATE helper_due SET next_at=?4, next_day=?5, look_at=?4 WHERE helper_id=?1 AND rule=?2 AND nth=?3",
        params![due.helper, due.rule, due.nth, due.at + days * DAY, due.day + days],
    )?;
    Ok(())
}

fn plan<C: Creations>(db: &Connection, helper: &Helper, now: i64) -> Result<()> {
    db.execute("DELETE FROM helper_due WHERE helper_id=?", [&helper.id])?;
    if helper.state != State::On {
        return events::rest(db, &helper.id);
    }
    let creation = read::<C>(helper)?;
    events::wait(db, helper, &creation)?;
    let clock = schedule::clock(reader(db, &helper.principal)?.zone.as_deref());
    for timed in schedule::times(&creation, &helper.chosen) {
        set_due(db, helper, &timed, schedule::after(&timed, &clock, now))?;
    }
    Ok(())
}

fn write_clock(db: &Connection, principal: &str, clock: &Clock<'_>) -> Result<()> {
    let language = match clock.language {
        Language::English => "en",
        Language::Spanish => "es",
    };
    db.execute(
        "INSERT INTO helper_reader(principal_id, zone, language, pace) VALUES(?, ?, ?, ?)
         ON CONFLICT(principal_id) DO UPDATE SET zone=excluded.zone, language=excluded.language,
            pace=coalesce(excluded.pace, pace)",
        params![principal, clock.zone, language, clock.pace.filter(|pace| *pace > 0)],
    )?;
    Ok(())
}

pub(crate) fn set_clock<C: Creations>(db: &Connection, principal: &str, set: &Clock<'_>, now: i64) -> Result<bool> {
    let zone = set.zone;
    if wordperch_core::java::zone_of(zone).is_err() {
        return Ok(false);
    }
    let before = reader(db, principal)?;
    let same_words = before.language == Some(set.language) && (set.pace.is_none() || set.pace == before.pace);
    let same_zone = before.zone.as_deref() == Some(zone);
    if !(same_words && same_zone) {
        write_clock(db, principal, set)?;
    }
    if before.language != Some(set.language) {
        wording::speak::<C>(db, principal, set.language)?;
    }
    if same_zone {
        return Ok(true);
    }
    let clock = schedule::clock(Some(zone));
    let today = clock.day_of(now);
    for helper in list(db, principal)?.iter().filter(|helper| helper.state == State::On) {
        for timed in timed::<C>(helper)? {
            let day = db
                .query_row_cached(
                    "SELECT next_day FROM helper_due WHERE helper_id=? AND rule=? AND nth=?",
                    params![helper.id, timed.rule, timed.nth],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?;
            let day = day.unwrap_or(today).max(today);
            set_due(db, helper, &timed, schedule::on_or_after(&timed, &clock, day))?;
        }
    }
    Ok(true)
}

fn save_version(db: &Connection, helper: &Helper) -> Result<()> {
    db.execute(
        "INSERT INTO helper_version(helper_id, principal_id, version, file, chosen, made_at) VALUES(?, ?, ?, ?, ?, ?)",
        params![
            helper.id,
            helper.principal,
            helper.version,
            helper.file,
            stored::chosen(&helper.chosen),
            helper.changed_at
        ],
    )?;
    db.execute(
        "DELETE FROM helper_version WHERE helper_id=? AND version<=?",
        params![helper.id, helper.version - limits::VERSIONS],
    )?;
    Ok(())
}

pub(crate) fn keep<C: Creations>(db: &Connection, new: &New<'_>) -> Result<Allowed<Helper>> {
    let sql = format!("SELECT {HELPER} FROM helper WHERE principal_id=? AND operation=?");
    let made = db.query_row_cached(&sql, [new.principal, new.operation], helper);
    if let Some(made) = made.optional()? {
        return Ok(Ok(made));
    }
    let Ok(creation) = C::read(new.file) else {
        return Ok(Err(Refused::Unreadable));
    };
    if list(db, new.principal)?.len() >= limits::HELPERS {
        return Ok(Err(Refused::TooMany));
    }
    let helper = Helper {
        id: uuid()?,
        principal: new.principal.to_owned(),
        example: new.example.map(str::to_owned),
        name: creation.name,
        icon: creation.icon,
        file: new.file.to_owned(),
        chosen: new.chosen.clone(),
        version: 1,
        state: State::On,
        on_tv: new.on_tv,
        messages: 1,
        created_at: new.now,
        changed_at: new.now,
    };
    db.execute(
        "INSERT INTO helper(id, principal_id, example, name, icon, file, chosen, on_tv, operation, created_at, changed_at)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
        params![
            helper.id,
            helper.principal,
            helper.example,
            helper.name,
            helper.icon,
            helper.file,
            stored::chosen(&helper.chosen),
            helper.on_tv,
            new.operation,
            new.now
        ],
    )?;
    save_version(db, &helper)?;
    plan::<C>(db, &helper, new.now)?;
    Ok(Ok(helper))
}

fn save(db: &Connection, helper: &Helper) -> Result<()> {
    db.execute(
        "UPDATE helper SET name=?, icon=?, file=?, chosen=?, version=?, state=?, on_tv=?, messages=?, changed_at=?
         WHERE id=?",
        params![
            helper.name,
            helper.icon,
            helper.file,
            stored::chosen(&helper.chosen),
            helper.version,
            state_name(helper.state),
            helper.on_tv,
            helper.messages,
            helper.changed_at,
            helper.id
        ],
    )?;
    Ok(())
}

pub(crate) fn stop(db: &Connection, helper: &str) -> Result<()> {
    db.execute("UPDATE helper SET state='stopped' WHERE id=?", [helper])?;
    db.execute("DELETE FROM helper_due WHERE helper_id=?", [helper])?;
    events::rest(db, helper)
}

fn reword<C: Creations>(helper: &mut Helper, file: &str, chosen: &wordperch_helpers_api::Chosen) -> bool {
    let Ok(creation) = C::read(file) else {
        return false;
    };
    file.clone_into(&mut helper.file);
    helper.chosen.clone_from(chosen);
    helper.name = creation.name;
    helper.icon = creation.icon;
    helper.version += 1;
    if helper.state == State::Stopped {
        helper.state = State::On;
    }
    true
}

pub(crate) fn edit<C: Creations>(
    db: &Connection,
    principal: &str,
    id: &str,
    edit: Edit<'_>,
    now: i64,
) -> Result<Allowed<Helper>> {
    let Some(before) = one(db, principal, id)? else {
        return Ok(Err(Refused::Gone));
    };
    let mut helper = before.clone();
    let readable = match edit {
        Edit::Words { file, chosen } => {
            (file == helper.file && *chosen == helper.chosen) || reword::<C>(&mut helper, file, chosen)
        }
        Edit::Back(version) => {
            let all = versions(db, principal, id)?;
            let Some(old) = all.into_iter().find(|old| old.version == version) else {
                return Ok(Err(Refused::Gone));
            };
            reword::<C>(&mut helper, &old.file, &old.chosen)
        }
        Edit::State(state) => {
            helper.state = state;
            true
        }
        Edit::OnTv(on) => {
            helper.on_tv = on;
            true
        }
        Edit::Messages(count) => {
            helper.messages = count.clamp(0, limits::MESSAGES);
            true
        }
    };
    if !readable {
        return Ok(Err(Refused::Unreadable));
    }
    if helper == before {
        return Ok(Ok(helper));
    }
    helper.changed_at = now;
    save(db, &helper)?;
    if helper.version != before.version {
        save_version(db, &helper)?;
    }
    if (helper.version, helper.state) != (before.version, before.state) {
        plan::<C>(db, &helper, now)?;
    }
    Ok(Ok(helper))
}

pub(crate) fn remove(db: &Connection, principal: &str, id: &str) -> Result<bool> {
    Ok(db.execute("DELETE FROM helper WHERE id=? AND principal_id=?", [id, principal])? > 0)
}

pub(crate) fn versions(db: &Connection, principal: &str, id: &str) -> Result<Vec<Version>> {
    let mut found = db.prepare_cached(
        "SELECT version, file, chosen, made_at FROM helper_version
         WHERE helper_id=? AND principal_id=? ORDER BY version DESC",
    )?;
    let all = found.query_map([id, principal], |row| {
        let chosen: String = row.get(2)?;
        Ok(Version {
            version: row.get(0)?,
            file: row.get(1)?,
            chosen: stored::read_chosen(&chosen).unwrap_or_default(),
            made_at: row.get(3)?,
        })
    })?;
    Ok(all.collect::<rusqlite::Result<_>>()?)
}
