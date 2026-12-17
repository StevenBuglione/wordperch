//! Loans between readers in the household (Kotlin `library/Loans.kt`): read access to one work for 21 days,
//! renewable once.
//!
//! Every function takes the caller's connection, so a loan changes in the same transaction as what it's checked
//! against. Every read first ends the loans that are past due, **any reader's**, telling both readers in their Inbox
//! and taking back the borrower's offline access: a Rust read path must use the writer connection, as Kotlin's do.
//! Times are epoch seconds.

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use serde::Serialize;
use wordperch_accounts::{Error, Result};

use crate::catalog::title;
use crate::inbox::{Post, post};

pub const DAYS: i64 = 21;
pub const SECONDS: i64 = DAYS * 24 * 3600;
/// Open loans one lender may have at a time, so lending stays person to person.
pub const MAX_OPEN: i64 = 20;

/// One loan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loan {
    pub id: String,
    pub book: String,
    pub lender: String,
    pub borrower: String,
    pub due_at: i64,
    pub renewed: bool,
}

/// Why a loan ended, as `book_loan.ended_reason` stores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Returned,
    Recalled,
    Expired,
    LenderLostAccess,
    LendingOff,
}

impl Reason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Returned => "returned",
            Self::Recalled => "recalled",
            Self::Expired => "expired",
            Self::LenderLostAccess => "lender_lost_access",
            Self::LendingOff => "lending_off",
        }
    }
}

/// A household reader the lender may lend a book to.
#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub id: String,
    pub name: String,
}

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
    db.prepare(&format!(
        "SELECT {COLUMNS} FROM book_loan WHERE ended_at IS NULL {condition} ORDER BY due_at"
    ))?
    .query_map(rusqlite::params_from_iter(args), read)?
    .collect()
}

/// Ends every open loan that is past due, telling both readers.
pub fn expire(db: &Connection, now: i64) -> Result<()> {
    let due: Vec<Loan> = db
        .prepare(&format!(
            "SELECT {COLUMNS} FROM book_loan WHERE ended_at IS NULL AND due_at<=?"
        ))?
        .query_map([now], read)?
        .collect::<rusqlite::Result<_>>()?;
    for loan in &due {
        end(db, loan, Reason::Expired, now)?;
    }
    Ok(())
}

/// `borrower`'s open loan of `book`, if any.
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

/// Open loans `borrower` holds, soonest due first.
pub fn borrowed(db: &Connection, borrower: &str, now: i64) -> Result<Vec<Loan>> {
    expire(db, now)?;
    Ok(list(db, "AND borrower_id=?", &[borrower])?)
}

/// Open loans of `book` made by `lender`.
pub fn lent(db: &Connection, lender: &str, book: &str, now: i64) -> Result<Vec<Loan>> {
    expire(db, now)?;
    Ok(list(db, "AND lender_id=? AND book_id=?", &[lender, book])?)
}

