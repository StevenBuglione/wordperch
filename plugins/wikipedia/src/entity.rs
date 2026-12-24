use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;
use wordperch_plugin::facts::{Step, encoded};

use crate::{Known, LANGUAGES, OPEN_LIBRARY, WIKIDATA, unreadable};

const API: &str = "https://www.wikidata.org/w/api.php?format=json&formatversion=2";
const NAMED_IN: [&str; 3] = ["en", "mul", "es"];
const HUMAN: &str = "Q5";
const KEPT: [(&str, &str); 6] = [
    ("P648", OPEN_LIBRARY),
    ("P214", "viaf"),
    ("P213", "isni"),
    ("P227", "gnd"),
    ("P244", "lccn-name"),
    ("P2963", "goodreads-author"),
];
const DAY: u64 = 11;
const MONTH: u64 = 10;
const YEAR: u64 = 9;

#[derive(Deserialize)]
struct Entities {
    entities: BTreeMap<String, Entity>,
}

#[derive(Deserialize)]
struct Entity {
    id: String,
    #[serde(default)]
    labels: BTreeMap<String, Term>,
    #[serde(default)]
    aliases: BTreeMap<String, Vec<Term>>,
    #[serde(default)]
    claims: BTreeMap<String, Vec<Claim>>,
    #[serde(default)]
    sitelinks: BTreeMap<String, Sitelink>,
}

#[derive(Deserialize)]
struct Term {
    value: String,
}

#[derive(Deserialize)]
struct Sitelink {
    title: String,
}

#[derive(Deserialize)]
struct Claim {
    mainsnak: Snak,
    rank: String,
}

#[derive(Deserialize)]
struct Snak {
    datavalue: Option<Data>,
}

#[derive(Deserialize)]
struct Data {
    value: Value,
}

#[derive(Deserialize)]
struct Search {
    query: Hits,
}

#[derive(Deserialize)]
struct Hits {
    search: Vec<Hit>,
}

#[derive(Deserialize)]
struct Hit {
    title: String,
}

pub(crate) fn numbered(id: &str, letter: char) -> bool {
    id.strip_prefix(letter)
        .is_some_and(|number| (1..=12).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit()))
}

pub(crate) fn address(id: &str) -> String {
    let wanted = encoded("labels|aliases|claims|sitelinks");
    let languages = encoded(&NAMED_IN.join("|"));
    let sites = encoded(&LANGUAGES.map(site).join("|"));
    format!("{API}&action=wbgetentities&ids={id}&props={wanted}&languages={languages}&sitefilter={sites}")
}

fn site(language: &str) -> String {
    format!("{language}wiki")
}

pub(crate) fn search(author: &str) -> String {
    format!("{API}&action=query&list=search&srnamespace=0&srlimit=2&srsearch=haswbstatement%3AP648%3D{author}")
}

pub(crate) fn only(body: &str) -> Result<Option<String>, Step> {
    let found: Search = serde_json::from_str(body).map_err(|_| unreadable("Wikidata"))?;
    let mut hits = found.query.search.into_iter();
    let first = hits.next().map(|hit| hit.title).filter(|id| numbered(id, 'Q'));
    Ok(first.filter(|_| hits.next().is_none()))
}

impl Entity {
    fn values(&self, property: &str) -> Vec<&Value> {
        let claims = self.claims.get(property).map_or(&[][..], Vec::as_slice);
        let ranked = |rank: &str| -> Vec<&Value> {
            let ranked = claims.iter().filter(|claim| claim.rank == rank);
            ranked
                .filter_map(|claim| claim.mainsnak.datavalue.as_ref())
                .map(|data| &data.value)
                .collect()
        };
        let preferred = ranked("preferred");
        if preferred.is_empty() {
            ranked("normal")
        } else {
            preferred
        }
    }

    fn is_a_person(&self) -> bool {
        self.values("P31").iter().any(|value| value["id"] == HUMAN)
    }

    fn day(&self, property: &str) -> Option<String> {
        let mut days = self.values(property).into_iter().filter_map(day);
        let first = days.next()?;
        let same_year = |other: &String| other.split('-').next() == first.split('-').next();
        let rest: Vec<String> = days.collect();
        if !rest.iter().all(same_year) {
            return None;
        }
        if rest.iter().all(|other| *other == first) {
            return Some(first);
        }
        first.split('-').next().map(str::to_owned)
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        let labels = NAMED_IN.iter().filter_map(|language| self.labels.get(*language));
        let aliases = NAMED_IN
            .iter()
            .filter_map(|language| self.aliases.get(*language))
            .flatten();
        let titles = LANGUAGES
            .iter()
            .filter_map(|language| self.sitelinks.get(&site(language)))
            .filter_map(|link| link.title.split(" (").next());
        for name in labels.chain(aliases).map(|term| term.value.as_str()).chain(titles) {
            if !names.iter().any(|known| known == name) {
                names.push(name.to_owned());
            }
        }
        names
    }
}

fn day(value: &Value) -> Option<String> {
    let time = value["time"].as_str()?.strip_prefix('+')?;
    let date = time.split('T').next()?;
    let length = match value["precision"].as_u64()? {
        DAY => 10,
        MONTH => 7,
        YEAR => 4,
        _ => return None,
    };
    date.get(..length).map(str::to_owned)
}

pub(crate) fn read(body: &str) -> Result<Option<Known>, Step> {
    let mut found: Entities = serde_json::from_str(body).map_err(|_| unreadable("Wikidata"))?;
    let Some((asked, entity)) = found.entities.pop_first() else {
        return Ok(None);
    };
    let names = entity.names();
    if !entity.is_a_person() || names.is_empty() {
        return Ok(None);
    }
    let mut identifiers = vec![(WIKIDATA.to_owned(), entity.id.clone())];
    if asked != entity.id {
        identifiers.push((WIKIDATA.to_owned(), asked));
    }
    for (property, kind) in KEPT {
        let values = entity.values(property).into_iter().filter_map(Value::as_str);
        identifiers.extend(values.map(|value| (kind.to_owned(), value.to_owned())));
    }
    Ok(Some(Known {
        names,
        born: entity.day("P569"),
        died: entity.day("P570"),
        identifiers,
        articles: LANGUAGES
            .iter()
            .filter_map(|language| {
                Some((
                    (*language).to_owned(),
                    entity.sitelinks.get(&site(language))?.title.clone(),
                ))
            })
            .collect(),
        portrait: entity
            .values("P18")
            .first()
            .and_then(|file| file.as_str())
            .map(str::to_owned),
        biographies: Vec::new(),
        id: entity.id,
    }))
}
