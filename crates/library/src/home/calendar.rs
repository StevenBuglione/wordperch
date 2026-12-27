use super::date::Date;
pub use wordperch_library_api::home::calendar::{DateDraft, OwnerDate};

pub const HOLIDAYS: [&str; 5] = ["halloween", "thanksgiving", "holiday", "new-year", "valentines"];

const GENERAL: [&str; 6] = ["book", "books", "club", "reading", "week", "month"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub from: Date,
    pub peak: Option<Date>,
    pub to: Date,
}

impl Window {
    pub fn covers(&self, day: Date) -> bool {
        day >= self.from && day <= self.to
    }

    pub fn leads(&self, day: Date) -> bool {
        self.peak.is_some_and(|peak| self.covers(day) && day >= peak)
    }
}

#[derive(Debug)]
pub struct Theme {
    pub id: &'static str,
    pub tag: &'static str,
    pub title: &'static str,
    pub words: &'static [&'static str],
    pub accent: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Active {
    pub id: String,
    pub tag: Option<&'static str>,
    pub title: String,
    pub why: String,
    pub words: Vec<String>,
    pub any: bool,
    pub accent: &'static str,
    pub lead: bool,
    pub window: Window,
}

pub const THEMES: [Theme; 10] = [
    theme(
        "halloween",
        "spooky",
        "For October nights",
        "ember",
        &[
            "halloween",
            "horror",
            "ghost",
            "gothic",
            "spooky",
            "supernatural",
            "paranormal",
            "haunted",
            "haunting",
            "witch",
            "vampire",
        ],
    ),
    theme(
        "thanksgiving",
        "cozy",
        "Cozy reads for Thanksgiving",
        "amber",
        &["thanksgiving", "cozy", "cosy", "family", "cooking", "cookbook", "food"],
    ),
    theme(
        "holiday",
        "holiday",
        "Holiday reads",
        "pine",
        &["christmas", "holiday", "hanukkah", "festive", "advent", "yuletide"],
    ),
    theme(
        "new-year",
        "fresh-start",
        "A fresh start",
        "frost",
        &[
            "new year",
            "fresh start",
            "habits",
            "self help",
            "productivity",
            "motivation",
        ],
    ),
    theme(
        "valentines",
        "romance",
        "Love stories",
        "rose",
        &["romance", "romantic", "love story", "love stories"],
    ),
    theme(
        "school",
        "school",
        "Back to school",
        "ink",
        &["school", "boarding school", "academia", "campus", "coming of age"],
    ),
    theme(
        "winter",
        "winter",
        "For winter evenings",
        "frost",
        &["winter", "snow", "arctic", "polar", "ice"],
    ),
    theme(
        "spring",
        "spring",
        "Spring reads",
        "bloom",
        &["spring", "garden", "gardening", "nature", "botany"],
    ),
    theme(
        "summer",
        "summer",
        "Summer reads",
        "tide",
        &["summer", "beach", "seaside", "vacation", "travel"],
    ),
    theme(
        "autumn",
        "autumn",
        "Autumn reads",
        "ember",
        &["autumn", "autumnal", "harvest"],
    ),
];

const fn theme(
    id: &'static str,
    tag: &'static str,
    title: &'static str,
    accent: &'static str,
    words: &'static [&'static str],
) -> Theme {
    Theme {
        id,
        tag,
        title,
        words,
        accent,
    }
}

fn thanksgiving(year: i64) -> Date {
    let first = Date::of(year, 11, 1);
    first.after((4 - first.day_of_week()).rem_euclid(7) + 21)
}

impl Theme {
    pub fn window(&self, y: i64) -> Window {
        let md = Date::of;
        let (from, peak, to) = match self.id {
            "halloween" => (md(y, 10, 1), Some(md(y, 10, 24)), md(y, 10, 31)),
            "thanksgiving" => (md(y, 11, 1), Some(thanksgiving(y).after(-6)), thanksgiving(y)),
            "holiday" => (thanksgiving(y).after(1), Some(md(y, 12, 15)), md(y, 12, 26)),
            "new-year" => (md(y - 1, 12, 27), Some(md(y - 1, 12, 31)), md(y, 1, 10)),
            "valentines" => (md(y, 2, 1), Some(md(y, 2, 8)), md(y, 2, 14)),
            "school" => (md(y, 8, 15), None, md(y, 9, 15)),
            "winter" => (md(y, 12, 1), None, md(y + 1, 3, 1).after(-1)),
            "spring" => (md(y, 3, 1), None, md(y, 5, 31)),
            "summer" => (md(y, 6, 1), None, md(y, 8, 31)),
            _ => (md(y, 9, 1), None, md(y, 11, 30)),
        };
        Window { from, peak, to }
    }

