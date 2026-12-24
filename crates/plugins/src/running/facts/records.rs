use wordperch_content::plain::{line, plain};
use wordperch_sources_api::records::{
    BookIdentifier, BookRecord, Contributor, Credit, CreditedText, Fact, FactValue, Identifier, KnownWork, Level,
    PersonRecord, PictureLink, Question, SeriesPlace,
};
use wordperch_sources_api::source::{About, Answer, MOST_CANDIDATES};

use super::{Records, wire};
use crate::manifest::identifier_kind;

const NAME: usize = 200;
const TITLE: usize = 500;
const VALUE: usize = 200;
const ADDRESS: usize = 2000;
const TEXT: usize = 20_000;
const FACT: usize = 1000;
const MOST: usize = 50;
const MOST_WORKS: usize = 200;

pub(super) fn some<R>(records: impl Iterator<Item = R>) -> Answer<Vec<R>> {
    let records: Vec<R> = records.take(MOST_CANDIDATES).collect();
    if records.is_empty() {
        Answer::Nothing
    } else {
        Answer::Found(records)
    }
}

pub(super) fn other<R>(answer: Answer<Records>) -> Answer<R> {
    match answer {
        Answer::Found(_) => Answer::Failed("The plugin answered another question.".to_owned()),
        Answer::Nothing => Answer::Nothing,
        Answer::Busy { wait_seconds } => Answer::Busy { wait_seconds },
        Answer::Failed(reason) => Answer::Failed(reason),
    }
}

fn asked(identifier: &Identifier) -> wire::Identifier {
    wire::Identifier {
        kind: identifier.kind.clone(),
        value: identifier.value.clone(),
    }
}

pub(super) fn question(question: &Question) -> wire::Question {
    match question {
        Question::ReadPerson(lookup) => wire::Question::ReadPerson(wire::PersonLookup {
            identifier: asked(&lookup.identifier),
            languages: lookup.languages.clone(),
            otherwise: lookup.otherwise.clone(),
        }),
        Question::ReadBook(identifier) => wire::Question::ReadBook(asked(identifier)),
        Question::FindPeople(query) => wire::Question::FindPeople(wire::PersonQuery {
            names: query.names.clone(),
            works: query
                .works
                .iter()
                .map(|work| wire::KnownWork {
                    title: work.title.clone(),
                    identifiers: work.identifiers.iter().map(asked).collect(),
                })
                .collect(),
        }),
        Question::FindBooks(query) => wire::Question::FindBooks(wire::BookQuery {
            title: query.title.clone(),
            authors: query.authors.clone(),
            language: query.language.clone(),
            published: query.published.clone(),
            series: query.series.clone(),
        }),
    }
}

fn short(text: Option<String>, most: usize) -> Option<String> {
    line(&text?, most)
}

fn lines(texts: Vec<String>, most: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for text in texts.into_iter().take(MOST).filter_map(|text| line(&text, most)) {
        if !out.contains(&text) {
            out.push(text);
        }
    }
    out
}

fn link(address: Option<String>) -> Option<String> {
    let address = address?.trim().to_owned();
    let mut parsed = reqwest::Url::parse(&address).ok()?;
    let open = parsed.scheme() == "https" || (parsed.scheme() == "http" && parsed.set_scheme("https").is_ok());
    let bare = parsed.username().is_empty() && parsed.password().is_none();
    (open && bare && parsed.has_host() && address.len() <= ADDRESS).then(|| parsed.into())
}

fn value(text: &str) -> Option<String> {
    let text = text.trim();
    let fine = !text.is_empty() && text.chars().count() <= VALUE && !text.chars().any(char::is_control);
    fine.then(|| text.to_owned())
}

fn identifier(one: &wire::Identifier) -> Option<Identifier> {
    identifier_kind(&one.kind).then_some(())?;
    Some(Identifier {
        kind: one.kind.clone(),
        value: value(&one.value)?,
    })
}

fn identifiers(all: &[wire::Identifier]) -> Vec<Identifier> {
    all.iter().take(MOST).filter_map(identifier).collect()
}

fn credit(credit: wire::Credit) -> Credit {
    Credit {
        link: link(credit.link),
        licence: short(credit.licence, NAME),
        licence_link: link(credit.licence_link),
        creator: short(credit.creator, NAME),
    }
}

fn language(code: Option<String>) -> Option<String> {
    let code = code?.trim().to_owned();
    let fine = (2..=35).contains(&code.len())
        && code
            .split('-')
            .all(|part| (1..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric()));
    fine.then_some(code)
}

fn text(credited: wire::CreditedText) -> Option<CreditedText> {
    Some(CreditedText {
        text: plain(&credited.text, TEXT)?,
        language: language(credited.language),
        credit: credit(credited.credit),
    })
}

fn biographies(found: Vec<wire::CreditedText>) -> Vec<CreditedText> {
    let mut kept: Vec<CreditedText> = Vec::new();
    for one in found.into_iter().take(MOST).filter_map(text) {
        if kept.iter().all(|known| known.language != one.language) {
            kept.push(one);
        }
    }
    kept
}

fn picture(picture: wire::Picture) -> Option<PictureLink> {
    Some(PictureLink {
        address: link(Some(picture.address))?,
        width: picture.width,
        height: picture.height,
        credit: credit(picture.credit),
    })
}

