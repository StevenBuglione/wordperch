use crate::plugin::Exports;

#[doc(hidden)]
#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
pub mod bindings {
    wit_bindgen::generate!({
        world: "facts-plugin",
        path: "wit",
        pub_export_macro: true,
        export_macro_name: "export_part",
        default_bindings_module: "wordperch_plugin::facts::bindings",
        additional_derives: [PartialEq],
        with: { "wordperch:plugin/types@2.0.0": crate::bindings::wordperch::plugin::types },
    });
}

use bindings::exports::wordperch::plugin::facts as exports;

pub use bindings::wordperch::plugin::fact_types::{
    Ask, Book, BookIdentifier, BookQuery, Contributor, Credit, CreditedText, Fact, FactValue, Identifier, KnownWork,
    Level, Person, PersonLookup, PersonQuery, Picture, Question, Reply, Request, SeriesPlace, Step,
};

pub const MOST_STEPS: usize = 8;
pub const MOST_CANDIDATES: usize = 10;
pub const LONGEST_NOTE: usize = 64 * 1024;

pub fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push('%');
            for half in [byte >> 4, byte & 0xf] {
                out.extend(char::from_digit(u32::from(half), 16).map(|digit| digit.to_ascii_uppercase()));
            }
        }
    }
    out
}

pub trait Facts {
    fn begin(&self, question: &Question) -> Step;
    fn next(&self, question: &Question, note: &str, reply: &Reply) -> Step;
}

impl Request {
    pub fn get(address: impl Into<String>) -> Self {
        Self {
            address: address.into(),
            headers: Vec::new(),
            body: None,
        }
    }

    pub fn post(address: impl Into<String>, body: impl Into<String>, content_type: &str) -> Self {
        Self {
            address: address.into(),
            headers: Vec::new(),
            body: Some((body.into(), content_type.to_owned())),
        }
    }

    #[must_use]
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn note(self, note: impl Into<String>) -> Step {
        Step::Ask(Ask {
            request: self,
            note: note.into(),
        })
    }
}

impl Reply {
    pub fn header(&self, name: &str) -> Option<&str> {
        let (_, values) = self
            .headers
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))?;
        values.first().map(String::as_str)
    }

    pub fn refusal(&self) -> Option<Step> {
        match self.status {
            200..=299 => None,
            404 | 410 => Some(Step::Nothing),
            429 | 503 => Some(Step::Busy(
                self.header("retry-after").and_then(|wait| wait.trim().parse().ok()),
            )),
            status => Some(Step::Failed(format!("The source answered with status {status}."))),
        }
    }
}

impl Identifier {
    pub fn new(kind: &str, value: impl Into<String>) -> Self {
        Self {
            kind: kind.to_owned(),
            value: value.into(),
        }
    }
}

impl From<Identifier> for PersonLookup {
    fn from(identifier: Identifier) -> Self {
        Self {
            identifier,
            languages: Vec::new(),
            otherwise: None,
        }
    }
}

impl BookIdentifier {
    pub fn new(kind: &str, value: impl Into<String>, level: Level) -> Self {
        Self {
            kind: kind.to_owned(),
            value: value.into(),
            level,
        }
    }
}

impl Credit {
    pub const fn none() -> Self {
        Self {
            link: None,
            licence: None,
            licence_link: None,
            creator: None,
        }
    }
}

impl Person {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            names: vec![name.into()],
            sort_name: None,
            link: None,
            identifiers: Vec::new(),
            works: Vec::new(),
            born: None,
            died: None,
            biographies: Vec::new(),
            portrait: None,
            facts: Vec::new(),
        }
    }
}

impl Book {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: Some(title.into()),
            subtitle: None,
            link: None,
            credit: Credit::none(),
            identifiers: Vec::new(),
            authors: Vec::new(),
            series: Vec::new(),
            description: None,
            published: None,
            first_published: None,
            language: None,
            publisher: None,
            pages: None,
            subjects: Vec::new(),
            covers: Vec::new(),
            facts: Vec::new(),
        }
    }
}

impl<T: Exports> exports::Guest for T
where
    T::Plugin: Facts,
{
    fn begin(question: Question) -> Step {
        T::with(|plugin| plugin.begin(&question))
    }

    fn next(question: Question, note: String, reply: Reply) -> Step {
        T::with(|plugin| plugin.next(&question, &note, &reply))
    }
}

#[doc(hidden)]
pub const fn exported<T: exports::Guest>() {}
