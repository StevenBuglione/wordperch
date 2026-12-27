mod service;

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_core::language::Language;
use wordperch_library_api::inbox::told::{LoanEnd, Told};
use wordperch_store::CachedReads as _;
use wordperch_store::{Error, Result};

use crate::catalog::title;
use crate::inbox::{Post, post};
pub use wordperch_library_api::loans::{Candidate, DAYS, Loan, Reason, SECONDS};

pub const MAX_OPEN: i64 = 20;

const COLUMNS: &str = "id, book_id, lender_id, borrower_id, due_at, renewed";

fn read(r: &Row<'_>) -> rusqlite::Result<Loan> {
    Ok(Loan {
        id: r.get(0)?,
        book: r.get(1)?,
        lender: r.get(2)?,
        borrower: r.get(3)?,
        due_at: r.get(4)?,
        renewed: r.get::<_, i64>(5)? == 1,
    })
}

fn list(db: &Connection, condition: &str, args: &[&str]) -> rusqlite::Result<Vec<Loan>> {
    db.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM book_loan WHERE ended_at IS NULL {condition} ORDER BY due_at"
    ))?
    .query_map(rusqlite::params_from_iter(args), read)?
    .collect()
}

pub fn expire(db: &Connection, now: i64) -> Result<()> {
    let due: Vec<Loan> = db
        .prepare_cached(&format!(
            "SELECT {COLUMNS} FROM book_loan WHERE ended_at IS NULL AND due_at<=?"
        ))?
        .query_map([now], read)?
        .collect::<rusqlite::Result<_>>()?;
    for loan in &due {
        end(db, loan, Reason::Expired, now)?;
    }
    Ok(())
}

pub fn overdue(db: &Connection, now: i64) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM book_loan WHERE ended_at IS NULL AND due_at<=?)",
        [now],
        |r| r.get(0),
    )?)
}

pub fn open(db: &Connection, borrower: &str, book: &str, now: i64) -> Result<Option<Loan>> {
    expire(db, now)?;
    Ok(list(db, "AND borrower_id=? AND book_id=?", &[borrower, book])?
        .into_iter()
        .next())
}

pub fn by_id(db: &Connection, id: &str, now: i64) -> Result<Option<Loan>> {
    expire(db, now)?;
    Ok(list(db, "AND id=?", &[id])?.into_iter().next())
}

pub fn borrowed(db: &Connection, borrower: &str, now: i64) -> Result<Vec<Loan>> {
    expire(db, now)?;
    Ok(list(db, "AND borrower_id=?", &[borrower])?)
}

pub fn lent(db: &Connection, lender: &str, book: &str, now: i64) -> Result<Vec<Loan>> {
    expire(db, now)?;
    Ok(list(db, "AND lender_id=? AND book_id=?", &[lender, book])?)
}

pub fn lend(db: &Connection, book: &str, lender: &str, borrower: &str, now: i64, offset: i32) -> Result<Loan> {
    if lender == borrower {
        return Err(Error::Failure("invalid_loan"));
    }
    let only_recorded = db.query_row_cached(
        "SELECT count(*)>0 AND count(*)=sum(recorded) FROM catalog_book WHERE book_id=?",
        [book],
        |r| r.get::<_, Option<bool>>(0),
    )?;
    if only_recorded == Some(true) {
        return Err(Error::Failure("invalid_loan"));
    }
    if open(db, borrower, book, now)?.is_some() {
        return Err(Error::Failure("loan_exists"));
    }
    let count: i64 = db.query_row_cached(
        "SELECT count(*) FROM book_loan WHERE lender_id=? AND ended_at IS NULL",
        [lender],
        |r| r.get(0),
    )?;
    if count >= MAX_OPEN {
        return Err(Error::Failure("loan_limit"));
    }
    let loan = Loan {
        id: wordperch_store::uuid()?,
        book: book.to_owned(),
        lender: lender.to_owned(),
        borrower: borrower.to_owned(),
        due_at: now + SECONDS,
        renewed: false,
    };
    db.execute(
        "INSERT INTO book_loan(id, book_id, lender_id, borrower_id, lent_at, due_at) VALUES(?,?,?,?,?,?)",
        params![loan.id, book, lender, borrower, now, loan.due_at],
    )?;
    let title = title(db, book)?;
    let (month, day) = due_day(loan.due_at, offset);
    let told = Told::Lent {
        by: name_of(db, lender)?,
        title,
        month,
        day,
    };
    tell(db, borrower, &loan, &told, now)?;
    Ok(loan)
}

