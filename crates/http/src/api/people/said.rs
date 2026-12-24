use std::sync::Arc;

use rusqlite::Connection;
use wordperch_contract::types::{
    AuthorFact, AuthorFactKind, AuthorFactValue, AuthorFacts, AuthorSource, AuthorSourceKind,
};
use wordperch_library_api::people::{People as _, Person, PortraitFiles as _, SourceCredit, SourceSaid, SourceText};
use wordperch_sources_api::records::{Credit, Fact, FactValue, Identifier, KnownWork};
use wordperch_sources_api::{Finding, Sources as _, Who};
use wordperch_store::{Result, now};

use super::super::Api;
use crate::Services;

const AT_ONCE: usize = 200;

const fn person(who: Who<'_>) -> Person<'_> {
    Person {
        connection: who.connection,
        id: who.id,
    }
}

pub(super) fn credit(name: String, credit: Credit) -> SourceCredit {
    SourceCredit {
        name,
        link: credit.link,
        licence: credit.licence,
        licence_link: credit.licence_link,
        creator: credit.creator,
    }
}

pub(super) fn known_works<S: Services>(db: &Connection, who: Who<'_>) -> rusqlite::Result<Vec<KnownWork>> {
    let books = S::LibraryPeople::writer_books(db, person(who))?.into_iter();
    Ok(books
        .map(|book| KnownWork {
            title: book.title,
            identifiers: book
                .isbn
                .map(|value| Identifier {
                    kind: "isbn".to_owned(),
                    value,
                })
                .into_iter()
                .collect(),
        })
        .collect())
}

fn told<S: Services>(finding: Finding) -> SourceSaid {
    let Finding { source, name, record } = finding;
    let (born, died) = record.years();
    SourceSaid {
        credit: SourceCredit {
            name: name.clone(),
            link: record.link,
            ..SourceCredit::default()
        },
        biographies: record
            .biographies
            .into_iter()
            .filter_map(|text| {
                Some(SourceText {
                    text: S::LibraryPeople::biography_text(&text.text)?,
                    language: text.language,
                    credit: credit(name.clone(), text.credit),
                })
            })
            .collect(),
        born,
        died,
        sort_name: record.sort_name,
        pictured: record.portrait.is_some(),
        source,
    }
}

pub(super) fn say<S: Services>(tx: &Connection, who: Who<'_>) -> rusqlite::Result<()> {
    let said: Vec<SourceSaid> = S::Sources::findings(tx, who)?.into_iter().map(told::<S>).collect();
    S::LibraryPeople::sources_said(tx, person(who), &said, now())
}

pub(super) async fn again<S: Services>(api: &Arc<Api<S>>) -> Result<()> {
    let known = api.db(|store| store.read(|db| Ok(S::Sources::known(db)?))).await?;
    let kept = api
        .db(|store| {
            store.read(|db| {
                let kept = S::LibraryPeople::source_values(db)?;
                Ok(kept)
            })
        })
        .await?;
    let mut people: Vec<(String, String)> = known.into_iter().chain(kept).collect();
    people.sort();
    people.dedup();
    for some in people.chunks(AT_ONCE) {
        let some = some.to_vec();
        api.db(move |store| {
            store.write(|tx| {
                let mut said = some.iter().map(|(connection, id)| say::<S>(tx, Who { connection, id }));
                Ok(said.try_for_each(|one| one)?)
            })
        })
        .await?;
    }
    Ok(())
}

pub(super) async fn fetch_missing<S: Services>(api: &Arc<Api<S>>) -> Result<()> {
    let files = S::LibraryPortraits::new(&api.config.assets);
    api.db(move |store| {
        store.write(|tx| {
            let mut portraits = S::LibraryPeople::source_portraits(tx)?;
            portraits.retain(|one| !files.has(&one.version));
            for lost in &portraits {
                let who = Who {
                    connection: &lost.connection,
                    id: &lost.person,
                };
                S::LibraryPeople::forget_source_portrait(tx, person(who), &lost.source)?;
                S::Sources::portrait_lost(tx, who, &lost.source)?;
            }
            Ok(())
        })
    })
    .await
}

fn value(value: FactValue) -> AuthorFactValue {
    let (kind, text) = match value {
        FactValue::Text(text) => (AuthorFactKind::Text, text),
        FactValue::Number(number) => (AuthorFactKind::Number, number.to_string()),
        FactValue::Date(date) => (AuthorFactKind::Date, date),
        FactValue::Link(link) => (AuthorFactKind::Link, link),
    };
    AuthorFactValue { kind, text }
}

fn fact(fact: Fact) -> AuthorFact {
    AuthorFact {
        label: fact.label,
        values: fact.values.into_iter().map(value).collect(),
    }
}

pub(super) fn facts<S: Services>(db: &Connection, who: Who<'_>) -> rusqlite::Result<Vec<AuthorFacts>> {
    let facts = S::Sources::facts(db, who)?.into_iter();
    Ok(facts
        .map(|one| AuthorFacts {
            source: AuthorSource {
                kind: AuthorSourceKind::Source,
                name: one.name,
                link: one.link,
                licence: None,
                licence_link: None,
                creator: None,
            },
            facts: one.facts.into_iter().map(fact).collect(),
        })
        .collect())
}
