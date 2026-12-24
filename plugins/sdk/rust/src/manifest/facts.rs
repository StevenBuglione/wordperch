use serde::{Deserialize, Serialize};

pub const PERSON_FIELDS: [&str; 6] = ["biography", "portrait", "years", "sortName", "identifiers", "facts"];
pub const BOOK_FIELDS: [&str; 14] = [
    "title",
    "subtitle",
    "authors",
    "series",
    "description",
    "published",
    "firstPublished",
    "language",
    "publisher",
    "pages",
    "subjects",
    "covers",
    "identifiers",
    "facts",
];
const MOST_READS: usize = 20;
const FASTEST: u32 = 600;
const MOST_A_DAY: u32 = 1_000_000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FactsSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub people: Option<FactsAbout>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub books: Option<FactsAbout>,
    pub per_minute: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_day: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<FactsKey>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FactsAbout {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reads: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub finds: bool,
    pub supplies: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FactsKey {
    pub setting: String,
    pub host: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub before: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}

pub fn identifier_kind(kind: &str) -> bool {
    (1..=40).contains(&kind.len())
        && kind
            .split('-')
            .all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
        && kind.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
}

fn language(code: &str) -> bool {
    (2..=3).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_lowercase())
}

fn name(text: &str) -> bool {
    (1..=60).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

impl FactsAbout {
    fn problems(&self, about: &str, known: &[&str], out: &mut Vec<String>) {
        if self.reads.is_empty() && !self.finds {
            out.push(format!(
                "facts.{about} needs reads with the kinds of identifier it can look up, or \"finds\": true, or both"
            ));
        }
        if self.reads.len() > MOST_READS {
            out.push(format!(
                "facts.{about}.reads lists at most {MOST_READS} kinds of identifier"
            ));
        }
        for wrong in self.reads.iter().filter(|kind| !identifier_kind(kind)) {
            out.push(format!(
                "facts.{about}.reads has '{wrong}'; a kind of identifier is lower-case words joined by dashes, such as openlibrary-author"
            ));
        }
        if self.supplies.is_empty() {
            out.push(format!(
                "facts.{about}.supplies must list what it can answer: {}",
                known.join(", ")
            ));
        }
        for wrong in self.supplies.iter().filter(|field| !known.contains(&field.as_str())) {
            out.push(format!(
                "facts.{about}.supplies has '{wrong}'; the fields are {}",
                known.join(", ")
            ));
        }
        if !self.languages.is_empty() && !self.supplies.iter().any(|field| field == "biography") {
            out.push(format!(
                "facts.{about}.languages says which languages a biography can be in, so supplies needs biography"
            ));
        }
        for wrong in self.languages.iter().filter(|code| !language(code)) {
            out.push(format!(
                "facts.{about}.languages has '{wrong}'; a language is its two or three letters, such as es"
            ));
        }
    }
}

impl FactsSpec {
    pub fn problems(&self, hosts: &[&str], settings: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        if self.people.is_none() && self.books.is_none() {
            out.push("facts needs people, books or both".into());
        }
        if let Some(people) = &self.people {
            people.problems("people", &PERSON_FIELDS, &mut out);
        }
        if let Some(books) = &self.books {
            books.problems("books", &BOOK_FIELDS, &mut out);
        }
        if !(1..=FASTEST).contains(&self.per_minute) {
            out.push(format!(
                "facts.perMinute must be 1 to {FASTEST}, the most requests the source allows"
            ));
        }
        if self.per_day.is_some_and(|most| !(1..=MOST_A_DAY).contains(&most)) {
            out.push(format!("facts.perDay must be 1 to {MOST_A_DAY}, or left out"));
        }
        if hosts.is_empty() {
            out.push(
                "facts needs a 'network:' permission for each host the server asks, such as network:example.org".into(),
            );
        }
        if let Some(key) = &self.key {
            key.problems(hosts, settings, &mut out);
        }
        out
    }
}

impl FactsKey {
    fn problems(&self, hosts: &[&str], settings: &[&str], out: &mut Vec<String>) {
        if !settings.contains(&self.setting.as_str()) {
            out.push(format!(
                "facts.key.setting '{}' must be one of settings, with type SECRET",
                self.setting
            ));
        }
        if !hosts.contains(&self.host.as_str()) || self.host.starts_with('*') {
            out.push(format!(
                "facts.key.host '{}' must be one of the plugin's 'network:' hosts, in full",
                self.host
            ));
        }
        let place = match (&self.header, &self.query) {
            (Some(header), None) => name(header),
            (None, Some(query)) => name(query) && self.before.is_empty(),
            (Some(_), Some(_)) | (None, None) => false,
        };
        if !place || self.before.len() > 20 || !self.before.bytes().all(|b| (0x20..0x7f).contains(&b)) {
            out.push(
                "facts.key names a header, with before for a word such as 'Bearer ', or a query field, not both".into(),
            );
        }
    }
}
