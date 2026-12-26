use axum::http::request::Parts;
use wordperch_core::utf16;

use super::super::support::query as param;
use super::provider_id;

#[derive(Debug, Clone)]
pub(in crate::api) struct Ask {
    pub(super) query: String,
    pub(super) author: Option<String>,
    pub(super) series: Option<String>,
    pub(super) status: String,
    pub(super) sort: String,
    pub(super) shelf: Option<String>,
    pub(super) wpm: Option<i64>,
    pub(super) genre: Option<String>,
    pub(super) minutes: Minutes,
    pub(super) letters: bool,
    pub(super) at: Option<i64>,
}

#[derive(Debug, Clone, Copy, Default)]
pub(in crate::api) struct Minutes {
    pub(super) least: Option<i64>,
    pub(super) most: Option<i64>,
}

pub(super) fn int(text: &str) -> Option<i64> {
    wordperch_core::java::number::to_int_or_null(text).map(i64::from)
}

pub(super) fn shelf_ask(parts: &Parts) -> Option<Ask> {
    let uri = &parts.uri;
    let get = |name: &str| param(uri, name);
    let query = utf16::trim(&get("query").unwrap_or_default()).to_owned();
    let id = |name: &str| match get(name) {
        None => Ok(None),
        Some(v) if provider_id(&v) => Ok(Some(v)),
        Some(_) => Err(()),
    };
    let (Ok(author), Ok(series)) = (id("author"), id("series")) else {
        return None;
    };
    let status = get("status").unwrap_or_else(|| "all".into());
    let shelf = match get("shelf") {
        None => None,
        Some(id) => {
            let units: Vec<u16> = id.encode_utf16().collect();
            let fits = (8..=64).contains(&units.len())
                && units
                    .iter()
                    .all(|&u| utf16::unit_is_letter_or_digit(u) || u == u16::from(b'-') || u == u16::from(b'_'));
            if !fits {
                return None;
            }
            Some(id)
        }
    };
    let wpm = match get("wpm") {
        None => None,
        Some(w) => Some(int(&w).filter(|w| (60..=2400).contains(w))?),
    };
    let minutes = |name: &str| match get(name) {
        None => Some(None),
        Some(value) => int(&value)
            .filter(|minutes| (1..=MOST_MINUTES).contains(minutes))
            .map(Some),
    };
    let genre = match get("genre") {
        None => None,
        Some(name) => Some(Some(name).filter(|name| !utf16::is_blank(name) && utf16::utf16_len(name) <= 100)?),
    };
    let sorts: &[&str] = if shelf.is_some() {
        &["added", "title", "author", "shelf", "opened", "length"]
    } else {
        &["added", "title", "author", "opened", "length"]
    };
    let sort = get("sort").unwrap_or_else(|| if shelf.is_some() { "shelf" } else { "added" }.into());
    if utf16::utf16_len(&query) > 100
        || !["all", "reading", "unread", "finished", LISTENING].contains(&status.as_str())
        || !sorts.contains(&sort.as_str())
    {
        return None;
    }
    let letters = match get("letters").as_deref() {
        None | Some("false") => false,
        Some("true") => true,
        Some(_) => return None,
    };
    let at = match get("at") {
        None => None,
        Some(at) => Some(int(&at).filter(|at| *at >= 0)?),
    };
    if (letters || at.is_some()) && sort != "title" {
        return None;
    }
    Some(Ask {
        query,
        author,
        series,
        status,
        sort,
        shelf,
        wpm,
        genre,
        minutes: Minutes {
            least: minutes("minMinutes")?,
            most: minutes("maxMinutes")?,
        },
        letters,
        at,
    })
}

pub(super) const LISTENING: &str = "listening";
const MOST_MINUTES: i64 = 600_000;

impl Ask {
    pub(super) fn of_state(status: &str) -> Self {
        Self {
            query: String::new(),
            author: None,
            series: None,
            status: status.to_owned(),
            sort: "added".into(),
            shelf: None,
            wpm: None,
            genre: None,
            minutes: Minutes::default(),
            letters: false,
            at: None,
        }
    }

    pub(super) const fn by_letter(&self) -> bool {
        self.letters || self.at.is_some()
    }

    pub(super) fn needs_the_catalog(&self) -> bool {
        let Minutes { least, most } = self.minutes;
        self.at.is_some()
            || self.genre.is_some()
            || least.is_some()
            || most.is_some()
            || matches!(self.sort.as_str(), "opened" | "length")
    }

    pub(super) fn scope(&self, bound: &str, source: &str) -> String {
        let or_null = |v: &Option<String>| v.clone().unwrap_or_else(|| "null".into());
        let scope = format!(
            "{bound}{source}|{}|{}|{}|{}|{}",
            self.query,
            or_null(&self.author),
            or_null(&self.series),
            self.status,
            self.sort
        );
        let Minutes { least, most } = self.minutes;
        if self.genre.is_some() || least.is_some() || most.is_some() {
            return format!("{scope}|{:?}|{least:?}|{most:?}|{:?}", self.genre, self.wpm);
        }
        scope
    }
}