pub fn renew(db: &Connection, loan: &Loan) -> Result<Loan> {
    if loan.renewed {
        return Err(Error::Failure("loan_renewed"));
    }
    let due = loan.due_at + SECONDS;
    let changed = db.execute(
        "UPDATE book_loan SET due_at=?, renewed=1 WHERE id=? AND ended_at IS NULL AND renewed=0",
        params![due, loan.id],
    )?;
    if changed != 1 {
        return Err(Error::Failure("loan_not_found"));
    }
    Ok(Loan {
        due_at: due,
        renewed: true,
        ..loan.clone()
    })
}

pub fn end(db: &Connection, loan: &Loan, reason: Reason, now: i64) -> Result<()> {
    let ended = db.execute(
        "UPDATE book_loan SET ended_at=?, ended_reason=? WHERE id=? AND ended_at IS NULL",
        params![now, reason.as_str(), loan.id],
    )?;
    if ended != 1 {
        return Ok(());
    }
    db.execute(
        "DELETE FROM offline_access WHERE principal_id=? AND work_id=?",
        params![loan.borrower, loan.book],
    )?;
    let title = title(db, &loan.book)?;
    let (lender, borrower) = (name_of(db, &loan.lender)?, name_of(db, &loan.borrower)?);
    let ended = |why| Told::LoanEnded {
        title: title.clone(),
        why,
    };
    match reason {
        Reason::Returned => {
            let told = Told::GaveBack { by: borrower, title };
            tell(db, &loan.lender, loan, &told, now)
        }
        Reason::Recalled => {
            let told = Told::AskedBack { by: lender, title };
            tell(db, &loan.borrower, loan, &told, now)
        }
        Reason::Expired => {
            tell(db, &loan.borrower, loan, &ended(LoanEnd::WentBack(lender)), now)?;
            let told = Told::LoanIsBack { by: borrower, title };
            tell(db, &loan.lender, loan, &told, now)
        }
        Reason::LenderLostAccess => tell(db, &loan.borrower, loan, &ended(LoanEnd::LenderLostIt(lender)), now),
        Reason::LendingOff => tell(db, &loan.borrower, loan, &ended(LoanEnd::LendingOff), now),
    }
}

pub fn end_all(db: &Connection, now: i64) -> Result<()> {
    for loan in &list(db, "", &[])? {
        end(db, loan, Reason::LendingOff, now)?;
    }
    Ok(())
}

fn name_of(db: &Connection, id: &str) -> rusqlite::Result<Option<String>> {
    db.query_row_cached("SELECT name FROM library_reader WHERE id=?", [id], |r| r.get(0))
        .optional()
}

pub fn reader_name(db: &Connection, id: &str) -> rusqlite::Result<String> {
    Ok(name_of(db, id)?.unwrap_or_else(|| "A reader".to_owned()))
}

pub fn household(db: &Connection, connection: &str, except: &[&str]) -> rusqlite::Result<Vec<Candidate>> {
    let all = db
        .prepare_cached(
            "SELECT id, name FROM library_reader WHERE (connection_id=? AND active=1)
             OR id IN (SELECT principal_id FROM reader_account) ORDER BY name COLLATE NOCASE",
        )?
        .query_map([connection], |r| {
            Ok(Candidate {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(all.into_iter().filter(|c| !except.contains(&c.id.as_str())).collect())
}

fn tell(db: &Connection, reader: &str, loan: &Loan, told: &Told, now: i64) -> Result<()> {
    let words = told.words(Language::English);
    let source = format!("loan:{}", loan.id);
    post(
        db,
        &Post {
            principal: reader,
            kind: "loan",
            title: &words.title,
            body: &words.body,
            told: Some(told),
            source: &source,
            book: Some(&loan.book),
            spoiler_chapter: None,
        },
        now,
    )
}

fn due_day(at: i64, offset: i32) -> (u8, u8) {
    let (_, month, day) = wordperch_core::java::civil(wordperch_core::java::day_of(at, offset));
    (
        u8::try_from(month).unwrap_or_default(),
        u8::try_from(day).unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_dates_are_written_in_the_servers_zone() {
        let at = 1_772_926_200;
        assert_eq!(due_day(at, 0), (3, 7));
        assert_eq!(due_day(at, 3600), (3, 8));
        assert_eq!(due_day(at, -5 * 3600), (3, 7));
    }
}
