use rusqlite::{Connection, OptionalExtension as _, Row, params};
use serde::Serialize;
use wordperch_accounts::{Error, Result};

use crate::catalog::title;
use crate::inbox::{Post, post};

pub const DAYS: i64 = 21;
pub const SECONDS: i64 = DAYS * 24 * 3600;
pub const MAX_OPEN: i64 = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loan {
    pub id: String,
    pub book: String,
    pub lender: String,
    pub borrower: String,
    pub due_at: i64,
    pub renewed: bool,
}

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

pub fn day(at: i64, offset: i32) -> String {
    let (_, month, day) = wordperch_domain::java::civil(wordperch_domain::java::day_of(at, offset));
    format!("{} {day}", MONTHS[(month as usize).saturating_sub(1) % 12])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_dates_are_written_in_the_servers_zone() {
        let at = 1_772_926_200;
        assert_eq!(day(at, 0), "March 7");
        assert_eq!(day(at, 3600), "March 8");
        assert_eq!(day(at, -5 * 3600), "March 7");
    }
}
