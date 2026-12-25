use wordperch_content::naming::{isbn13, title_key};
use wordperch_sources_api::records::{Identifier, KnownWork, PersonRecord};

pub(crate) const ISBN: &str = "isbn";
const YEARS_APART: i64 = 5;
pub(crate) const SAY_LITTLE: [&str; 14] = [
    "autobiography",
    "collected poems",
    "collected stories",
    "collected works",
    "complete poems",
    "complete works",
    "essays",
    "letters",
    "memoirs",
    "novels",
    "plays",
    "poems",
    "selected poems",
    "short stories",
];

fn words(name: &str) -> Vec<String> {
    let ordered = match name.split_once(',') {
        Some((family, given)) if !given.contains(',') => format!("{given} {family}"),
        _ => name.to_owned(),
    };
    let mut words: Vec<String> = Vec::new();
    let mut initials = false;
    for word in title_key(&format!("name {ordered}")).split_whitespace().skip(1) {
        let initial = word.chars().count() == 1;
        match words.last_mut() {
            Some(last) if initial && initials => last.push_str(word),
            _ => words.push(word.to_owned()),
        }
        initials = initial;
    }
    words
}

fn stands_for(short: &str, long: &str) -> bool {
    short == long || (short.chars().count() == 1 && long.starts_with(short))
}

fn fewer_of(few: &[String], many: &[String]) -> bool {
    let mut left = many.iter();
    few.iter()
        .all(|one| left.any(|other| stands_for(one, other) || stands_for(other, one)))
}

fn given_agree(one: &[String], other: &[String]) -> bool {
    if one.concat() == other.concat() {
        return true;
    }
    match (one.split_first(), other.split_first()) {
        (Some((one, rest)), Some((other, others))) => {
            let first = stands_for(one, other) || stands_for(other, one);
            first && (fewer_of(rest, others) || fewer_of(others, rest))
        }
        _ => false,
    }
}

pub(crate) fn same_name(one: &str, other: &str) -> bool {
    let (one, other) = (words(one), words(other));
    match (one.split_last(), other.split_last()) {
        (Some((family, given)), Some((others, names))) => {
            one == other || one.concat() == other.concat() || (family == others && given_agree(given, names))
        }
        _ => false,
    }
}

pub(crate) fn goes_by(record: &PersonRecord, name: &str) -> bool {
    record
        .names
        .iter()
        .chain(&record.sort_name)
        .any(|known| same_name(known, name))
}

fn isbns(work: &KnownWork) -> impl Iterator<Item = String> + '_ {
    let isbns = work.identifiers.iter().filter(|one| one.kind == ISBN);
    isbns.filter_map(|one| isbn13(Some(&one.value)))
}

fn title(work: &KnownWork) -> String {
    let whole = title_key(&work.title);
    let short = work.title.split([':', ';']).next().map_or_default(title_key);
    if short.is_empty() { whole } else { short }
}

pub(crate) fn shares_isbn(record: &PersonRecord, works: &[KnownWork]) -> bool {
    let ours: Vec<String> = works.iter().flat_map(isbns).collect();
    record.works.iter().flat_map(isbns).any(|isbn| ours.contains(&isbn))
}

pub(crate) fn shares_work(record: &PersonRecord, works: &[KnownWork]) -> bool {
    let ours: Vec<String> = works.iter().map(title).collect();
    shares_isbn(record, works)
        || record
            .works
            .iter()
            .map(title)
            .any(|title| !title.is_empty() && !SAY_LITTLE.contains(&title.as_str()) && ours.contains(&title))
}

fn identifiers_disagree(one: &[Identifier], other: &[Identifier]) -> bool {
    one.iter().any(|known| {
        let same_kind = || other.iter().filter(|o| o.kind == known.kind);
        let every = one.iter().filter(|o| o.kind == known.kind);
        same_kind().next().is_some()
            && !every
                .clone()
                .any(|mine| same_kind().any(|theirs| theirs.value == mine.value))
    })
}

pub(crate) fn contradict(one: &PersonRecord, other: &PersonRecord) -> bool {
    let apart = |a: Option<i64>, b: Option<i64>| a.zip(b).is_some_and(|(a, b)| (a - b).abs() > YEARS_APART);
    let ((born, died), (others_born, others_died)) = (one.years(), other.years());
    identifiers_disagree(&one.identifiers, &other.identifiers) || apart(born, others_born) || apart(died, others_died)
}

pub(crate) enum Chosen {
    One(Box<PersonRecord>),
    Several,
    Nobody,
}

