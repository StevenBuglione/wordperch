use serde::{Deserialize, Serialize};

use super::{CoverBook, ProviderId, ShelfBook};
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Author {
    pub id: ProviderId,
    pub name: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub books: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub series: Option<i64>,
    #[wire(description = "The ID of one of their books, for a cover.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub cover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub read: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub status: Option<String>,
    #[wire(description = "The letter to file under, A to Z without accents, or # for the rest.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, min_length = 1, max_length = 1)]
    pub letter: Option<String>,
    #[wire(description = "Surname first, only when a library or source gave it.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sort_name: Option<String>,
    #[wire(
        description = "Up to three books, when asked for with covers: the one being read, then the next, then the rest in order."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub covers: Option<Vec<CoverBook>>,
    #[wire(
        optional,
        description = "Present when there is a portrait. Ask for it with size=small and this as v; it changes when the picture does."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AuthorDetail {
    pub id: ProviderId,
    pub name: String,
    pub books: Vec<ShelfBook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub read: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub reading: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional, minimum = 0)]
    pub series: Option<i64>,
    #[wire(description = "Surname first, only when a library or source gave it.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub sort_name: Option<String>,
    #[wire(optional, description = "Left out when nothing is known.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub biography: Option<AuthorBiography>,
    #[wire(optional, description = "Left out when there is no picture that may be shown.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait: Option<AuthorPortrait>,
    #[wire(optional, description = "Left out when neither year is known.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub years: Option<AuthorYears>,
    #[wire(
        optional,
        description = "What outside sources add of their own, each under the source's name. Left out when there is nothing."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facts: Option<Vec<AuthorFacts>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AuthorFacts {
    pub source: AuthorSource,
    pub facts: Vec<AuthorFact>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AuthorFact {
    #[wire(description = "What the fact is about, in the source's words, such as Awards.")]
    pub label: String,
    pub values: Vec<AuthorFactValue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AuthorFactValue {
    pub kind: AuthorFactKind,
    #[wire(
        description = "The value as plain text: a number in digits, a date as 1775, 1775-12 or 1775-12-16, and a link as an https address."
    )]
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum AuthorFactKind {
    #[serde(rename = "text")]
    Text,
    #[serde(rename = "number")]
    Number,
    #[serde(rename = "date")]
    Date,
    #[serde(rename = "link")]
    Link,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AuthorBiography {
    #[wire(
        min_length = 1,
        max_length = 4000,
        description = "Plain text, never markup. A blank line separates paragraphs."
    )]
    pub text: String,
    #[wire(
        optional,
        description = "The text's language, such as en or pt-BR, when it is known."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    pub source: AuthorSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AuthorPortrait {
    #[wire(description = "Ask for the picture with this as v. It changes when the picture does.")]
    pub version: String,
    #[wire(minimum = 1, description = "The large picture's width in pixels.")]
    pub width: i64,
    #[wire(minimum = 1, description = "The large picture's height in pixels.")]
    pub height: i64,
    pub source: AuthorSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AuthorYears {
    #[wire(
        optional,
        description = "The year of birth. A year before the common era is negative."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub born: Option<i64>,
    #[wire(
        optional,
        description = "The year of death. Left out for someone who is alive and when it isn't known."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub died: Option<i64>,
    pub source: AuthorSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AuthorSource {
    pub kind: AuthorSourceKind,
    #[wire(
        max_length = 100,
        description = "The source as people know it, such as Wikipedia or Kavita. Empty for admin."
    )]
    pub name: String,
    #[wire(optional, description = "The page it comes from, always https.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[wire(
        optional,
        description = "The licence's short name, such as CC BY-SA 4.0 or Public domain. Always there for a portrait from an outside source."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    #[wire(optional, description = "The licence's own page, always https.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence_link: Option<String>,
    #[wire(
        optional,
        description = "Who to credit: a picture's photographer or painter. Show it wherever the picture is shown large."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creator: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(
    inline,
    description = "library is the reader's own library, source an outside source a plugin asked, and admin something an admin put there."
)]
pub enum AuthorSourceKind {
    #[serde(rename = "library")]
    Library,
    #[serde(rename = "source")]
    Source,
    #[serde(rename = "admin")]
    Admin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Authors {
    pub authors: Vec<Author>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[wire(
    inline,
    description = "found shows the best that the library and the sources have, own shows what an admin put there, and nothing shows none until an admin decides otherwise. Later lookups never change own or nothing."
)]
pub enum AuthorChoice {
    #[serde(rename = "found")]
    Found,
    #[serde(rename = "own")]
    Own,
    #[serde(rename = "nothing")]
    Nothing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AuthorChoices {
    pub biography: AuthorChoice,
    pub portrait: AuthorChoice,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AuthorFound {
    #[wire(
        optional,
        description = "Where the best biography that was found comes from. Left out when there is none."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub biography: Option<AuthorSource>,
    #[wire(
        optional,
        description = "Where the best portrait that was found comes from. Left out when there is none."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait: Option<AuthorSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct AdminAuthor {
    pub id: String,
    pub choices: AuthorChoices,
    #[wire(
        optional,
        description = "What the library and the sources have, also while an admin shows something else or nothing. An older server leaves it out."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<AuthorFound>,
    #[wire(optional, description = "What readers see now. Left out when there is none.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub biography: Option<AuthorBiography>,
    #[wire(optional, description = "What readers see now. Left out when there is none.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait: Option<AuthorPortrait>,
    #[wire(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub years: Option<AuthorYears>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuthorBiographyText {
    #[wire(
        min_length = 1,
        max_length = 4000,
        description = "Plain text. Markup and web addresses are taken out."
    )]
    pub text: String,
    #[wire(optional, max_length = 35, description = "The text's language, such as en or pt-BR.")]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}
