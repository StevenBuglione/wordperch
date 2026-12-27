use rusqlite::{Connection, OptionalExtension as _, Transaction, params};

use super::passwords::has_table;

struct Private {
    entry: String,
    library: String,
    owner: Option<String>,
    work: Option<String>,
}

pub(super) fn keep(from: &Connection, to: &Transaction<'_>) -> rusqlite::Result<bool> {
    if !has_table(from, "added_library")? || !has_table(to, "added_library")? {
        return Ok(true);
    }
    let today = private(from);
    let complete = today.is_ok();
    for book in today.unwrap_or_default() {
        if is_shared(to, &book.entry)? {
            close(to, &book)?;
        }
    }
    Ok(complete)
}

fn private(from: &Connection) -> rusqlite::Result<Vec<Private>> {
    from.prepare(
        "SELECT f.id,a.connection_id,a.owner_id,(SELECT c.work_id FROM library_copy c
            WHERE c.connection_id='native-folders' AND c.upstream_chapter=f.id LIMIT 1)
         FROM folder_entry f JOIN added_library a USING(connection_id) WHERE a.shared=0",
    )?
    .query_map([], |row| {
        Ok(Private {
            entry: row.get(0)?,
            library: row.get(1)?,
            owner: row.get(2)?,
            work: row.get(3)?,
        })
    })?
    .collect()
}

fn is_shared(to: &Transaction<'_>, entry: &str) -> rusqlite::Result<bool> {
    to.prepare_cached(
        "SELECT 1 FROM folder_entry f JOIN added_library a USING(connection_id) WHERE f.id=? AND a.shared=1",
    )?
    .exists([entry])
}

fn close(to: &Transaction<'_>, book: &Private) -> rusqlite::Result<()> {
    let library = library_of(to, book)?;
    let moved = to.execute(
        "UPDATE OR IGNORE folder_entry SET connection_id=?,changed_at=changed_at+1 WHERE id=?",
        params![library, book.entry],
    )?;
    if moved == 0 {
        to.execute(
            "UPDATE folder_entry SET missing_since=changed_at WHERE id=? AND missing_since IS NULL",
            [&book.entry],
        )?;
    }
    to.execute(
        "UPDATE added_book SET audience='private' WHERE entry_id=?",
        [&book.entry],
    )?;
    take_apart(to, book)?;
    list_again(to, book, &library)
}

fn library_of(to: &Transaction<'_>, book: &Private) -> rusqlite::Result<String> {
    let owner = to
        .query_row("SELECT id FROM library_reader WHERE id=?", [&book.owner], |row| {
            row.get::<_, String>(0)
        })
        .optional()?;
    let known: Option<String> = to
        .query_row(
            "SELECT connection_id FROM added_library WHERE shared=0 AND (owner_id=?1 OR connection_id=?2)
             ORDER BY owner_id IS ?1 DESC LIMIT 1",
            params![owner, book.library],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(known) = known {
        return Ok(known);
    }
    to.execute(
        "INSERT INTO library_connection(id,base_url,saved_provider) VALUES(?,'added:','added-private') ON CONFLICT DO NOTHING",
        [&book.library],
    )?;
    to.execute(
        "INSERT INTO library_member(connection_id,key,name,provider,position,owner_link,added_at)
         SELECT ?1,substr(?1,length('member-')+1),'My books','added-private',coalesce(max(position),0)+1,X'',unixepoch()
         FROM library_member",
        [&book.library],
    )?;
    to.execute(
        "INSERT INTO folder_source(connection_id,directory,writable,device) VALUES(?1,'.added-'||?1,0,'')",
        [&book.library],
    )?;
    to.execute(
        "INSERT INTO added_library(connection_id,owner_id,shared) VALUES(?,?,0)",
        params![book.library, owner],
    )?;
    Ok(book.library.clone())
}

fn take_apart(to: &Transaction<'_>, book: &Private) -> rusqlite::Result<()> {
    let Some(work) = &book.work else {
        return Ok(());
    };
    to.execute(
        "INSERT INTO library_series(id) VALUES(?) ON CONFLICT DO NOTHING",
        [work],
    )?;
    to.execute("DELETE FROM work_alias WHERE ?1 IN (alias,work_id)", [work])?;
    to.execute(
        "DELETE FROM catalog_book WHERE book_id<>?2 AND copy_id IN (SELECT id FROM library_copy
            WHERE connection_id='native-folders' AND upstream_chapter=?1)",
        [&book.entry, work],
    )?;
    to.execute(
        "UPDATE library_copy SET work_id=?2 WHERE connection_id='native-folders' AND upstream_chapter=?1",
        [&book.entry, work],
    )?;
    Ok(())
}

fn list_again(to: &Transaction<'_>, book: &Private, library: &str) -> rusqlite::Result<()> {
    let series: Option<String> = to
        .query_row(
            "SELECT upstream_series FROM library_copy WHERE connection_id='native-folders' AND upstream_chapter=?",
            [&book.entry],
            |row| row.get(0),
        )
        .optional()?;
    let Some(series) = series else {
        return Ok(());
    };
    let shares_its_series = to
        .prepare("SELECT 1 FROM catalog_book WHERE connection_id='native-folders' AND upstream_series=? AND upstream_chapter<>?")?
        .exists([&series, &book.entry])?;
    if shares_its_series {
        to.execute(
            "DELETE FROM catalog_book WHERE connection_id='native-folders' AND upstream_series=? AND upstream_chapter=?",
            [&series, &book.entry],
        )?;
        to.execute(
            "UPDATE catalog_series SET changed_at='' WHERE connection_id='native-folders' AND upstream_id=?",
            [&series],
        )?;
    } else {
        to.execute(
            "UPDATE catalog_series SET library_id=? WHERE connection_id='native-folders' AND upstream_id=?",
            [library, &series],
        )?;
    }
    Ok(())
}
