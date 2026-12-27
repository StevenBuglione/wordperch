use rusqlite::{Connection, params};
use wordperch_creations_api::Creations;
use wordperch_creations_api::library::Row;
use wordperch_helpers_api::{Archived, Edit, New, State, limits};
use wordperch_store::{Result, uuid};

use crate::keeping::{edit, keep, list};
use crate::{diary, lists, stored};

pub(crate) fn archive(db: &Connection, principal: &str) -> Result<Vec<Archived>> {
    let mut all = Vec::new();
    for helper in list(db, principal)? {
        let kept = lists::kept(db, &helper.id)?.into_iter();
        all.push(Archived {
            chosen: stored::chosen(&helper.chosen),
            example: helper.example,
            file: helper.file,
            on: helper.state == State::On,
            on_tv: helper.on_tv,
            messages: helper.messages,
            lists: kept
                .map(|(list, rows)| (list, rows.iter().map(stored::row).collect()))
                .collect(),
        });
    }
    Ok(all)
}

fn restore_one<C: Creations>(db: &Connection, principal: &str, archived: &Archived, now: i64) -> Result<bool> {
    let Some(chosen) = stored::read_chosen(&archived.chosen) else {
        return Ok(false);
    };
    let new = New {
        principal,
        example: archived.example.as_deref(),
        file: &archived.file,
        chosen: &chosen,
        on_tv: archived.on_tv,
        operation: &format!("restored:{}", uuid()?),
        now,
    };
    let Ok(helper) = keep::<C>(db, &new)? else {
        return Ok(false);
    };
    let creation = crate::keeping::read::<C>(&helper)?;
    let own = [(diary::PAGE, 1), (diary::NOTED, limits::NOTED)];
    let declared = creation.lists.iter().map(|list| (list.id.as_str(), list.most));
    for (list, most) in declared.chain(own) {
        let rows = archived.lists.get(list).map_or(&[][..], Vec::as_slice).iter();
        let rows: Vec<Row> = rows.filter_map(|row| stored::read_row(row)).take(most).collect();
        lists::write(db, &helper.id, principal, list, &rows)?;
    }
    let state = if archived.on { State::On } else { State::Paused };
    for change in [Edit::State(state), Edit::Messages(archived.messages)] {
        if edit::<C>(db, principal, &helper.id, change, now)?.is_err() {
            return Ok(false);
        }
    }
    db.execute("UPDATE helper SET changed_at=created_at WHERE id=?", params![helper.id])?;
    Ok(true)
}

pub(crate) fn restore<C: Creations>(
    db: &Connection,
    principal: &str,
    archived: &[Archived],
    now: i64,
) -> Result<usize> {
    let here = list(db, principal)?;
    let mut restored = 0;
    for old in archived {
        let same = here
            .iter()
            .any(|helper| helper.file == old.file && stored::chosen(&helper.chosen) == old.chosen);
        if !same && restore_one::<C>(db, principal, old, now)? {
            restored += 1;
        }
    }
    Ok(restored)
}