pub(crate) fn choose(name: &str, works: &[KnownWork], candidates: Vec<PersonRecord>) -> Chosen {
    let sharing: Vec<PersonRecord> = candidates.into_iter().filter(|one| shares_work(one, works)).collect();
    let (mut named, others): (Vec<PersonRecord>, Vec<PersonRecord>) =
        sharing.into_iter().partition(|one| goes_by(one, name));
    match (named.pop(), named.is_empty()) {
        (Some(only), true) => return Chosen::One(Box::new(only)),
        (Some(_), false) => return Chosen::Several,
        (None, _) => {}
    }
    let mut by_isbn = others.into_iter().filter(|one| shares_isbn(one, works));
    match (by_isbn.next(), by_isbn.next()) {
        (Some(only), None) => Chosen::One(Box::new(only)),
        _ => Chosen::Nobody,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(title: &str, isbn: Option<&str>) -> KnownWork {
        let isbn = isbn.map(|value| Identifier {
            kind: ISBN.to_owned(),
            value: value.to_owned(),
        });
        KnownWork {
            title: title.to_owned(),
            identifiers: isbn.into_iter().collect(),
        }
    }

    fn person(id: &str, name: &str, works: Vec<KnownWork>) -> PersonRecord {
        PersonRecord {
            id: id.to_owned(),
            names: vec![name.to_owned()],
            works,
            ..PersonRecord::default()
        }
    }

    fn chosen(name: &str, works: &[KnownWork], candidates: &[PersonRecord]) -> Option<String> {
        match choose(name, works, candidates.to_vec()) {
            Chosen::One(one) => Some(one.id),
            Chosen::Several => Some("several".to_owned()),
            Chosen::Nobody => None,
        }
    }

    #[test]
    fn a_name_is_known_in_every_way_it_is_written() {
        for (one, other) in [
            ("J.R.R. Tolkien", "J. R. R. Tolkien"),
            ("JRR Tolkien", "Tolkien, J. R. R."),
            ("Ursula K. Le Guin", "Ursula Le Guin"),
            ("Ursula K. Le Guin", "Le Guin, Ursula Kroeber"),
            ("Gabriel García Márquez", "Gabriel Garcia Marquez"),
            ("J. Austen", "Jane Austen"),
            ("A. Reed", "Ann Reed"),
            ("Homer", "homer"),
            ("Liu Cixin", "LiuCixin"),
        ] {
            assert!(same_name(one, other) && same_name(other, one), "{one} and {other}");
        }
        for (one, other) in [
            ("John Smith", "Joan Smith"),
            ("John A. Smith", "John B. Smith"),
            ("Jane Austen", "Jane Austin"),
            ("Smith", "John Smith"),
            ("", ""),
        ] {
            assert!(!same_name(one, other), "{one} and {other}");
        }
    }

    #[test]
    fn a_namesake_without_a_book_in_common_is_somebody_else() {
        let ours = [work("A Book of Rivers", None)];
        let roads = person("1", "John Smith", vec![work("A Book of Roads", None)]);
        let rivers = person("2", "John Smith", vec![work("Book of Rivers: a journey", None)]);
        assert_eq!(chosen("John Smith", &ours, std::slice::from_ref(&roads)), None);
        assert_eq!(chosen("John Smith", &ours, &[roads, rivers]).as_deref(), Some("2"));
    }

    #[test]
    fn a_title_that_many_books_have_proves_nothing_but_an_isbn_does() {
        let poems = [person(
            "1",
            "John Smith",
            vec![work("Selected Poems", Some("9780306406157"))],
        )];
        assert_eq!(chosen("John Smith", &[work("Selected Poems", None)], &poems), None);
        let ours = [work("Selected Poems", Some("0-306-40615-2"))];
        assert_eq!(chosen("John Smith", &ours, &poems).as_deref(), Some("1"));
    }

    #[test]
    fn two_people_who_could_both_be_meant_leave_nobody() {
        let ours = [work("Rivers", None), work("Roads", None)];
        let both = [
            person("1", "John Smith", vec![work("Rivers", None)]),
            person("2", "John Smith", vec![work("Roads", None)]),
        ];
        assert_eq!(chosen("John Smith", &ours, &both).as_deref(), Some("several"));
    }

    #[test]
    fn another_name_is_followed_only_from_an_isbn_with_one_writer() {
        let ours = [work("The Quiet Harbour", Some("9780306406157"))];
        let real = person("1", "Ann Reed", ours.to_vec());
        assert_eq!(
            chosen("A. Penname", &ours, std::slice::from_ref(&real)).as_deref(),
            Some("1")
        );
        let second = person("2", "Second Writer", ours.to_vec());
        assert_eq!(chosen("A. Penname", &ours, &[real, second]), None);
        let by_title = person("1", "Ann Reed", vec![work("The Quiet Harbour", None)]);
        assert_eq!(chosen("A. Penname", &ours, &[by_title]), None);
    }

    #[test]
    fn records_with_other_numbers_or_another_lifetime_are_other_people() {
        let with = |kind: &str, value: &str, born: Option<&str>| PersonRecord {
            identifiers: vec![Identifier {
                kind: kind.to_owned(),
                value: value.to_owned(),
            }],
            born: born.map(str::to_owned),
            ..PersonRecord::default()
        };
        let known = with("wikidata", "Q1", Some("1775-12-16"));
        assert!(!contradict(&known, &with("wikidata", "Q1", Some("1776"))));
        assert!(!contradict(&known, &with("viaf", "2", None)));
        assert!(contradict(&known, &with("wikidata", "Q2", None)));
        assert!(contradict(&known, &with("viaf", "2", Some("1935"))));
        assert_eq!(with("a", "b", Some("-0043")).years().0, Some(-43));
    }
}