    pub fn why(&self, window: &Window, day: Date) -> String {
        match self.id {
            "holiday" if day > Date::of(window.to.year(), 12, 25) => "It's still the holidays".into(),
            "new-year" if day > Date::of(window.to.year(), 1, 1) => "It's a new year".into(),
            "halloween" => "Halloween is on October 31".into(),
            "thanksgiving" => format!("Thanksgiving is on {}", window.to.month_day()),
            "holiday" => "Christmas is on December 25".into(),
            "new-year" => "A new year begins on January 1".into(),
            "valentines" => "Valentine's Day is February 14".into(),
            "school" => "It's back-to-school season".into(),
            "winter" => "It's winter".into(),
            "spring" => "It's spring".into(),
            "summer" => "It's summer".into(),
            _ => "It's autumn".into(),
        }
    }

    fn words(&self) -> Vec<String> {
        self.words.iter().map(|w| (*w).to_owned()).collect()
    }
}

pub fn window(theme: &Theme, day: Date) -> Option<Window> {
    let y = day.year();
    [y, y - 1, y + 1]
        .into_iter()
        .map(|y| theme.window(y))
        .find(|w| w.covers(day))
}

pub fn upcoming(theme: &Theme, day: Date) -> Window {
    let y = day.year();
    [y - 1, y, y + 1]
        .into_iter()
        .map(|y| theme.window(y))
        .find(|w| w.to >= day)
        .unwrap_or_else(|| theme.window(y + 1))
}

fn wanted(date: &OwnerDate) -> Vec<String> {
    if !date.words.is_empty() {
        return date.words.clone();
    }
    date.title
        .split(|c: char| !c.is_alphabetic())
        .map(str::to_lowercase)
        .filter(|w| w.len() > 3 && w.is_ascii() && !GENERAL.contains(&w.as_str()))
        .collect()
}

fn occurrence(date: &OwnerDate, day: Date) -> Option<Window> {
    let window = |from: Date| Window {
        from,
        peak: Some(from),
        to: from.after(date.ends.0 - date.starts.0),
    };
    let first = window(date.starts);
    if !date.yearly || first.covers(day) {
        return first.covers(day).then_some(first);
    }
    [day.year(), day.year() - 1]
        .into_iter()
        .filter(|year| *year > date.starts.year())
        .map(|year| window(date.starts.in_year(year)))
        .find(|w| w.covers(day))
}

pub fn active(day: Date, owner: &[OwnerDate], off: &[String]) -> Vec<Active> {
    let mut out: Vec<Active> = owner
        .iter()
        .filter(|d| !off.contains(&d.id))
        .filter_map(|d| occurrence(d, day).map(|w| (d, w)))
        .map(|(d, w)| Active {
            id: d.id.clone(),
            tag: None,
            title: d.title.clone(),
            why: if w.from == w.to {
                format!("On {}", w.from.month_day())
            } else {
                format!("Until {}", w.to.month_day())
            },
            words: wanted(d),
            any: d.words.is_empty(),
            accent: "ink",
            lead: true,
            window: w,
        })
        .collect();
    let mut calendar: Vec<Active> = THEMES
        .iter()
        .filter(|t| !off.iter().any(|o| o == t.id))
        .filter_map(|t| {
            window(t, day).map(|w| Active {
                id: t.id.into(),
                tag: Some(t.tag),
                title: t.title.into(),
                why: t.why(&w, day),
                words: t.words(),
                any: false,
                accent: t.accent,
                lead: w.leads(day),
                window: w,
            })
        })
        .collect();
    calendar.sort_by_key(|a| a.window.peak.is_none());
    out.extend(calendar);
    out
}

pub fn pinned(id: &str, day: Date, owner: &[OwnerDate]) -> Option<Active> {
    const PINNED: &str = "Pinned by your server's owner";
    if let Some(d) = owner.iter().find(|d| d.id == id) {
        return Some(Active {
            id: d.id.clone(),
            tag: None,
            title: d.title.clone(),
            why: PINNED.into(),
            words: wanted(d),
            any: d.words.is_empty(),
            accent: "ink",
            lead: false,
            window: Window {
                from: d.starts,
                peak: None,
                to: d.ends,
            },
        });
    }
    let t = THEMES.iter().find(|t| t.id == id)?;
    let w = window(t, day).unwrap_or_else(|| upcoming(t, day));
    Some(Active {
        id: t.id.into(),
        tag: Some(t.tag),
        title: t.title.into(),
        why: if w.covers(day) { t.why(&w, day) } else { PINNED.into() },
        words: t.words(),
        any: false,
        accent: t.accent,
        lead: false,
        window: w,
    })
}

