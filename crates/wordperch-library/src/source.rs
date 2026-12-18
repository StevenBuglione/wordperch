//! The first library's source: connecting it and replacing it with another Kavita (Kotlin `library/LibrarySource.kt`
//! and the storage half of `LibrarySetup.configure`, `reviewReplacement` and `replace`).
//!
//! A replacement is reviewed first: the owner's session, the new address and its installation are kept for ten
//! minutes. Activating it makes a new connection one generation on, signs out everyone signed in through the old one
//! and makes its readers inactive.

use std::fmt::Write as _;

use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde::Serialize;
use unicode_normalization::UnicodeNormalization as _;
use wordperch_accounts::{Error, Result, identity, owner};
use wordperch_crypto::tokens::{verifier, verifier_matches};
use wordperch_domain::kotlin;

/// How long a reviewed replacement may be activated, in seconds.
const REVIEW_SECONDS: i64 = 600;

/// The library readers sign in to (`LibrarySource`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub id: String,
    pub generation: i64,
    /// The base URL as stored: `URI.toASCIIString()` of the checked address.
    pub origin: String,
    pub install_id: Option<String>,
}

/// Kotlin's `Kavita.parse(value, allowPrivateHttp).toASCIIString()`: the trimmed address without trailing `/`, which
/// `java.net.URI` finds a server host in, with no user information, query or fragment, a port up to 65535, a path
/// `normalize()` leaves alone and no `%` in it, over HTTPS (or HTTP with `allow_http`). `None` where Kotlin refuses it.
#[must_use]
pub fn origin(value: &str, allow_http: bool) -> Option<String> {
    let candidate = kotlin::trim(value).trim_end_matches('/');
    // A query, even an empty one, is refused; so is `%`: in the path by name, and in the authority because Java then
    // reads it as a registry name, with no host.
    if candidate.contains(['?', '%']) {
        return None;
    }
    let uri = identity::java_server_uri(candidate)?;
    if uri
        .port
        .is_some_and(|p| !p.is_empty() && p.parse::<u32>().map_or(true, |n| n > 65_535))
    {
        return None;
    }
    if !(uri.scheme == "https" || (allow_http && uri.scheme == "http")) {
        return None;
    }
    // `normalize()` drops `.` and `..` segments and repeated slashes, and the address must come out unchanged.
    if uri
        .rest
        .split('/')
        .skip(1)
        .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return None;
    }
    Some(to_ascii(candidate))
}

