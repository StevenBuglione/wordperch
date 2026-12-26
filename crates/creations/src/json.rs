use std::cell::RefCell;
use std::collections::BTreeSet;

use serde_json::{Map, Value};
use wordperch_creations_api::Problem;

#[derive(Debug, Default)]
pub(crate) struct Notes(RefCell<Vec<Problem>>);

impl Notes {
    pub(crate) fn add(&self, at: &str, says: impl Into<String>) {
        self.0.borrow_mut().push(Problem {
            at: at.to_owned(),
            says: says.into(),
        });
    }

    pub(crate) fn all(self) -> Vec<Problem> {
        self.0.into_inner()
    }
}

#[derive(Debug)]
pub(crate) struct Object<'a> {
    pub(crate) at: String,
    pub(crate) notes: &'a Notes,
    map: &'a Map<String, Value>,
    used: RefCell<BTreeSet<&'a str>>,
}

impl<'a> Object<'a> {
    pub(crate) fn of(value: &'a Value, at: &str, notes: &'a Notes) -> Option<Self> {
        let Some(map) = value.as_object() else {
            notes.add(at, "This has to be a group with names, in braces.");
            return None;
        };
        Some(Self {
            at: at.to_owned(),
            notes,
            map,
            used: RefCell::default(),
        })
    }

    pub(crate) fn place(&self, key: &str) -> String {
        if self.at.is_empty() {
            key.to_owned()
        } else {
            format!("{}.{key}", self.at)
        }
    }

    pub(crate) fn get(&self, key: &str) -> Option<&'a Value> {
        let (name, value) = self.map.get_key_value(key)?;
        self.used.borrow_mut().insert(name);
        Some(value)
    }

    pub(crate) fn need(&self, key: &str) -> Option<&'a Value> {
        let found = self.get(key);
        if found.is_none() {
            self.notes.add(&self.at, format!("\"{key}\" is missing."));
        }
        found
    }

    pub(crate) fn text(&self, key: &str, limit: usize) -> Option<String> {
        self.need(key)?;
        self.maybe_text(key, limit)
    }

    pub(crate) fn maybe_text(&self, key: &str, limit: usize) -> Option<String> {
        let value = self.get(key)?;
        let place = self.place(key);
        let Some(text) = value.as_str() else {
            self.notes.add(&place, "This has to be text.");
            return None;
        };
        if text.trim().is_empty() || text.chars().any(char::is_control) {
            self.notes.add(&place, "This has to say something, on one line.");
        }
        if text.chars().count() > limit {
            self.notes
                .add(&place, format!("This is longer than {limit} characters."));
        }
        Some(text.to_owned())
    }

    pub(crate) fn number(&self, key: &str) -> Option<i64> {
        let value = self.get(key)?;
        let number = value.as_i64();
        if number.is_none() {
            self.notes.add(&self.place(key), "This has to be a whole number.");
        }
        number
    }

    pub(crate) fn yes(&self, key: &str) -> bool {
        let Some(value) = self.get(key) else {
            return false;
        };
        value.as_bool().unwrap_or_else(|| {
            self.notes.add(&self.place(key), "This has to be true or false.");
            false
        })
    }

    pub(crate) fn list(&self, key: &str, limit: usize) -> Vec<(String, &'a Value)> {
        let Some(value) = self.get(key) else {
            return Vec::new();
        };
        let place = self.place(key);
        let Some(items) = value.as_array() else {
            self.notes.add(&place, "This has to be a list.");
            return Vec::new();
        };
        if items.len() > limit {
            self.notes.add(&place, format!("There can be at most {limit}."));
        }
        let numbered = items.iter().take(limit).enumerate();
        numbered
            .map(|(index, item)| (format!("{place}.{index}"), item))
            .collect()
    }

    pub(crate) fn texts(&self, key: &str, limit: usize) -> Vec<String> {
        let read = |(place, value): (String, &Value)| {
            let text = value.as_str().map(str::to_owned);
            if text.is_none() {
                self.notes.add(&place, "This has to be text.");
            }
            text
        };
        self.list(key, limit).into_iter().filter_map(read).collect()
    }

    pub(crate) fn members(&self, key: &str, limit: usize) -> Vec<(&'a String, String, &'a Value)> {
        let Some(value) = self.get(key) else {
            return Vec::new();
        };
        let place = self.place(key);
        let Some(inner) = Object::of(value, &place, self.notes) else {
            return Vec::new();
        };
        if inner.map.len() > limit {
            self.notes.add(&place, format!("There can be at most {limit}."));
        }
        let all = inner.map.iter().take(limit);
        all.map(|(name, value)| (name, format!("{place}.{name}"), value))
            .collect()
    }

    pub(crate) fn one_of(&self, keys: &[&'static str]) -> Option<(&'static str, &'a Value)> {
        let mut found = keys.iter().filter_map(|key| self.get(key).map(|value| (*key, value)));
        let first = found.next();
        if first.is_none() || found.next().is_some() {
            self.notes
                .add(&self.at, format!("This needs exactly one of: {}.", keys.join(", ")));
            return None;
        }
        first
    }

    pub(crate) fn finish(self) {
        let used = self.used.into_inner();
        for name in self.map.keys().filter(|name| !used.contains(name.as_str())) {
            self.notes
                .add(&self.at, format!("\"{name}\" isn't something a helper has here."));
        }
    }
}

pub(crate) fn id(name: &str) -> bool {
    let mut letters = name.chars();
    letters.next().is_some_and(|c| c.is_ascii_lowercase())
        && name.len() <= 24
        && letters.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
