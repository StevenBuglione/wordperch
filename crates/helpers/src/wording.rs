use std::collections::BTreeMap;

use rusqlite::{Connection, params};
use serde_json::Value as Json;
use wordperch_creations_api::Creations;
use wordperch_creations_api::run::Language;
use wordperch_helpers_api::Chosen;
use wordperch_store::Result;

use crate::{examples, keeping, naming};

type Words = BTreeMap<(String, String), String>;

fn pair(key: &str, from: &Json, to: &Json, words: &mut Words) {
    match (from, to) {
        (Json::String(from), Json::String(to)) if from != to => {
            words.insert((key.to_owned(), from.clone()), to.clone());
        }
        (Json::Object(from), Json::Object(to)) => {
            for (key, from) in from {
                if let Some(to) = to.get(key) {
                    pair(key, from, to, words);
                }
            }
        }
        (Json::Array(from), Json::Array(to)) => {
            for (from, to) in from.iter().zip(to) {
                pair(key, from, to, words);
            }
        }
        _ => {}
    }
}

fn put(key: &str, json: &mut Json, words: &Words) -> bool {
    match json {
        Json::String(text) => match words.get(&(key.to_owned(), text.clone())) {
            Some(word) => {
                word.clone_into(text);
                true
            }
            None => false,
        },
        Json::Object(map) => {
            let mut changed = false;
            for (key, value) in map {
                changed |= put(key, value, words);
            }
            changed
        }
        Json::Array(all) => {
            let mut changed = false;
            for value in all {
                changed |= put(key, value, words);
            }
            changed
        }
        Json::Null | Json::Bool(_) | Json::Number(_) => false,
    }
}

fn words(example: &str, language: Language) -> Words {
    let (from, to) = match language {
        Language::English => (&examples::SPANISH, &examples::ENGLISH),
        Language::Spanish => (&examples::ENGLISH, &examples::SPANISH),
    };
    let read = |all: &[(&str, &str)]| {
        let file = all.iter().find(|(id, _)| *id == example)?.1;
        serde_json::from_str::<Json>(file).ok()
    };
    let mut words = Words::new();
    if let (Some(from), Some(to)) = (read(from), read(to)) {
        pair("", &from, &to, &mut words);
    }
    words
}

fn worded(file: &str, words: &Words) -> Option<String> {
    let mut json = serde_json::from_str(file).ok()?;
    put("", &mut json, words).then(|| json.to_string())
}

fn retold<C: Creations>(example: &str, file: &str, chosen: &Chosen, language: Language) -> Option<String> {
    let told = worded(file, &words(example, language));
    naming::named::<C>(example, told.as_deref().unwrap_or(file), chosen, language).or(told)
}

pub(crate) fn speak<C: Creations>(db: &Connection, principal: &str, language: Language) -> Result<()> {
    for helper in keeping::list(db, principal)? {
        let Some(example) = &helper.example else {
            continue;
        };
        for old in keeping::versions(db, principal, &helper.id)? {
            if let Some(file) = retold::<C>(example, &old.file, &old.chosen, language) {
                db.execute(
                    "UPDATE helper_version SET file=? WHERE helper_id=? AND version=?",
                    params![file, helper.id, old.version],
                )?;
            }
        }
        if let Some(file) = retold::<C>(example, &helper.file, &helper.chosen, language)
            && let Ok(creation) = C::read(&file)
        {
            db.execute(
                "UPDATE helper SET file=?, name=? WHERE id=?",
                params![file, creation.name, helper.id],
            )?;
        }
    }
    Ok(())
}
