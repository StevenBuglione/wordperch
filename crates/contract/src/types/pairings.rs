use serde::{Deserialize, Serialize};

use super::ReaderPermissions;
use crate::wire::Wire;

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayApproval {
    #[wire(pattern = "^[23456789BCDFGHJKMNPQRSTVWXYZ]{8}$")]
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Ask this reader on their phone each time before the TV shows their things again."
    )]
    pub ask_first: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The reader lets this TV use their own AI account. Left out, the TV can't."
    )]
    pub ai: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "The reader also lets this TV use an AI account they pay for by use. Left out, the TV can't when the reader has one."
    )]
    pub ai_by_use: Option<bool>,
}

impl std::fmt::Debug for DisplayApproval {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisplayApproval").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(transparent)]
#[wire(schema = r##"{"$ref": "#/components/schemas/DisplayDevice"}"##)]
pub struct DisplayCandidate(pub serde_json::Value);

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayCode {
    #[wire(format = "uuid")]
    pub id: String,
    pub code: String,
    pub proof: String,
    pub expires_at: i64,
}

impl std::fmt::Debug for DisplayCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisplayCode").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayDevice {
    #[wire(format = "uuid")]
    pub id: String,
    pub name: String,
    pub expires_at: i64,
    #[wire(description = "What the owner lets this TV's reader do. Only in the TV's own GET /api/v2/display.")]
    #[serde(default)]
    #[wire(optional, nullable)]
    pub permissions: Option<ReaderPermissions>,
    #[wire(
        optional,
        description = "Only in the answer to a phone that reviews a TV's code: how its Use my AI switch starts. On when the reader has an AI account and none that is paid by use."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai: Option<bool>,
    #[wire(
        optional,
        description = "Only beside ai, for a reader with an AI account that is paid by use: how the switch for that account starts. Always off."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_by_use: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayTurn {
    #[wire(format = "uuid")]
    pub id: String,
    #[wire(description = "The TV's name.")]
    pub name: String,
    #[wire(description = "The person's name.")]
    pub reader: String,
    #[wire(description = "The person's id, so the TV keeps one row for each person.")]
    pub reader_id: String,
    #[wire(description = "This person is asked on their phone before the TV shows their things again.")]
    pub ask_first: bool,
    #[wire(description = "Whether the TV may show this person's things now.")]
    pub open: bool,
    #[wire(description = "The person said no on their phone just now.")]
    pub refused: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayTurnAnswer {
    pub yes: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayAskFirst {
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayAi {
    pub on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[wire(
        optional,
        description = "Whether that includes an AI account the reader pays for by use. Left out, a TV that may use it keeps it, and any other TV gets the plans only when the reader has such an account."
    )]
    pub by_use: Option<bool>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayExchange {
    #[wire(min_length = 43, max_length = 43)]
    pub proof: String,
}

impl std::fmt::Debug for DisplayExchange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisplayExchange").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase")]
pub struct DisplayRequest {
    #[wire(max_length = 64)]
    pub name: String,
    #[serde(default)]
    #[wire(optional, nullable)]
    pub api_major: Option<i64>,
}

pub(super) fn register(registry: &mut crate::wire::Registry) {
    registry.include::<DisplayCandidate>();
    registry.include::<DisplayCode>();
    registry.include::<DisplayDevice>();
    registry.include::<DisplayTurn>();
    registry.include::<DisplayTurnAnswer>();
    registry.include::<DisplayAskFirst>();
    registry.include::<DisplayAi>();
}