fn date(date: Option<String>) -> Option<String> {
    let date = date?.trim().to_owned();
    let (year, rest) = match date.strip_prefix('-') {
        Some(before) => before.split_once('-').unwrap_or((before, "")),
        None => date.split_once('-').unwrap_or((&date, "")),
    };
    let numbers = |text: &str, most: u32| text.len() == 2 && text.parse().is_ok_and(|n: u32| (1..=most).contains(&n));
    let parts = match rest.split_once('-') {
        Some((month, day)) => numbers(month, 12) && numbers(day, 31),
        None => rest.is_empty() || numbers(rest, 12),
    };
    let whole = (1..=4).contains(&year.len()) && year.bytes().all(|b| b.is_ascii_digit());
    (whole && parts && !date.ends_with('-')).then_some(date)
}

fn fact(found: wire::Fact) -> Option<Fact> {
    let values: Vec<FactValue> = found
        .values
        .into_iter()
        .take(MOST)
        .filter_map(|value| match value {
            wire::FactValue::Text(text) => plain(&text, FACT).map(FactValue::Text),
            wire::FactValue::Number(number) => number.is_finite().then_some(FactValue::Number(number)),
            wire::FactValue::Date(day) => date(Some(day)).map(FactValue::Date),
            wire::FactValue::Link(address) => link(Some(address)).map(FactValue::Link),
        })
        .collect();
    let label = line(&found.label, 60)?;
    (!values.is_empty()).then_some(Fact { label, values })
}

fn facts(found: Vec<wire::Fact>) -> Vec<Fact> {
    found.into_iter().take(MOST).filter_map(fact).collect()
}

fn listed<T: Default>(about: &About, field: &str, value: impl FnOnce() -> T) -> T {
    if about.supplies(field) { value() } else { T::default() }
}

pub(super) fn person(found: wire::Person, about: &About) -> Option<PersonRecord> {
    let names = lines(found.names, NAME);
    if names.is_empty() {
        return None;
    }
    Some(PersonRecord {
        id: value(&found.id)?,
        names,
        sort_name: listed(about, "sortName", || short(found.sort_name, NAME)),
        link: link(found.link),
        identifiers: listed(about, "identifiers", || identifiers(&found.identifiers)),
        works: found.works.iter().take(MOST_WORKS).filter_map(work).collect(),
        born: listed(about, "years", || date(found.born)),
        died: listed(about, "years", || date(found.died)),
        biographies: listed(about, "biography", || biographies(found.biographies)),
        portrait: listed(about, "portrait", || found.portrait.and_then(picture)),
        facts: listed(about, "facts", || facts(found.facts)),
    })
}

fn work(known: &wire::KnownWork) -> Option<KnownWork> {
    Some(KnownWork {
        title: line(&known.title, TITLE)?,
        identifiers: identifiers(&known.identifiers),
    })
}

fn book_identifier(one: wire::BookIdentifier) -> Option<BookIdentifier> {
    identifier_kind(&one.kind).then_some(())?;
    Some(BookIdentifier {
        value: value(&one.value)?,
        kind: one.kind,
        level: match one.level {
            wire::Level::Work => Level::Work,
            wire::Level::Edition => Level::Edition,
        },
    })
}

fn contributor(found: wire::Contributor) -> Option<Contributor> {
    Some(Contributor {
        name: line(&found.name, NAME)?,
        role: short(found.role, 60),
        identifiers: identifiers(&found.identifiers),
    })
}

fn place(found: wire::SeriesPlace) -> Option<SeriesPlace> {
    Some(SeriesPlace {
        name: line(&found.name, NAME)?,
        number: short(found.number, 20),
        identifiers: identifiers(&found.identifiers),
    })
}

fn some_of<T, U>(found: Vec<T>, each: impl Fn(T) -> Option<U>) -> Vec<U> {
    found.into_iter().take(MOST).filter_map(each).collect()
}

pub(super) fn book(found: wire::Book, about: &About) -> Option<BookRecord> {
    let title = short(found.title, TITLE);
    let known = some_of(found.identifiers, book_identifier);
    if title.is_none() && known.is_empty() {
        return None;
    }
    Some(BookRecord {
        id: value(&found.id)?,
        title: listed(about, "title", || title),
        subtitle: listed(about, "subtitle", || short(found.subtitle, TITLE)),
        link: link(found.link),
        credit: credit(found.credit),
        identifiers: listed(about, "identifiers", || known),
        authors: listed(about, "authors", || some_of(found.authors, contributor)),
        series: listed(about, "series", || some_of(found.series, place)),
        description: listed(about, "description", || found.description.and_then(text)),
        published: listed(about, "published", || date(found.published)),
        first_published: listed(about, "firstPublished", || found.first_published),
        language: listed(about, "language", || language(found.language)),
        publisher: listed(about, "publisher", || short(found.publisher, NAME)),
        pages: listed(about, "pages", || {
            found.pages.filter(|pages| (1..=100_000).contains(pages))
        }),
        subjects: listed(about, "subjects", || lines(found.subjects, NAME)),
        covers: listed(about, "covers", || some_of(found.covers, picture)),
        facts: listed(about, "facts", || facts(found.facts)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_as_precise_as_they_are_known() {
        for fine in ["1775", "1775-12", "1775-12-16", "-428", "0065-04-30"] {
            assert_eq!(date(Some(fine.to_owned())).as_deref(), Some(fine));
        }
        for wrong in [
            "",
            "about 1775",
            "1775-",
            "1775-13",
            "1775-12-32",
            "17755",
            "16.12.1775",
            "1775-1-1",
        ] {
            assert_eq!(date(Some(wrong.to_owned())), None, "{wrong}");
        }
    }

    #[test]
    fn a_link_is_an_ordinary_address() {
        assert!(link(Some("https://example.org/a".to_owned())).is_some());
        for wrong in [
            "javascript:alert(1)",
            "https://me:word@example.org/",
            "/a",
            "data:text/html,x",
        ] {
            assert_eq!(link(Some(wrong.to_owned())), None, "{wrong}");
        }
    }
}
