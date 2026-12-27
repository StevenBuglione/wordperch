mod service;

use std::collections::HashMap;

use wordperch_core::language::Language;
use wordperch_store::{Error, Result};

use super::books;
use super::calendar::{self, THEMES};
use super::date::Date;
use super::editions::{self, Edition};
use rusqlite::Connection;
pub use wordperch_library_api::home::admin::{Change, DateInput, Home, OwnerDate, Preview, Row, Theme};

fn preview(edition: Edition, titles: &HashMap<String, String>) -> Preview {
    Preview {
        day: edition.day,
        source: edition.source,
        rows: edition
            .rows
            .into_iter()
            .map(|r| Row {
                books: r.books.len(),
                sample: r
                    .books
                    .iter()
                    .take(5)
                    .filter_map(|id| titles.get(id).cloned())
                    .collect(),
                theme: r.theme,
                title: r.title,
                why: r.why,
                accent: r.accent,
                lead: r.lead,
                pinned: r.pinned,
            })
            .collect(),
    }
}

pub fn view(db: &Connection, connection: &str, today: Date, now: i64, language: Language) -> Result<Home> {
    let said = |day: Date| day.short_month_day_in(language);
    let s = editions::settings(db)?;
    let titles: HashMap<String, String> = books::household(db, connection)?
        .into_iter()
        .map(|b| (b.id, b.title))
        .collect();
    let themes = THEMES
        .iter()
        .map(|t| {
            let w = calendar::window(t, today).unwrap_or_else(|| calendar::upcoming(t, today));
            Theme {
                id: t.id,
                title: t.title(language),
                window: format!("{} \u{2013} {}", said(w.from), said(w.to)),
                showing: w.covers(today),
                off: s.off.iter().any(|o| o == t.id),
            }
        })
        .collect();
    let dates = editions::dates(db)?
        .into_iter()
        .map(|d| OwnerDate {
            off: s.off.contains(&d.id),
            id: d.id,
            title: d.title,
            starts: d.starts.to_string(),
            ends: d.ends.to_string(),
            words: d.words,
            yearly: d.yearly,
        })
        .collect();
    let first = editions::for_day(db, connection, today, now)?;
    let next = if s.frozen.is_some() {
        editions::for_day(db, connection, today, now)?
    } else {
        editions::preview(db, connection, today.after(1))?
    };
    Ok(Home {
        ai: false,
        ai_available: false,
        frozen: s.frozen,
        pinned: s.pinned,
        holidays: s.holidays,
        themes,
        dates,
        today: preview(editions::said(db, first, language)?, &titles),
        tomorrow: preview(editions::said(db, next, language)?, &titles),
    })
}

fn known(db: &Connection, id: &str) -> Result<bool> {
    Ok(THEMES.iter().any(|t| t.id == id) || editions::dates(db)?.iter().any(|d| d.id == id))
}

pub fn change(db: &Connection, connection: &str, today: Date, change: &Change, now: i64) -> Result<()> {
    let refused = Error::Failure("invalid_home_change");
    let mut s = editions::settings(db)?;
    if let Some(id) = &change.turn_off {
        if !known(db, id)? {
            return Err(refused);
        }
        if !s.off.contains(id) {
            s.off.push(id.clone());
        }
        s.pinned = s.pinned.filter(|p| p != id);
    }
    if let Some(id) = &change.turn_on {
        s.off.retain(|o| o != id);
    }
    if let Some(id) = &change.pin {
        if !id.is_empty() && !known(db, id)? {
            return Err(refused);
        }
        s.pinned = (!id.is_empty()).then(|| id.clone());
        s.off.retain(|o| o != id);
    }
    if change.ai == Some(true) {
        return Err(refused);
    }
    if let Some(holidays) = change.holidays {
        s.holidays = holidays;
    }
    if let Some(frozen) = change.frozen {
        s.frozen = if frozen {
            Some(editions::for_day(db, connection, today, now)?.day)
        } else {
            None
        };
    }
    editions::save_settings(db, &s)?;
    let rows = change.turn_off.is_some() || change.turn_on.is_some() || change.pin.is_some();
    if rows || change.holidays.is_some() || change.frozen == Some(false) {
        editions::forget(db, today, today, None)?;
    }
    Ok(())
}