/// `URI.toASCIIString()`: text with a character beyond ASCII is put in NFC and its UTF-8 bytes escaped.
fn to_ascii(text: &str) -> String {
    if text.is_ascii() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len() * 3);
    for b in text.nfc().collect::<String>().bytes() {
        if b.is_ascii() {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// The first library, if one is connected (`activeSource`).
pub fn active(db: &Connection) -> rusqlite::Result<Option<Source>> {
    db.query_row(
        "SELECT c.id,c.generation,c.base_url,c.kavita_install_id
         FROM library_connection c JOIN library_active_source a ON a.connection_id=c.id WHERE a.singleton=1",
        [],
        |r| {
            Ok(Source {
                id: r.get(0)?,
                // `getInt` reads NULL as 0.
                generation: r.get::<_, Option<i64>>(1)?.unwrap_or(0),
                origin: r.get(2)?,
                install_id: r.get(3)?,
            })
        },
    )
    .optional()
}

/// `installSource`: a new connection, made the first library.
fn install(db: &Connection, generation: i64, origin: &str, install_id: Option<&str>) -> Result<Source> {
    let source = Source {
        id: wordperch_accounts::uuid()?,
        generation,
        origin: origin.to_owned(),
        install_id: install_id.map(str::to_owned),
    };
    db.execute(
        "INSERT INTO library_connection(id,generation,base_url,kavita_install_id) VALUES(?,?,?,?)",
        params![source.id, generation, origin, install_id],
    )?;
    db.execute(
        "INSERT INTO library_active_source VALUES(1,?) ON CONFLICT(singleton) DO UPDATE SET connection_id=excluded.connection_id",
        [&source.id],
    )?;
    Ok(source)
}

/// The transaction of `LibrarySetup.load` at start: the first library, or `origin` (`WORDPERCH_KAVITA_URL`, checked)
/// made the first library when there is none yet.
///
/// # Errors
/// The database refused the read or the write.
pub fn active_or_install(tx: &Transaction<'_>, origin: &str) -> Result<Source> {
    match active(tx)? {
        Some(source) => Ok(source),
        None => install(tx, 1, origin, None),
    }
}

/// The transaction of `LibrarySetup.configure`: `existing` is the first library's connection read before Kavita was
/// asked. With none, `origin` becomes the first library; else its installation is recorded once known.
pub fn connect(tx: &Transaction<'_>, existing: Option<&str>, origin: &str, install_id: Option<&str>) -> Result<()> {
    let current = active(tx)?;
    if current.as_ref().map(|c| c.id.as_str()) != existing {
        return Err(Error::Failure("source_changed"));
    }
    let Some(current) = current else {
        install(tx, 1, origin, install_id)?;
        return Ok(());
    };
    let Some(install_id) = install_id else {
        return Ok(());
    };
    if current.install_id.as_deref().is_some_and(|known| known != install_id) {
        return Err(Error::Failure("source_changed"));
    }
    tx.execute(
        "UPDATE library_connection SET kavita_install_id=? WHERE id=?",
        params![install_id, current.id],
    )?;
    Ok(())
}

/// What the old source keeps when it is replaced (`SourceArchiveCounts`).
#[derive(Debug, Serialize)]
pub struct ArchiveCounts {
    pub readers: i64,
    pub titles: i64,
    pub checkpoints: i64,
}

fn archive_counts(db: &Connection, source: &str) -> rusqlite::Result<ArchiveCounts> {
    db.query_row(
        "SELECT (SELECT count(*) FROM library_reader WHERE connection_id=?1),
                (SELECT count(DISTINCT work_id) FROM library_copy WHERE connection_id=?1),
                (SELECT count(*) FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id
                    WHERE e.series_id IN (SELECT work_id FROM library_copy WHERE connection_id=?1))",
        [source],
        |r| {
            Ok(ArchiveCounts {
                readers: r.get(0)?,
                titles: r.get(1)?,
                checkpoints: r.get(2)?,
            })
        },
    )
}

/// `SourceReplacementPreview`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub review_id: String,
    pub current_generation: i64,
    pub next_generation: i64,
    pub origin: String,
    pub version: String,
    pub available_libraries: usize,
    pub archived: ArchiveCounts,
    pub expires_at: i64,
    pub matches_current_installation: bool,
}

/// What Kavita said about the new source: its installation, version and how many libraries the key sees.
#[derive(Debug, Clone)]
pub struct Reviewed<'a> {
    pub origin: &'a str,
    pub install_id: &'a str,
    pub version: &'a str,
    pub libraries: usize,
}

fn owner_signed_in(db: &Connection, token: &str, now: i64) -> Result<()> {
    match owner::for_session(db, Some(token), now)? {
        Some(_) => Ok(()),
        None => Err(Error::Failure("owner_required")),
    }
}

/// The transaction of `reviewReplacement`: the owner `token` still signed in, a first library to replace, then the
/// review kept for ten minutes in place of any earlier one.
pub fn review(tx: &Transaction<'_>, token: &str, next: &Reviewed<'_>, now: i64) -> Result<Preview> {
    owner_signed_in(tx, token, now)?;
    let current = active(tx)?.ok_or(Error::Failure("source_not_configured"))?;
    let id = wordperch_accounts::uuid()?;
    let expires = now + REVIEW_SECONDS;
    tx.execute(
        "INSERT INTO library_replacement_review VALUES(1,?,?,?,?,?,?,NULL)
         ON CONFLICT(singleton) DO UPDATE SET id=excluded.id,owner_session=excluded.owner_session,
             previous_source=excluded.previous_source,origin=excluded.origin,kavita_install_id=excluded.kavita_install_id,
             expires_at=excluded.expires_at,activated_source=NULL",
        params![
            id,
            verifier(token).as_slice(),
            current.id,
            next.origin,
            next.install_id,
            expires
        ],
    )?;
    Ok(Preview {
        review_id: id,
        current_generation: current.generation,
        next_generation: current.generation + 1,
        origin: next.origin.to_owned(),
        version: next.version.to_owned(),
        available_libraries: next.libraries,
        archived: archive_counts(tx, &current.id)?,
        expires_at: expires,
        matches_current_installation: current.install_id.as_deref() == Some(next.install_id),
    })
}

/// A kept review (`ReplacementReview`).
#[derive(Debug, Clone)]
pub struct Review {
    pub previous: String,
    pub origin: String,
    pub install_id: String,
    pub activated: Option<String>,
}