fn normal(text: &str) -> String {
    let lower = text.to_lowercase();
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    for c in lower.chars() {
        if c.is_ascii_lowercase() {
            word.push(c);
        } else if !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    let words: Vec<&str> = words
        .iter()
        .map(|w| {
            if w.len() > 3 {
                w.strip_suffix('s').unwrap_or(w)
            } else {
                w.as_str()
            }
        })
        .collect();
    format!(" {} ", words.join(" "))
}

pub fn matches(words: &[String], tag: Option<&str>, labels: &[String], model_tags: &[String]) -> bool {
    if tag.is_some_and(|t| model_tags.iter().any(|m| m == t)) {
        return true;
    }
    let words: Vec<String> = words.iter().map(|w| normal(w)).collect();
    labels.iter().any(|label| {
        let l = normal(label);
        words.iter().any(|w| l.contains(w.as_str()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> Date {
        Date::parse(text).unwrap_or_else(|| Date::of(1970, 1, 1))
    }

    #[test]
    fn holidays_ramp_up_and_seasons_cross_the_year() {
        assert_eq!(thanksgiving(2026).to_string(), "2026-11-26");
        assert_eq!(thanksgiving(2025).to_string(), "2025-11-27");
        let shown = active(day("2026-12-18"), &[], &[]);
        let ids: Vec<&str> = shown.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["holiday", "winter"]);
        assert!(shown[0].lead && !shown[1].lead);
        assert_eq!(shown[1].window.to.to_string(), "2027-02-28");
        let new_year = active(day("2027-01-03"), &[], &["winter".to_owned()]);
        assert_eq!(new_year[0].id, "new-year");
        assert_eq!(upcoming(&THEMES[0], day("2026-12-18")).from.to_string(), "2027-10-01");
    }

    #[test]
    fn a_line_never_speaks_of_a_past_day_as_ahead() {
        let line = |on: &str, id: &str| {
            let shown = active(day(on), &[], &[]);
            shown.into_iter().find(|a| a.id == id).map(|a| a.why)
        };
        for (on, id, why) in [
            ("2026-12-24", "holiday", Some("Christmas is on December 25")),
            ("2026-12-25", "holiday", Some("Christmas is on December 25")),
            ("2026-12-26", "holiday", Some("It's still the holidays")),
            ("2026-12-27", "holiday", None),
            ("2026-12-31", "new-year", Some("A new year begins on January 1")),
            ("2027-01-01", "new-year", Some("A new year begins on January 1")),
            ("2027-01-02", "new-year", Some("It's a new year")),
            ("2027-01-10", "new-year", Some("It's a new year")),
            ("2027-01-11", "new-year", None),
            ("2026-10-31", "halloween", Some("Halloween is on October 31")),
            ("2026-11-01", "halloween", None),
            ("2026-11-27", "thanksgiving", None),
            ("2027-02-15", "valentines", None),
        ] {
            assert_eq!(line(on, id).as_deref(), why, "{id} on {on}");
        }
        let pin = pinned("holiday", day("2026-12-26"), &[]).map(|a| a.why);
        assert_eq!(pin.as_deref(), Some("It's still the holidays"));
    }

    #[test]
    fn a_yearly_date_comes_back_and_a_single_one_does_not() {
        let date = |starts: &str, ends: &str, yearly| OwnerDate {
            id: "date-0000abcd".into(),
            title: "Ada's birthday".into(),
            starts: day(starts),
            ends: day(ends),
            words: Vec::new(),
            yearly,
        };
        let why = |d: &OwnerDate, on: &str| {
            let shown = active(day(on), std::slice::from_ref(d), &[]);
            shown.into_iter().find(|a| a.tag.is_none()).map(|a| a.why)
        };
        let birthday = date("1990-05-04", "1990-05-04", true);
        assert_eq!(why(&birthday, "2026-05-04").as_deref(), Some("On May 4"));
        assert_eq!(why(&birthday, "2026-05-05"), None);
        assert_eq!(why(&birthday, "1989-05-04"), None, "not before the first one");
        assert_eq!(why(&date("2025-05-04", "2025-05-04", false), "2026-05-04"), None);
        let leap = date("2024-02-29", "2024-02-29", true);
        assert_eq!(why(&leap, "2027-02-28").as_deref(), Some("On February 28"));
        assert_eq!(why(&leap, "2028-02-28"), None);
        let over_new_year = date("2024-12-30", "2025-01-02", true);
        assert_eq!(why(&over_new_year, "2027-01-02").as_deref(), Some("Until January 2"));
        assert_eq!(why(&over_new_year, "2027-01-03"), None);
        assert_eq!(wanted(&birthday), ["birthday"]);
    }

    #[test]
    fn matches_whole_words() {
        let winter = THEMES[6].words();
        assert!(matches(&winter, None, &["Snow Stories".into()], &[]));
        assert!(!matches(&winter, None, &["Fallout".into(), "Icebergs".into()], &[]));
        assert!(matches(&winter, Some("winter"), &[], &["winter".into()]));
        assert_eq!(normal("Love-Stories, 2023!"), " love storie ");
        assert!(matches(&["123".into()], None, &["2023".into()], &[]));
    }
}
