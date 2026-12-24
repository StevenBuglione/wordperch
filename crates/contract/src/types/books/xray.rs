use serde::{Deserialize, Serialize};

use crate::types::AskAnswer;
use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayDescription {
    pub name: String,
    pub offer: XrayOffer,
    #[wire(format = "uuid")]
    pub operation_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayEntry {
    pub name: String,
    pub kind: XrayEntryKind,
    pub mentions: i64,
    pub total: i64,
    pub first_chapter: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Wire)]
#[wire(inline)]
pub enum XrayEntryKind {
    #[serde(rename = "person")]
    Person,
    #[serde(rename = "place")]
    Place,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayIndex {
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to: Option<i64>,
    pub scope: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub entries: Option<Vec<XrayEntry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub behind: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayLink {
    pub name: String,
    pub together: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayMoment {
    pub chapter: i64,
    pub quote: String,
    pub href: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayOffer {
    pub model: String,
    #[wire(description = "Opaque proof of the current session, book, reading scope and granted profile.")]
    pub proof: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct XrayPerson {
    pub name: String,
    pub kind: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub up_to: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub total: Option<i64>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub first_chapter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub chapters: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub connections: Option<Vec<XrayLink>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(optional)]
    pub moments: Option<Vec<XrayMoment>>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub offer: Option<XrayOffer>,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub about: Option<AskAnswer>,
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<XrayDescription>();
    registry.include::<XrayEntry>();
    registry.include::<XrayIndex>();
    registry.include::<XrayLink>();
    registry.include::<XrayMoment>();
    registry.include::<XrayOffer>();
    registry.include::<XrayPerson>();
}
