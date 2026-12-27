mod english;
mod spanish;

use serde::{Deserialize, Serialize};
use wordperch_core::language::Language;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    pub title: String,
    pub body: String,
}

impl Words {
    fn new(title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Machine {
    Phone,
    Tablet,
    Browser,
    Tv,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LoanEnd {
    WentBack(Option<String>),
    LenderLostIt(Option<String>),
    LendingOff,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Matter {
    Idea,
    Problem,
    Book(Option<String>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum By {
    You,
    Admin(Option<String>),
    ServerCode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccountChange {
    NewCode { replaces: bool },
    SignedOut { device: Option<String> },
    ProviderUnlinked,
    NowAdmin,
    NowReader,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Told {
    Lent {
        by: Option<String>,
        title: String,
        month: u8,
        day: u8,
    },
    GaveBack {
        by: Option<String>,
        title: String,
    },
    AskedBack {
        by: Option<String>,
        title: String,
    },
    LoanEnded {
        title: String,
        why: LoanEnd,
    },
    LoanIsBack {
        by: Option<String>,
        title: String,
    },
    Replied {
        about: Matter,
        reply: String,
    },
    SignedIn {
        machine: Machine,
        name: Option<String>,
    },
    AsksToOpen {
        person: Option<String>,
        machine: Machine,
        name: Option<String>,
    },
    AccountChanged {
        by: By,
        change: AccountChange,
    },
    ServerAlert {
        kind: String,
        name: String,
        title: String,
        cause: String,
    },
    BooksAdded {
        count: usize,
        first: String,
    },
    BookAdded {
        title: String,
    },
    XrayReady {
        title: String,
    },
    Looked {
        about: Matter,
        done: bool,
        said: String,
    },
    ReplyWaits {
        chapter: Option<i32>,
        reaches: Reaches,
    },
    Draft {
        from: Option<String>,
        chapter: Option<String>,
        title: String,
        written: Option<String>,
    },
    News {
        count: usize,
        last: String,
    },
    AlertsWork {
        device: String,
    },
    IsItYou {
        tv: String,
    },
    PluginReady {
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reaches {
    PlaceIsPast,
    NotYet { title: String },
}

impl Told {
    #[must_use]
    pub fn words(&self, language: Language) -> Words {
        match language {
            Language::English => english::words(self),
            Language::Spanish => spanish::words(self),
        }
    }

    #[must_use]
    pub fn kept(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }

    #[must_use]
    pub fn read(kept: &str) -> Option<Self> {
        serde_json::from_str(kept).ok()
    }
}

#[must_use]
pub fn chapter(number: i32, language: Language) -> String {
    match language {
        Language::English => format!("Chapter {number}"),
        Language::Spanish => format!("Capítulo {number}"),
    }
}

#[cfg(test)]
mod tests;