/// `replacementReview`: the review `id` the owner `token` made, unless it has expired.
fn kept(db: &Connection, token: &str, id: &str, now: i64) -> Result<Review> {
    type Row = (Option<Vec<u8>>, String, String, String, i64, Option<String>);
    let row: Option<Row> = db
        .query_row(
            "SELECT owner_session,previous_source,origin,kavita_install_id,expires_at,activated_source
             FROM library_replacement_review WHERE singleton=1 AND id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()?;
    match row {
        Some((Some(owner), previous, origin, install_id, expires, activated))
            if verifier_matches(token, &owner) && expires > now =>
        {
            Ok(Review {
                previous,
                origin,
                install_id,
                activated,
            })
        }
        _ => Err(Error::Failure("source_review_expired")),
    }
}

/// The first read of `replace`: the owner, their review, and the first library still the one it replaces (or the one
/// it made).
pub fn reviewed(db: &Connection, token: &str, id: &str, now: i64) -> Result<Review> {
    owner_signed_in(db, token, now)?;
    let review = kept(db, token, id, now)?;
    let current = active(db)?.map(|s| s.id);
    let known = current.is_some_and(|c| c == review.previous || review.activated.as_ref() == Some(&c));
    if known {
        Ok(review)
    } else {
        Err(Error::Failure("source_changed"))
    }
}

/// The transaction of `replace`: the owner and the review checked again, then the replacement made once. Activating
/// a review again answers with the source it made. The generation now served.
pub fn activate(tx: &Transaction<'_>, token: &str, id: &str, now: i64) -> Result<i64> {
    owner_signed_in(tx, token, now)?;
    let review = kept(tx, token, id, now)?;
    let current = active(tx)?.ok_or(Error::Failure("source_not_configured"))?;
    if review.activated.as_deref() == Some(current.id.as_str()) {
        return Ok(current.generation);
    }
    // `finishReplacement`.
    if review.previous != current.id {
        return Err(Error::Failure("source_changed"));
    }
    let next = install(tx, current.generation + 1, &review.origin, Some(&review.install_id))?;
    retire(tx, &current.id)?;
    tx.execute(
        "UPDATE library_replacement_review SET activated_source=? WHERE singleton=1",
        [&next.id],
    )?;
    tx.execute(
        "INSERT INTO installation_audit(action,occurred_at) VALUES('library-source-replaced',?)",
        [now],
    )?;
    Ok(next.generation)
}

/// `retireSourceCredentials`: everyone signed in through the old source is signed out, its invitations and paired
/// TVs go, and its readers become inactive.
fn retire(db: &Connection, source: &str) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM reader_session WHERE reader_id IN (SELECT id FROM library_reader WHERE connection_id=?)",
        [source],
    )?;
    db.execute("DELETE FROM reader_invitation WHERE connection_id=?", [source])?;
    for table in ["display_device", "display_pairing"] {
        db.execute(
            &format!("DELETE FROM {table} WHERE principal_id IN (SELECT id FROM library_reader WHERE connection_id=?)"),
            [source],
        )?;
    }
    db.execute("UPDATE library_reader SET active=0 WHERE connection_id=?", [source])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins_are_checked_as_kotlin_parses_them() {
        let ok = |v: &str, http: bool| origin(v, http);
        assert_eq!(
            ok(" https://kavita.example/sub/ ", false).as_deref(),
            Some("https://kavita.example/sub")
        );
        assert_eq!(
            ok("http://127.0.0.1:5000//", true).as_deref(),
            Some("http://127.0.0.1:5000")
        );
        assert_eq!(ok("http://127.0.0.1:5000", false), None);
        assert_eq!(ok("HTTPS://kavita.example", false), None);
        assert_eq!(
            ok("https://kavita.example:", false).as_deref(),
            Some("https://kavita.example:")
        );
        assert_eq!(
            ok("https://[::1]:8443/k", false).as_deref(),
            Some("https://[::1]:8443/k")
        );
        for refused in [
            "https://kavita.example:65536",
            "https://kavita.example?",
            "https://kavita.example/a?b=1",
            "https://kavita.example#top",
            "https://me@kavita.example",
            "https://kavita.example/a%20b",
            "https://kavita.example/./a",
            "https://kavita.example/a/../b",
            "https://kavita.example//a",
            "https://kavita_example",
            "https://kavita.example/a b",
            "https:kavita.example",
            "ftp://kavita.example",
            "",
        ] {
            assert_eq!(ok(refused, true), None, "{refused}");
        }
        // A character beyond ASCII is kept in NFC and escaped.
        assert_eq!(
            ok("https://kavita.example/bu\u{0308}cher", false).as_deref(),
            Some("https://kavita.example/b%C3%BCcher")
        );
    }
}
