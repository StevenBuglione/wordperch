use super::{Checked, Finding};
use crate::Plugin;
use crate::facts::{Book, Facts, Identifier, MOST_CANDIDATES, Person, Question, Reply, Step};
use crate::manifest::{FACTS, FactsAbout, identifier_kind};
use crate::test_host::TestHost;

const WAIT: u32 = 7;

fn wrong<T>(problem: &str, fix: &str) -> Result<T, Finding> {
    Err(Finding::new(FACTS, problem, fix))
}

const fn about_people(question: &Question) -> bool {
    matches!(question, Question::ReadPerson(_) | Question::FindPeople(_))
}

fn declared<P: Plugin + Default>(host: &TestHost<P>, question: &Question) -> Result<FactsAbout, Finding> {
    let facts = host.manifest().facts.unwrap_or_default();
    let (about, name) = if about_people(question) {
        (facts.people, "people")
    } else {
        (facts.books, "books")
    };
    about.map_or_else(
        || {
            wrong(
                &format!("the contract tests ask about {name}, which plugin.json doesn't list"),
                "List it under facts, or give the tests a question about what the plugin does answer.",
            )
        },
        Ok,
    )
}

pub fn the_manifest_declares_it<P: Plugin + Default>(
    host: fn() -> TestHost<P>,
    questions: &[fn() -> Question],
) -> Checked {
    questions
        .iter()
        .try_for_each(|question| listed_in_the_manifest(host, *question))
}

fn listed_in_the_manifest<P: Plugin + Default>(host: fn() -> TestHost<P>, question: fn() -> Question) -> Checked {
    let host = host();
    let manifest = host.manifest();
    if manifest.facts.is_none() || !manifest.provides.iter().any(|one| one.contract == FACTS) {
        return wrong(
            "plugin.json doesn't say what the plugin can look up, so WordPerch never asks it",
            r#"Add "provides": [{ "contract": "facts", "version": 1 }] and a facts section to plugin.json."#,
        );
    }
    let question = question();
    let about = declared(&host, &question)?;
    let asked = match &question {
        Question::ReadPerson(asked) => about.reads.contains(&asked.identifier.kind),
        Question::ReadBook(identifier) => about.reads.contains(&identifier.kind),
        Question::FindPeople(_) | Question::FindBooks(_) => about.finds,
    };
    if asked {
        return Ok(());
    }
    wrong(
        "plugin.json doesn't list the kind of question the contract tests ask, so WordPerch never asks it",
        "Add the identifier's kind to reads, or set finds to true.",
    )
}

fn marked(id: &str, identifiers: &[Identifier]) -> Checked {
    if id.trim().is_empty() {
        return wrong(
            "a record has an empty id",
            "Give every record the id the source itself uses, so that WordPerch can read it again.",
        );
    }
    if let Some(wrong_kind) = identifiers.iter().find(|one| !identifier_kind(&one.kind)) {
        return wrong(
            &format!("an identifier has the kind '{}'", wrong_kind.kind),
            "A kind is lower-case words joined by dashes, such as wikidata or openlibrary-author.",
        );
    }
    Ok(())
}

fn person(found: &Person, about: &FactsAbout) -> Checked {
    marked(&found.id, &found.identifiers)?;
    if found.names.iter().all(|name| name.trim().is_empty()) {
        return wrong(
            "a person has no name",
            "Give every name the source has, because WordPerch checks it against the book's author.",
        );
    }
    let supplied = [
        ("biography", !found.biographies.is_empty()),
        ("portrait", found.portrait.is_some()),
        ("years", found.born.is_some() || found.died.is_some()),
        ("sortName", found.sort_name.is_some()),
        ("identifiers", !found.identifiers.is_empty()),
        ("facts", !found.facts.is_empty()),
    ];
    listed(&supplied, about)
}

fn book(found: &Book, about: &FactsAbout) -> Checked {
    let identifiers: Vec<Identifier> = found
        .identifiers
        .iter()
        .map(|one| Identifier::new(&one.kind, one.value.clone()))
        .collect();
    marked(&found.id, &identifiers)?;
    if found.title.is_none() && identifiers.is_empty() {
        return wrong(
            "a book has neither a title nor an identifier",
            "Give at least one, because WordPerch checks it against the book it asked about.",
        );
    }
    let supplied = [
        ("title", found.title.is_some()),
        ("subtitle", found.subtitle.is_some()),
        ("authors", !found.authors.is_empty()),
        ("series", !found.series.is_empty()),
        ("description", found.description.is_some()),
        ("published", found.published.is_some()),
        ("firstPublished", found.first_published.is_some()),
        ("language", found.language.is_some()),
        ("publisher", found.publisher.is_some()),
        ("pages", found.pages.is_some()),
        ("subjects", !found.subjects.is_empty()),
        ("covers", !found.covers.is_empty()),
        ("identifiers", !identifiers.is_empty()),
        ("facts", !found.facts.is_empty()),
    ];
    listed(&supplied, about)
}

