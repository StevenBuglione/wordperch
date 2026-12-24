use rusqlite::{Connection, params};
use wordperch_sources_api::records::{CreditedText, PersonLookup, PersonRecord};
use wordperch_sources_api::source::Introduction;
use wordperch_sources_api::{ENGLISH, LANGUAGE_KEPT_SECONDS, LANGUAGES};

const DAY: i64 = 24 * 60 * 60;

pub(crate) fn read_in(db: &Connection, languages: &[&str], now: i64) -> rusqlite::Result<()> {
    for language in languages.iter().filter(|one| LANGUAGES.contains(one)) {
        db.prepare_cached(
            "INSERT INTO reader_language(language, used_at) VALUES(?,?)
             ON CONFLICT DO UPDATE SET used_at=excluded.used_at WHERE used_at<=excluded.used_at-?",
        )?
        .execute(params![language, now, DAY])?;
    }
    db.prepare_cached("DELETE FROM reader_language WHERE used_at<=?")?
        .execute([now - LANGUAGE_KEPT_SECONDS])?;
    Ok(())
}

pub(crate) fn used(db: &Connection, now: i64) -> rusqlite::Result<Vec<String>> {
    let mut used: Vec<String> = db
        .prepare_cached("SELECT language FROM reader_language WHERE used_at>? ORDER BY language=?, language")?
        .query_map(params![now - LANGUAGE_KEPT_SECONDS, ENGLISH], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if used.is_empty() {
        used.push(ENGLISH.to_owned());
    }
    Ok(used)
}

pub(crate) fn wanted(source: &Introduction, used: &[String]) -> Vec<String> {
    let has = |language: &String| {
        source
            .people
            .as_ref()
            .is_some_and(|about| about.languages.contains(language))
    };
    let mut wanted: Vec<String> = used.iter().filter(|one| has(one)).cloned().collect();
    let english = ENGLISH.to_owned();
    if wanted.len() < used.len() && has(&english) && !wanted.contains(&english) {
        wanted.push(english);
    }
    wanted
}

pub(crate) fn split(asked: &str) -> Vec<String> {
    asked.split_whitespace().map(str::to_owned).collect()
}

pub(crate) fn otherwise(source: &Introduction, asked: &[String], known: &[String]) -> Option<String> {
    let about = source.people.as_ref()?;
    let read = asked.iter().chain(known).any(|one| one == ENGLISH);
    let has = about.languages.iter().any(|one| one == ENGLISH);
    (has && !read && !asked.is_empty()).then(|| ENGLISH.to_owned())
}

fn is_in(text: &CreditedText, language: &str) -> bool {
    text.language.as_deref() == Some(language)
}

pub(crate) fn only_asked(record: &mut PersonRecord, lookup: &PersonLookup) {
    if lookup.languages.is_empty() {
        record.biographies.truncate(1);
        return;
    }
    let asked = |text: &CreditedText| {
        lookup
            .languages
            .iter()
            .chain(&lookup.otherwise)
            .any(|one| is_in(text, one))
    };
    record.biographies.retain(asked);
}

pub(crate) fn answered(record: &PersonRecord, lookup: &PersonLookup) -> Vec<String> {
    let has = |language: &String| record.biographies.iter().any(|text| is_in(text, language));
    let mut answered = lookup.languages.clone();
    if !answered.iter().all(has) {
        answered.extend(lookup.otherwise.clone());
    }
    answered
}