/// Lends `book` from `lender` to `borrower`, who are both checked by the caller, and tells the borrower. `offset`
/// is the server's own UTC offset at the due date, in seconds (Kotlin formats the date in `ZoneId.systemDefault()`).
pub fn lend(db: &Connection, book: &str, lender: &str, borrower: &str, now: i64, offset: i32) -> Result<Loan> {
    if lender == borrower {
        return Err(Error::Failure("invalid_loan"));
    }
    if open(db, borrower, book, now)?.is_some() {
        return Err(Error::Failure("loan_exists"));
    }
    let count: i64 = db.query_row(
        "SELECT count(*) FROM book_loan WHERE lender_id=? AND ended_at IS NULL",
        [lender],
        |r| r.get(0),
    )?;
    if count >= MAX_OPEN {
        return Err(Error::Failure("loan_limit"));
    }
    let loan = Loan {
        id: wordperch_accounts::uuid()?,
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
    let headline = format!("{} lent you {title}", reader_name(db, lender)?);
    let body = format!(
        "It's yours to read until {}. Your place, notes and highlights stay yours after you give it back.",
        day(loan.due_at, offset)
    );
    tell(db, borrower, &loan, &headline, &body, now)?;
    Ok(loan)
}

/// The server's own UTC offset at `at`, in seconds, as `ZoneId.systemDefault()` gives it: SQLite's `localtime`
/// reads the same zone (`TZ`, else `/etc/localtime`) as the JVM does.
pub fn server_offset(db: &Connection, at: i64) -> rusqlite::Result<i32> {
    let offset: i64 = db.query_row(
        "SELECT CAST(strftime('%s', datetime(?1, 'unixepoch', 'localtime')) AS INTEGER) - ?1",
        [at],
        |r| r.get(0),
    )?;
    Ok(i32::try_from(offset).unwrap_or(0))
}

/// One renewal: 21 more days from when the loan was due.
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

/// Ends `loan` for `reason`, takes back the borrower's offline access to the book, and tells whoever didn't end it.
/// The borrower's own notes, place and reading stay.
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
    let kept = "Your place, notes and highlights stay yours.";
    match reason {
        Reason::Returned => {
            let headline = format!("{} gave back {title}", reader_name(db, &loan.borrower)?);
            tell(db, &loan.lender, loan, &headline, "It's no longer lent to anyone.", now)
        }
        Reason::Recalled => {
            let headline = format!("{} asked for {title} back", reader_name(db, &loan.lender)?);
            tell(db, &loan.borrower, loan, &headline, kept, now)
        }
        Reason::Expired => {
            let body = format!("It went back to {}. {kept}", reader_name(db, &loan.lender)?);
            tell(
                db,
                &loan.borrower,
                loan,
                &format!("Your loan of {title} has ended"),
                &body,
                now,
            )?;
            let body = format!("{}'s loan ended.", reader_name(db, &loan.borrower)?);
            tell(db, &loan.lender, loan, &format!("{title} is back"), &body, now)
        }
        Reason::LenderLostAccess => {
            let body = format!("{} can no longer open it. {kept}", reader_name(db, &loan.lender)?);
            tell(
                db,
                &loan.borrower,
                loan,
                &format!("Your loan of {title} has ended"),
                &body,
                now,
            )
        }
        Reason::LendingOff => {
            let body = format!("Your server's owner turned lending off. {kept}");
            tell(
                db,
                &loan.borrower,
                loan,
                &format!("Your loan of {title} has ended"),
                &body,
                now,
            )
        }
    }
}

/// Ends every open loan, for when the owner turns lending off.
pub fn end_all(db: &Connection, now: i64) -> Result<()> {
    for loan in &list(db, "", &[])? {
        end(db, loan, Reason::LendingOff, now)?;
    }
    Ok(())
}

pub fn reader_name(db: &Connection, id: &str) -> rusqlite::Result<String> {
    Ok(db
        .query_row("SELECT name FROM library_reader WHERE id=?", [id], |r| r.get(0))
        .optional()?
        .unwrap_or_else(|| "A reader".to_owned()))
}

/// Active readers of the home library, other than `except`, A to Z.
pub fn household(db: &Connection, connection: &str, except: &[&str]) -> rusqlite::Result<Vec<Candidate>> {
    let all = db
        .prepare("SELECT id, name FROM library_reader WHERE connection_id=? AND active=1 ORDER BY name COLLATE NOCASE")?
        .query_map([connection], |r| {
            Ok(Candidate {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(all.into_iter().filter(|c| !except.contains(&c.id.as_str())).collect())
}

/// Each note replaces the last one about the same loan, so a reader's Inbox holds one line per loan.
fn tell(db: &Connection, reader: &str, loan: &Loan, title: &str, body: &str, now: i64) -> Result<()> {
    let source = format!("loan:{}", loan.id);
    post(
        db,
        &Post {
            principal: reader,
            kind: "loan",
            title,
            body,
            source: &source,
            book: Some(&loan.book),
            spoiler_chapter: None,
        },
        now,
    )
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// `DateTimeFormatter.ofPattern("MMMM d", Locale.US)` at `offset` seconds from UTC: `March 7`.
pub fn day(at: i64, offset: i32) -> String {
    let (_, month, day) = wordperch_domain::java::civil(wordperch_domain::java::day_of(at, offset));
    format!("{} {day}", MONTHS[(month as usize).saturating_sub(1) % 12])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_dates_read_as_kotlin_writes_them() {
        // 2026-03-07T23:30:00Z.
        let at = 1_772_926_200;
        assert_eq!(day(at, 0), "March 7");
        assert_eq!(day(at, 3600), "March 8");
        assert_eq!(day(at, -5 * 3600), "March 7");
    }

    #[test]
    fn the_server_offset_is_whole_minutes_within_a_day() {
        let db = rusqlite::Connection::open_in_memory().expect("database");
        let offset = server_offset(&db, 1_772_926_200).expect("offset");
        assert!(offset.abs() <= 18 * 3600 && offset % 60 == 0, "{offset}");
    }
}
