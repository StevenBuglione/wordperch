use std::sync::LazyLock;

use regex::Regex;

use super::super::ahead::{chapters, numeral};

const LARGEST: i32 = 999;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Title {
    pub(super) number: i32,
    pub(super) name: Option<String>,
    pub(super) called: bool,
}

static LABELLED: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let labels = r"chapter|cap[ií]tulo|chapitre|kapitel|capitolo|hoofdstuk|глава";
    let number = r"(?:([ivxlcdm]+|\p{Nd}{1,3})\b|(\p{L}+)(?:[-\s](\p{L}+))?)";
    Regex::new(&format!(r"(?i)\b(?:{labels})\s*{number}")).ok()
});
static LEADING: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"^(?:([IVXLCDM]+)\s*(?:[.:—–-]+(?:\s|$)|$)|(\p{Nd}{1,3})(?:[.:—–-]*\s|[.:—–-]*$))").ok()
});

static PART: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let labels =
        "part|book|volume|vol|act|section|teil|buch|band|deel|boek|partie|livre|tome|parte|libro|часть|том|книга";
    let german = "(?:erst|zweit|dritt|viert|fünft|sechst|siebt|acht|neunt|zehnt)e[rs]";
    Regex::new(&format!(r"(?i)^(?:(?:the\s+\p{{L}}+|{german})\s+)?(?:{labels})\b")).ok()
});

fn roman(text: &str) -> Option<i32> {
    let worth = |c: char| match c.to_ascii_uppercase() {
        'I' => Some(1),
        'V' => Some(5),
        'X' => Some(10),
        'L' => Some(50),
        'C' => Some(100),
        'D' => Some(500),
        'M' => Some(1_000),
        _ => None,
    };
    let every: Vec<i32> = text.chars().map(worth).collect::<Option<_>>()?;
    let after = every.iter().skip(1).copied().chain([0]);
    let total = every
        .iter()
        .zip(after)
        .map(|(own, next)| if *own < next { -own } else { *own });
    Some(total.sum())
}

fn spelled(first: &str, second: Option<&str>) -> Option<(i32, bool)> {
    let tens = numeral(first)?;
    let ones = second.and_then(numeral).filter(|ones| tens >= 20 && *ones < 10);
    Some((tens + ones.unwrap_or(0), ones.is_some()))
}

fn labelled(title: &str) -> Option<(i32, usize)> {
    let found = LABELLED.as_ref()?.captures(title)?;
    if let Some(own) = found.get(1) {
        return Some((roman(own.as_str()).or_else(|| numeral(own.as_str()))?, own.end()));
    }
    let (first, second) = (found.get(2)?, found.get(3));
    let (number, both) = spelled(first.as_str(), second.map(|second| second.as_str()))?;
    let end = second.filter(|_| both).map_or(first.end(), |second| second.end());
    Some((number, end))
}

fn leading(title: &str) -> Option<(i32, usize)> {
    let found = LEADING.as_ref()?.captures(title)?;
    let number = match found.get(1) {
        Some(own) => roman(own.as_str()),
        None => numeral(found.get(2)?.as_str()),
    };
    Some((number?, found.get(0)?.end()))
}

fn whole(title: &str) -> Option<(i32, usize)> {
    let mut words = title
        .trim_end_matches('.')
        .split(|c: char| c.is_whitespace() || c == '-');
    let (first, second) = (words.next()?, words.next());
    let (number, both) = spelled(first, second)?;
    (words.next().is_none() && (second.is_none() || both)).then_some((number, title.len()))
}

pub(super) fn printed(title: &str) -> Option<Title> {
    let title = title.trim();
    let elsewhere = || Some((*chapters(title).0.first()?, title.len()));
    let own = labelled(title).or_else(elsewhere);
    let called = own.is_some();
    let (number, end) = own.or_else(|| leading(title)).or_else(|| whole(title))?;
    let separator = |c: char| c.is_whitespace() || matches!(c, '.' | ':' | '—' | '–' | '-' | ',');
    let name = title.get(end..)?.trim_start_matches(separator).trim_end();
    (1..=LARGEST).contains(&number).then(|| Title {
        number,
        name: (!name.is_empty()).then(|| name.to_owned()),
        called,
    })
}

pub(super) fn part(title: &str) -> bool {
    PART.as_ref().is_some_and(|part| part.is_match(title.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_says_its_own_number() {
        for (title, number, name) in [
            ("Chapter I.", 1, None),
            ("“On the Stairs.” CHAPTERXXVII.", 27, None),
            ("CHAPTER XIX", 19, None),
            ("Chapter 12: The Tern", 12, Some("The Tern")),
            ("Chapter Twenty-One", 21, None),
            ("Chapter Two The Road", 2, Some("The Road")),
            ("Kapitel zwölf", 12, None),
            ("XIV. A Letter", 14, Some("A Letter")),
            ("7 The Oar", 7, Some("The Oar")),
            ("3. The Oar", 3, Some("The Oar")),
            ("9", 9, None),
            ("第十二章", 12, None),
            ("Seven", 7, None),
            ("Twenty-One", 21, None),
        ] {
            let found = printed(title).map(|title| (title.number, title.name));
            assert_eq!(found, Some((number, name.map(str::to_owned))), "{title}");
        }
        for title in [
            "The Tern",
            "I hope it rains",
            "1.1 Basics",
            "1984",
            "Preface",
            "Chapter and verse",
            "Mix",
            "One Autumn Night",
            "Part One",
        ] {
            assert_eq!(printed(title), None, "{title}");
        }
    }

    #[test]
    fn a_heading_over_chapters_is_a_part() {
        for title in [
            "Part One",
            "BOOK TWO: 1805",
            "Volume III",
            "Teil 2",
            "Erster Teil",
            "Zweites Buch",
            "The Second Book",
            "Vol. I",
        ] {
            assert!(part(title), "{title}");
        }
        for title in ["The Tern", "Parting", "Bookends", "The Book of Tides"] {
            assert!(!part(title), "{title}");
        }
    }
}