fn listed(supplied: &[(&str, bool)], about: &FactsAbout) -> Checked {
    let missing = supplied
        .iter()
        .find(|(field, given)| *given && !about.supplies.iter().any(|one| one == field));
    match missing {
        Some((field, _)) => wrong(
            &format!("a record has {field}, which plugin.json doesn't list, so WordPerch leaves it out"),
            "Add it to supplies. The admin sees that list before turning the plugin on.",
        ),
        None => Ok(()),
    }
}

pub fn it_answers_what_was_asked<P: Plugin + Facts + Default>(
    host: fn() -> TestHost<P>,
    questions: &[fn() -> Question],
) -> Checked {
    questions.iter().try_for_each(|question| answered(host, *question))
}

fn answered<P: Plugin + Facts + Default>(host: fn() -> TestHost<P>, question: fn() -> Question) -> Checked {
    let (host, question) = (host(), question());
    let about = declared(&host, &question)?;
    let count = match host.ask(&question) {
        Step::People(people) if about_people(&question) => {
            people.iter().try_for_each(|found| person(found, &about))?;
            people.len()
        }
        Step::Books(books) if !about_people(&question) => {
            books.iter().try_for_each(|found| book(found, &about))?;
            books.len()
        }
        other @ (Step::Ask(_) | Step::People(_) | Step::Books(_) | Step::Nothing | Step::Busy(_) | Step::Failed(_)) => {
            return wrong(
                &format!("the question the contract tests ask was answered with {other:?}"),
                "Record the source's answers in the test host, and answer a question about people with people and one about books with books.",
            );
        }
    };
    if (1..=MOST_CANDIDATES).contains(&count) {
        return Ok(());
    }
    wrong(
        &format!("the answer has {count} records"),
        "Answer with 1 to 10 records, or with Step::Nothing when there is none.",
    )
}

pub fn the_same_question_has_the_same_answer<P: Plugin + Facts + Default>(
    host: fn() -> TestHost<P>,
    questions: &[fn() -> Question],
) -> Checked {
    questions
        .iter()
        .try_for_each(|question| answered_alike(host, *question))
}

fn answered_alike<P: Plugin + Facts + Default>(host: fn() -> TestHost<P>, question: fn() -> Question) -> Checked {
    let (first, question) = (host(), question());
    let answer = first.ask(&question);
    if answer == first.ask(&question) && answer == host().ask(&question) {
        return Ok(());
    }
    wrong(
        "asking twice gave two different answers",
        "Answer from the question, the note and the reply only, and keep the source's own order.",
    )
}

fn reply(status: u16, body: &str) -> Reply {
    Reply {
        status,
        headers: vec![("retry-after".to_owned(), vec![WAIT.to_string()])],
        body: body.to_owned(),
    }
}

pub fn a_refusal_keeps_its_meaning<P: Plugin + Facts + Default>(
    host: fn() -> TestHost<P>,
    questions: &[fn() -> Question],
) -> Checked {
    questions.iter().try_for_each(|question| refused(host, *question))
}

fn refused<P: Plugin + Facts + Default>(host: fn() -> TestHost<P>, question: fn() -> Question) -> Checked {
    let (host, question) = (host(), question());
    for status in [429, 503] {
        let found = host.answered(&question, &reply(status, ""));
        if found != Step::Busy(Some(WAIT)) {
            return wrong(
                &format!("when the source answered {status} with Retry-After, the plugin gave {found:?}"),
                "Start next() with: if let Some(step) = reply.refusal() { return step; }",
            );
        }
    }
    for (status, body) in [
        (500, ""),
        (200, "<html>An error page</html>"),
        (200, ""),
        (200, "[]"),
        (200, "{}"),
    ] {
        let found = host.answered(&question, &reply(status, body));
        if matches!(found, Step::People(_) | Step::Books(_)) {
            return wrong(
                &format!("the plugin found records in the answer {status} {body:?}"),
                "Give Step::Failed when an answer can't be read, and Step::Nothing when it is empty.",
            );
        }
    }
    Ok(())
}

#[macro_export]
macro_rules! facts_contract {
    ($host:ident, $($question:ident),+ $(,)?) => {
        mod facts_contract {
            use super::$host as host;
            use $crate::contract::facts as checks;

            const QUESTIONS: &[fn() -> $crate::facts::Question] = &[$(super::$question),+];

            $crate::__facts_tests! {
                the_manifest_declares_it,
                it_answers_what_was_asked,
                the_same_question_has_the_same_answer,
                a_refusal_keeps_its_meaning,
            }
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __facts_tests {
    ($($case:ident,)*) => {
        $(
            #[test]
            fn $case() {
                $crate::contract::hold("facts", || checks::$case(host, QUESTIONS));
            }
        )*
    };
}
