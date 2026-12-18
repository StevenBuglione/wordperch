//! The owner's Home controls (Kotlin `library/HomeRoutes.kt`, #99): themes and dates, a pinned row, freezing, and
//! today's and tomorrow's editions as previews. The household model is retired (D4, #271): `aiAvailable` is false
//! and `ai` can't be turned on.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};

use super::books;
use super::calendar::{self, THEMES};
use super::date::Date;
use super::editions::{self, Edition};
use rusqlite::Connection;

/// `AdminHomeTheme`: a theme's usual window, whether it shows today, and whether the owner turned it off.
#[derive(Debug, Clone, Serialize)]
pub struct Theme {
    pub id: &'static str,
    pub title: &'static str,
    pub window: String,
    pub showing: bool,
    pub off: bool,
}

/// `AdminHomeDate`.
#[derive(Debug, Clone, Serialize)]
pub struct OwnerDate {
    pub id: String,
    pub title: String,
    pub starts: String,
    pub ends: String,
    pub words: Vec<String>,
    pub off: bool,
}

/// `AdminHomeRow`: a few of a row's books by title, and how many it offers.
#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub theme: String,
    pub title: String,
    pub why: String,
    pub accent: String,
    pub books: usize,
    pub sample: Vec<String>,
    pub lead: bool,
    pub pinned: bool,
}

/// `AdminHomeEdition`.
#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    pub day: String,
    pub source: String,
    pub rows: Vec<Row>,
}

/// `AdminHome`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Home {
    pub ai: bool,
    pub ai_available: bool,
    pub frozen: Option<String>,
    pub pinned: Option<String>,
    pub themes: Vec<Theme>,
    pub dates: Vec<OwnerDate>,
    pub today: Preview,
    pub tomorrow: Preview,
}

/// `AdminHomeChange`: one change to the controls. `pin` names a theme or date to pin, or `""` to unpin.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    #[serde(default)]
    pub ai: Option<bool>,
    #[serde(default)]
    pub frozen: Option<bool>,
    #[serde(default)]
    pub pin: Option<String>,
    #[serde(default)]
    pub turn_off: Option<String>,
    #[serde(default)]
    pub turn_on: Option<String>,
}

/// `AdminHomeDateInput`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DateInput {
    pub title: String,
    pub starts: String,
    pub ends: String,
    pub words: Vec<String>,
}

fn said(day: Date) -> String {
    day.short_month_day()
}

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

/// The owner's view (`HomeEditions.admin`), building and saving today's edition when it is missing.
pub fn view(db: &Connection, connection: &str, today: Date, now: i64) -> Result<Home> {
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
                title: t.title,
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
        themes,
        dates,
        today: preview(first, &titles),
        tomorrow: preview(next, &titles),
    })
}

fn known(db: &Connection, id: &str) -> Result<bool> {
    Ok(THEMES.iter().any(|t| t.id == id) || editions::dates(db)?.iter().any(|d| d.id == id))
}

/// Applies one change (`PUT /api/v2/admin/home`), or `invalid_home_change`.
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
    if let Some(ai) = change.ai {
        // Turning it on needs the household model, which is retired.
        if ai {
            return Err(refused);
        }
        s.ai = false;
    }
    // Freezing keeps today's edition; unfreezing lets Home change again from today.
    if let Some(frozen) = change.frozen {
        s.frozen = if frozen {
            Some(editions::for_day(db, connection, today, now)?.day)
        } else {
            None
        };
    }
    editions::save_settings(db, &s)?;
    if change.turn_off.is_some() || change.turn_on.is_some() || change.pin.is_some() || change.frozen == Some(false) {
        editions::forget(db, today, today, None)?;
    }
    Ok(())
}
